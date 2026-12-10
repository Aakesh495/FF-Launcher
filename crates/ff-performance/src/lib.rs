use std::path::Path;

use ff_core::{CoreResult, PerformanceProfile};
use ff_diagnostics::{collect_host_diagnostics, HostDiagnostics, VirtualizationSupport};
use ff_runtime_api::VmResourceSpec;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HardwareCompatibilityTier {
    Compatible,
    CompatibleWithLimitations,
    NotRecommended,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitoringMode {
    Active,
    Background,
    Idle,
}

impl MonitoringMode {
    /// Adaptive monitoring cadence from Part 9:
    /// - Active: 1–2s
    /// - Background: 5–10s
    /// - Idle: paused
    pub fn sampling_interval_ms(self) -> Option<u64> {
        match self {
            Self::Active => Some(1500),
            Self::Background => Some(7000),
            Self::Idle => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareAssessment {
    pub tier: HardwareCompatibilityTier,
    pub recommended_profile: PerformanceProfile,
    pub clamped_vm_spec: VmResourceSpec,
    pub gpu_adapters: Vec<String>,
    pub free_storage_mb: Option<u64>,
    pub reasons: Vec<String>,
}

pub fn assess_hardware(data_dir: &Path, requested_profile: PerformanceProfile) -> CoreResult<HardwareAssessment> {
    let diag = collect_host_diagnostics()?;
    let gpu_adapters = query_display_adapter_names();
    let free_storage_mb = query_free_disk_mb(data_dir);

    let (tier, recommended_profile, reasons) = classify_hardware(&diag, free_storage_mb);
    let clamped_vm_spec = clamp_vm_spec(
        VmResourceSpec::from_profile(requested_profile),
        &diag,
    );

    Ok(HardwareAssessment {
        tier,
        recommended_profile,
        clamped_vm_spec,
        gpu_adapters,
        free_storage_mb,
        reasons,
    })
}

fn classify_hardware(
    diag: &HostDiagnostics,
    free_storage_mb: Option<u64>,
) -> (HardwareCompatibilityTier, PerformanceProfile, Vec<String>) {
    let mut reasons = Vec::new();
    let total_ram_mb = diag.total_memory_mb.unwrap_or(0);

    if diag.cpu_arch != "x86_64" {
        reasons.push(format!("Unsupported CPU architecture: {}", diag.cpu_arch));
        return (
            HardwareCompatibilityTier::Unsupported,
            PerformanceProfile::Potato,
            reasons,
        );
    }

    if diag.virtualization_support != VirtualizationSupport::Supported {
        reasons.push("WHPX hardware virtualization is not confirmed operational.".to_string());
        return (
            HardwareCompatibilityTier::CompatibleWithLimitations,
            PerformanceProfile::Potato,
            reasons,
        );
    }

    if total_ram_mb > 0 && total_ram_mb < 6_144 {
        reasons.push("Host RAM is below 6 GB; Potato Mode recommended.".to_string());
        return (
            HardwareCompatibilityTier::NotRecommended,
            PerformanceProfile::Potato,
            reasons,
        );
    }

    if let Some(free) = free_storage_mb {
        if free < 4_096 {
            reasons.push("Less than 4 GB free disk space available on data volume.".to_string());
            return (
                HardwareCompatibilityTier::CompatibleWithLimitations,
                PerformanceProfile::Potato,
                reasons,
            );
        }
    }

    if total_ram_mb >= 12_288 && diag.cpu_logical_cores >= 8 {
        reasons.push("x86_64 CPU, >=8 logical cores, >=12 GB RAM, and WHPX operational.".to_string());
        (
            HardwareCompatibilityTier::Compatible,
            PerformanceProfile::Balanced,
            reasons,
        )
    } else {
        reasons.push("Compatible hardware with conservative resource allocation recommended.".to_string());
        (
            HardwareCompatibilityTier::CompatibleWithLimitations,
            PerformanceProfile::Potato,
            reasons,
        )
    }
}

/// Ensures VM vCPU and RAM allocations never starve the Windows host.
pub fn clamp_vm_spec(mut spec: VmResourceSpec, diag: &HostDiagnostics) -> VmResourceSpec {
    let max_vcpus = (diag.cpu_logical_cores / 2).clamp(1, 8) as u8;
    spec.vcpu_count = spec.vcpu_count.min(max_vcpus);

    if let Some(total_mb) = diag.total_memory_mb {
        // Reserve at least 4 GB (or 50%) for Windows host
        let max_vm_ram = total_mb.saturating_sub(4096).min(total_mb / 2).max(1024) as u32;
        spec.memory_mb = spec.memory_mb.min(max_vm_ram);
    }

    spec
}

#[cfg(windows)]
fn query_free_disk_mb(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            lpDirectoryName: *const u16,
            lpFreeBytesAvailableToCaller: *mut u64,
            lpTotalNumberOfBytes: *mut u64,
            lpTotalNumberOfFreeBytes: *mut u64,
        ) -> i32;
    }

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut avail: u64 = 0;
    let mut total: u64 = 0;
    let mut free: u64 = 0;

    // SAFETY: `wide` is null-terminated UTF-16 and output pointers are valid stack locals.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut avail as *mut u64,
            &mut total as *mut u64,
            &mut free as *mut u64,
        )
    };
    if ok != 0 {
        Some(avail / (1024 * 1024))
    } else {
        None
    }
}

#[cfg(not(windows))]
fn query_free_disk_mb(_path: &Path) -> Option<u64> {
    None
}

#[cfg(windows)]
fn query_display_adapter_names() -> Vec<String> {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct DisplayDeviceW {
        cb: u32,
        DeviceName: [u16; 32],
        DeviceString: [u16; 128],
        StateFlags: u32,
        DeviceID: [u16; 128],
        DeviceKey: [u16; 128],
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumDisplayDevicesW(
            lpDevice: *const u16,
            iDevNum: u32,
            lpDisplayDevice: *mut DisplayDeviceW,
            dwFlags: u32,
        ) -> i32;
    }

    let mut adapters = Vec::new();
    let mut idx = 0u32;
    loop {
        let mut dev = DisplayDeviceW {
            cb: std::mem::size_of::<DisplayDeviceW>() as u32,
            DeviceName: [0; 32],
            DeviceString: [0; 128],
            StateFlags: 0,
            DeviceID: [0; 128],
            DeviceKey: [0; 128],
        };
        // SAFETY: `dev.cb` equals `size_of::<DisplayDeviceW>()` as required by Win32.
        let ok = unsafe { EnumDisplayDevicesW(std::ptr::null(), idx, &mut dev as *mut _, 0) };
        if ok == 0 {
            break;
        }
        let end = dev
            .DeviceString
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(dev.DeviceString.len());
        let name = String::from_utf16_lossy(&dev.DeviceString[..end]).trim().to_string();
        if !name.is_empty() && !adapters.contains(&name) {
            adapters.push(name);
        }
        idx += 1;
        if idx > 16 {
            break;
        }
    }
    adapters
}

#[cfg(not(windows))]
fn query_display_adapter_names() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_sampling_respects_mode_targets() {
        assert_eq!(MonitoringMode::Active.sampling_interval_ms(), Some(1500));
        assert_eq!(MonitoringMode::Background.sampling_interval_ms(), Some(7000));
        assert_eq!(MonitoringMode::Idle.sampling_interval_ms(), None);
    }

    #[test]
    fn clamps_vm_resources_to_protect_host() {
        let diag = collect_host_diagnostics().unwrap();
        let clamped = clamp_vm_spec(
            VmResourceSpec::from_profile(PerformanceProfile::Performance),
            &diag,
        );
        assert!(clamped.vcpu_count <= (diag.cpu_logical_cores / 2).max(1) as u8);
        if let Some(total) = diag.total_memory_mb {
            assert!(clamped.memory_mb as u64 <= total);
        }
    }

    #[test]
    fn assesses_current_host_hardware() {
        let assessment =
            assess_hardware(Path::new("."), PerformanceProfile::Balanced).expect("assess ok");
        assert!(!assessment.reasons.is_empty());
        #[cfg(windows)]
        assert!(assessment.free_storage_mb.is_some());
    }
}

use std::path::Path;
use std::thread;

use ff_core::CoreResult;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VirtualizationSupport {
    UnknownRequiresProbe,
    Supported,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostDiagnostics {
    pub os_name: String,
    pub os_build: String,
    pub cpu_arch: String,
    pub cpu_logical_cores: usize,
    pub cpu_identifier: Option<String>,
    pub total_memory_mb: Option<u64>,
    pub available_memory_mb: Option<u64>,
    pub virtualization_support: VirtualizationSupport,
    pub notes: Vec<String>,
}

/// Probes real, locally observable host OS/CPU/memory characteristics without
/// fabricating unavailable GPU or sensor metrics.
pub fn collect_host_diagnostics() -> CoreResult<HostDiagnostics> {
    let cpu_logical_cores = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let cpu_identifier = std::env::var("PROCESSOR_IDENTIFIER").ok();
    let (total_memory_mb, available_memory_mb) = query_memory_mb();
    let (os_name, os_build) = query_os_info();
    let (virtualization_support, virt_note) = check_whpx_binary_presence();

    let mut notes = vec![virt_note];
    notes.push(
        "GPU model, VRAM, and live sensor telemetry are deferred to Phase 9 hardware monitoring."
            .to_string(),
    );

    Ok(HostDiagnostics {
        os_name,
        os_build,
        cpu_arch: std::env::consts::ARCH.to_string(),
        cpu_logical_cores,
        cpu_identifier,
        total_memory_mb,
        available_memory_mb,
        virtualization_support,
        notes,
    })
}

#[cfg(windows)]
fn query_os_info() -> (String, String) {
    let os_env = std::env::var("OS").unwrap_or_else(|_| "Windows".to_string());
    (os_env, "Windows x64".to_string())
}

#[cfg(not(windows))]
fn query_os_info() -> (String, String) {
    (std::env::consts::OS.to_string(), "non-windows".to_string())
}

#[cfg(windows)]
fn check_whpx_binary_presence() -> (VirtualizationSupport, String) {
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let whpx_dll = Path::new(&system_root).join("System32").join("WinHvPlatform.dll");
    if whpx_dll.exists() {
        (
            VirtualizationSupport::UnknownRequiresProbe,
            "WinHvPlatform.dll is present on the host; active WHPX partition test runs in Phase 4.".to_string(),
        )
    } else {
        (
            VirtualizationSupport::UnknownRequiresProbe,
            "WinHvPlatform.dll was not found in System32; HypervisorPlatform feature may need to be enabled in Windows Features.".to_string(),
        )
    }
}

#[cfg(not(windows))]
fn check_whpx_binary_presence() -> (VirtualizationSupport, String) {
    (
        VirtualizationSupport::Unsupported,
        "WHPX is only supported on Windows hosts.".to_string(),
    )
}

#[cfg(windows)]
fn query_memory_mb() -> (Option<u64>, Option<u64>) {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct MemoryStatusEx {
        dwLength: u32,
        dwMemoryLoad: u32,
        ullTotalPhys: u64,
        ullAvailPhys: u64,
        ullTotalPageFile: u64,
        ullAvailPageFile: u64,
        ullTotalVirtual: u64,
        ullAvailVirtual: u64,
        ullAvailExtendedVirtual: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(lpBuffer: *mut MemoryStatusEx) -> i32;
    }

    let mut status = MemoryStatusEx {
        dwLength: std::mem::size_of::<MemoryStatusEx>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };

    // SAFETY: `status.dwLength` is initialized to the exact struct size as required by Win32.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status as *mut MemoryStatusEx) };
    if ok != 0 {
        const MB: u64 = 1024 * 1024;
        (
            Some(status.ullTotalPhys / MB),
            Some(status.ullAvailPhys / MB),
        )
    } else {
        (None, None)
    }
}

#[cfg(not(windows))]
fn query_memory_mb() -> (Option<u64>, Option<u64>) {
    (None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_non_zero_logical_cores() {
        let diag = collect_host_diagnostics().expect("diagnostics should collect");
        assert!(diag.cpu_logical_cores >= 1);
        assert!(!diag.cpu_arch.is_empty());
        #[cfg(windows)]
        assert!(diag.total_memory_mb.unwrap_or(0) > 0);
    }
}

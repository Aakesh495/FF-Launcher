use ff_core::{CoreResult, PerformanceProfile};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeLifecycleState {
    Uninitialized,
    Stopped,
    Starting,
    Running,
    Stopping,
    Error,
}

impl RuntimeLifecycleState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Uninitialized => "uninitialized",
            Self::Stopped => "stopped",
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphicsBackend {
    Auto,
    Vulkan,
    #[serde(rename = "direct3d11_angle")]
    Direct3D11Angle,
    #[serde(rename = "swiftshader_fallback")]
    SwiftShaderFallback,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VmResourceSpec {
    pub vcpu_count: u8,
    pub memory_mb: u32,
    pub width: u32,
    pub height: u32,
    pub dpi: u16,
    pub fps_cap: u16,
    pub storage_quota_mb: u32,
    pub graphics_backend: GraphicsBackend,
}

impl VmResourceSpec {
    /// Produces conservative default resource targets for each profile.
    /// Final host-clamped values are enforced in Phase 9 after hardware probing.
    pub fn from_profile(profile: PerformanceProfile) -> Self {
        match profile {
            PerformanceProfile::Potato => Self {
                vcpu_count: 2,
                memory_mb: 2048,
                width: 1280,
                height: 720,
                dpi: 240,
                fps_cap: 30,
                storage_quota_mb: 16_384,
                graphics_backend: GraphicsBackend::Auto,
            },
            PerformanceProfile::Balanced => Self {
                vcpu_count: 4,
                memory_mb: 4096,
                width: 1600,
                height: 900,
                dpi: 280,
                fps_cap: 60,
                storage_quota_mb: 32_768,
                graphics_backend: GraphicsBackend::Auto,
            },
            PerformanceProfile::Performance => Self {
                vcpu_count: 6,
                memory_mb: 6144,
                width: 1920,
                height: 1080,
                dpi: 320,
                fps_cap: 90,
                storage_quota_mb: 65_536,
                graphics_backend: GraphicsBackend::Vulkan,
            },
            PerformanceProfile::Custom => Self {
                vcpu_count: 4,
                memory_mb: 3072,
                width: 1280,
                height: 720,
                dpi: 240,
                fps_cap: 60,
                storage_quota_mb: 32_768,
                graphics_backend: GraphicsBackend::Auto,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeOverview {
    pub runtime_id: String,
    pub runtime_name: String,
    pub runtime_version: String,
    pub target_android_version: String,
    pub target_abi: String,
    pub backend_kind: String,
    pub graphics_backend: GraphicsBackend,
    pub lifecycle_state: RuntimeLifecycleState,
    pub image_installed: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeProfileDescriptor {
    pub runtime_id: String,
    pub display_name: String,
    pub target_android_version: String,
    pub supported_abis: Vec<String>,
    pub backend_kind: String,
    pub whpx_accelerated: bool,
    pub hardware_gpu_supported: bool,
    pub arm_translation_available: bool,
    pub gms_available: bool,
    pub toolchain_ready: bool,
    pub image_provisioned: bool,
    pub is_active: bool,
    pub performance_note: String,
    pub missing_prerequisite: Option<String>,
}

/// Abstract runtime control contract implemented by concrete VM engines in Phase 4/5.
pub trait RuntimeBackend: Send + Sync {
    fn overview(&self) -> CoreResult<RuntimeOverview>;
}

/// Phase 1 foundational runtime descriptor reflecting that the VM backend and
/// AOSP system images are scheduled for Phase 4 PoC and not yet provisioned.
#[derive(Debug, Default)]
pub struct FoundationRuntimeStub;

impl RuntimeBackend for FoundationRuntimeStub {
    fn overview(&self) -> CoreResult<RuntimeOverview> {
        Ok(RuntimeOverview {
            runtime_id: "ff-aosp-x86_64".to_string(),
            runtime_name: "FF Android Runtime".to_string(),
            runtime_version: "0.1.0-alpha (Phase 1)".to_string(),
            target_android_version: "Android 14 (AOSP x86_64 target)".to_string(),
            target_abi: "x86_64".to_string(),
            backend_kind: "qemu-whpx (planned Phase 4 PoC)".to_string(),
            graphics_backend: GraphicsBackend::Auto,
            lifecycle_state: RuntimeLifecycleState::Uninitialized,
            image_installed: false,
            summary: "Runtime abstraction initialized. QEMU+WHPX VM supervisor and AOSP image provisioning begin in Phase 4.".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potato_profile_is_more_conservative_than_balanced() {
        let potato = VmResourceSpec::from_profile(PerformanceProfile::Potato);
        let balanced = VmResourceSpec::from_profile(PerformanceProfile::Balanced);
        assert!(potato.memory_mb < balanced.memory_mb);
        assert!(potato.vcpu_count < balanced.vcpu_count);
        assert!(potato.fps_cap < balanced.fps_cap);
    }

    #[test]
    fn foundation_stub_reports_uninitialized_state() {
        let stub = FoundationRuntimeStub;
        let overview = stub.overview().expect("overview should succeed");
        assert_eq!(
            overview.lifecycle_state,
            RuntimeLifecycleState::Uninitialized
        );
        assert!(!overview.image_installed);
    }
}

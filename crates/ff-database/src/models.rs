use ff_core::PerformanceProfile;
use ff_runtime_api::GraphicsBackend;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalProfileRecord {
    pub id: String,
    pub display_name: String,
    pub is_guest: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsRecord {
    pub profile_id: String,
    pub active_performance_profile: PerformanceProfile,
    pub preferred_graphics_backend: GraphicsBackend,
    pub reduce_ui_animations: bool,
    pub adaptive_monitoring_enabled: bool,
    pub custom_vcpu_count: u8,
    pub custom_memory_mb: u32,
    pub custom_fps_cap: u16,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAppSettingsInput {
    pub active_performance_profile: PerformanceProfile,
    pub preferred_graphics_backend: GraphicsBackend,
    pub reduce_ui_animations: bool,
    pub adaptive_monitoring_enabled: bool,
    #[serde(default)]
    pub custom_vcpu_count: Option<u8>,
    #[serde(default)]
    pub custom_memory_mb: Option<u32>,
    #[serde(default)]
    pub custom_fps_cap: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticEventRecord {
    pub id: i64,
    pub category: String,
    pub severity: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRecord {
    pub id: String,
    pub game_id: Option<String>,
    pub package_name: Option<String>,
    pub title: Option<String>,
    pub source_url: String,
    pub destination_path: String,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub sha256: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct UpsertDownloadInput {
    pub id: String,
    pub game_id: Option<String>,
    pub source_url: String,
    pub destination_path: String,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub sha256: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlBindingRecord {
    pub id: String,
    pub control_profile_id: String,
    pub action_name: String,
    pub input_kind: String,
    pub host_key: String,
    pub android_target: String,
    pub norm_x: Option<f64>,
    pub norm_y: Option<f64>,
    pub sensitivity_mult: f64,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlProfileRecord {
    pub id: String,
    pub profile_id: String,
    pub name: String,
    pub package_name: Option<String>,
    pub is_active: bool,
    pub aim_sensitivity: f64,
    pub mouse_dpi_scale: f64,
    pub invert_y: bool,
    pub fullscreen_preferred: bool,
    pub target_width: u32,
    pub target_height: u32,
    pub target_dpi: u16,
    pub target_fps: u16,
    pub updated_at: String,
    pub bindings: Vec<ControlBindingRecord>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertControlBindingInput {
    pub id: String,
    pub action_name: String,
    pub input_kind: String,
    pub host_key: String,
    pub android_target: String,
    pub norm_x: Option<f64>,
    pub norm_y: Option<f64>,
    pub sensitivity_mult: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertControlProfileInput {
    pub id: String,
    pub name: String,
    pub package_name: Option<String>,
    pub aim_sensitivity: f64,
    pub mouse_dpi_scale: f64,
    pub invert_y: bool,
    pub fullscreen_preferred: bool,
    pub target_width: u32,
    pub target_height: u32,
    pub target_dpi: u16,
    pub target_fps: u16,
    pub bindings: Vec<UpsertControlBindingInput>,
}

#[derive(Debug, Clone)]
pub struct GuestPackageSyncInput {
    pub package_name: String,
    pub version_name: Option<String>,
    pub primary_cpu_abi: Option<String>,
    pub first_install_time: Option<String>,
}

#[derive(Debug, Clone)]
pub struct StoreLibraryHint {
    pub game_id: String,
    pub package_name: String,
    pub title: String,
    pub publisher: String,
    pub category: String,
    pub version: String,
    pub min_android_api: u32,
    pub supported_abis: Vec<String>,
    pub has_authorized_download: bool,
    pub artwork_url: Option<String>,
    pub artwork_accent: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGameRecord {
    pub game_id: String,
    pub package_name: String,
    pub title: String,
    pub publisher: String,
    pub category: String,
    pub source_type: String,
    pub installed_version: Option<String>,
    pub store_version: String,
    pub update_available: bool,
    pub install_state: String,
    pub runtime_instance_id: String,
    pub installed_at: Option<String>,
    pub last_launched_at: Option<String>,
    pub apk_path: Option<String>,
    pub supported_abis: Vec<String>,
    pub is_running: bool,
    pub running_pid: Option<u32>,
    pub artwork_url: Option<String>,
    pub artwork_accent: Option<String>,
    pub has_authorized_download: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchHistoryRecord {
    pub id: String,
    pub game_id: String,
    pub package_name: String,
    pub title: String,
    pub runtime_instance_id: String,
    pub launched_at: String,
    pub exit_status: Option<String>,
    pub notes: Option<String>,
}

pub fn performance_profile_to_str(profile: PerformanceProfile) -> &'static str {
    match profile {
        PerformanceProfile::Potato => "potato",
        PerformanceProfile::Balanced => "balanced",
        PerformanceProfile::Performance => "performance",
        PerformanceProfile::Custom => "custom",
    }
}

pub fn parse_performance_profile(value: &str) -> Option<PerformanceProfile> {
    match value {
        "potato" | "low_resource" => Some(PerformanceProfile::Potato),
        "balanced" => Some(PerformanceProfile::Balanced),
        "performance" => Some(PerformanceProfile::Performance),
        "custom" => Some(PerformanceProfile::Custom),
        _ => None,
    }
}

pub fn graphics_backend_to_str(backend: GraphicsBackend) -> &'static str {
    match backend {
        GraphicsBackend::Auto => "auto",
        GraphicsBackend::Vulkan => "vulkan",
        GraphicsBackend::Direct3D11Angle => "direct3d11_angle",
        GraphicsBackend::SwiftShaderFallback => "swiftshader_fallback",
    }
}

pub fn parse_graphics_backend(value: &str) -> Option<GraphicsBackend> {
    match value {
        "auto" => Some(GraphicsBackend::Auto),
        "vulkan" => Some(GraphicsBackend::Vulkan),
        "direct3d11_angle" => Some(GraphicsBackend::Direct3D11Angle),
        "swiftshader_fallback" => Some(GraphicsBackend::SwiftShaderFallback),
        _ => None,
    }
}

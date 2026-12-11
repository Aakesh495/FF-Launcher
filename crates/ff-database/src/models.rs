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
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAppSettingsInput {
    pub active_performance_profile: PerformanceProfile,
    pub preferred_graphics_backend: GraphicsBackend,
    pub reduce_ui_animations: bool,
    pub adaptive_monitoring_enabled: bool,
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

pub fn performance_profile_to_str(profile: PerformanceProfile) -> &'static str {
    match profile {
        PerformanceProfile::Potato => "potato",
        PerformanceProfile::Balanced => "balanced",
        PerformanceProfile::Performance => "performance",
    }
}

pub fn parse_performance_profile(value: &str) -> Option<PerformanceProfile> {
    match value {
        "potato" => Some(PerformanceProfile::Potato),
        "balanced" => Some(PerformanceProfile::Balanced),
        "performance" => Some(PerformanceProfile::Performance),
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

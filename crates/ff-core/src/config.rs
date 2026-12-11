use serde::{Deserialize, Serialize};

use crate::paths::AppPaths;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountMode {
    Guest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceProfile {
    Potato,
    Balanced,
    Performance,
    Custom,
}

impl Default for PerformanceProfile {
    fn default() -> Self {
        Self::Balanced
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBootstrap {
    pub app_name: String,
    pub app_version: String,
    pub phase: String,
    pub account_mode: AccountMode,
    pub performance_profile: PerformanceProfile,
    pub data_dir: String,
    pub logs_dir: String,
    pub runtime_state: String,
}

impl AppBootstrap {
    pub fn new(app_version: impl Into<String>, paths: &AppPaths, runtime_state: impl Into<String>) -> Self {
        Self {
            app_name: "FF Launcher".to_string(),
            app_version: app_version.into(),
            phase: "Phase 1 — Greenfield Foundation".to_string(),
            account_mode: AccountMode::Guest,
            performance_profile: PerformanceProfile::default(),
            data_dir: paths.data_dir.display().to_string(),
            logs_dir: paths.logs_dir.display().to_string(),
            runtime_state: runtime_state.into(),
        }
    }
}

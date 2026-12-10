use ff_core::{AppBootstrap, AppError};
use ff_database::{
    AppSettingsRecord, DiagnosticEventRecord, LocalProfileRecord, UpdateAppSettingsInput,
};
use ff_diagnostics::{collect_host_diagnostics, HostDiagnostics};
use ff_runtime_api::RuntimeOverview;
use serde::Serialize;
use tauri::State;

use crate::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseRoadmapItem {
    pub phase: u8,
    pub name: String,
    pub status: &'static str,
    pub summary: String,
}

#[tauri::command]
pub fn get_app_bootstrap(state: State<'_, AppState>) -> Result<AppBootstrap, AppError> {
    let runtime_overview = state.runtime.overview()?;
    let settings = state.db.get_app_settings()?;
    let mut bootstrap = AppBootstrap::new(
        env!("CARGO_PKG_VERSION"),
        &state.paths,
        runtime_overview.lifecycle_state.as_str(),
    );
    bootstrap.phase = "Phase 3 — Local Core & Guest System".to_string();
    bootstrap.performance_profile = settings.active_performance_profile;
    Ok(bootstrap)
}

#[tauri::command]
pub fn get_host_diagnostics() -> Result<HostDiagnostics, AppError> {
    collect_host_diagnostics()
}

#[tauri::command]
pub fn get_runtime_overview(state: State<'_, AppState>) -> Result<RuntimeOverview, AppError> {
    let mut overview = state.runtime.overview()?;
    if let Ok(settings) = state.db.get_app_settings() {
        overview.graphics_backend = settings.preferred_graphics_backend;
    }
    Ok(overview)
}

#[tauri::command]
pub fn get_guest_profile(state: State<'_, AppState>) -> Result<LocalProfileRecord, AppError> {
    state.db.get_guest_profile()
}

#[tauri::command]
pub fn update_guest_display_name(
    state: State<'_, AppState>,
    display_name: String,
) -> Result<LocalProfileRecord, AppError> {
    let updated = state.db.update_guest_display_name(&display_name)?;
    let _ = state.db.record_diagnostic_event(
        "profile",
        "info",
        &format!("Updated local guest display name to '{}'", updated.display_name),
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettingsRecord, AppError> {
    state.db.get_app_settings()
}

#[tauri::command]
pub fn update_app_settings(
    state: State<'_, AppState>,
    input: UpdateAppSettingsInput,
) -> Result<AppSettingsRecord, AppError> {
    let updated = state.db.update_app_settings(&input)?;
    let _ = state.db.record_diagnostic_event(
        "settings",
        "info",
        "Saved local application settings to SQLite",
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn list_diagnostic_events(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<DiagnosticEventRecord>, AppError> {
    state.db.list_recent_diagnostic_events(limit.unwrap_or(20))
}

#[tauri::command]
pub fn get_roadmap_status() -> Vec<PhaseRoadmapItem> {
    vec![
        PhaseRoadmapItem {
            phase: 0,
            name: "Technical Research & Feasibility".to_string(),
            status: "completed",
            summary: "ADR-001 finalized: QEMU + WHPX + AOSP x86_64 + gfxstream/ANGLE strategy.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 1,
            name: "Greenfield Foundation".to_string(),
            status: "completed",
            summary: "Monorepo, Tauri 2 shell, React + TS + Tailwind, Rust core crates, diagnostics.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 2,
            name: "Premium Frontend".to_string(),
            status: "completed",
            summary: "Dark gaming dashboard, FF Store preview, My Games, Downloads, Runtime, Performance, Settings, Account.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 3,
            name: "Local Core & Guest System".to_string(),
            status: "completed",
            summary: "SQLite persistence, migrations, offline guest profiles, settings, diagnostic events.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 4,
            name: "Android Runtime PoC".to_string(),
            status: "in_progress",
            summary: "WHPX/QEMU/ADB probes, VM supervisor abstraction, AOSP PoC verification.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 5,
            name: "FF Runtime Engine".to_string(),
            status: "pending",
            summary: "Full VM lifecycle, storage, graphics integration, health checks, recovery.".to_string(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_core::{AppPaths, PerformanceProfile};
    use ff_database::Database;
    use ff_runtime_api::{FoundationRuntimeStub, GraphicsBackend};

    #[test]
    fn roadmap_starts_with_phase_zero_completed() {
        let items = get_roadmap_status();
        assert_eq!(items[0].phase, 0);
        assert_eq!(items[0].status, "completed");
        assert_eq!(items[3].phase, 3);
        assert_eq!(items[3].status, "completed");
    }

    #[test]
    fn host_diagnostics_command_returns_valid_cpu_info() {
        let diag = get_host_diagnostics().expect("host diagnostics should succeed");
        assert!(diag.cpu_logical_cores >= 1);
        assert!(!diag.cpu_arch.is_empty());
    }

    #[test]
    fn database_settings_integrate_with_bootstrap_profile() {
        let paths = AppPaths::resolve_and_create().expect("app paths should resolve");
        let db = Database::open_in_memory().expect("in-memory db");
        let updated = db
            .update_app_settings(&UpdateAppSettingsInput {
                active_performance_profile: PerformanceProfile::Potato,
                preferred_graphics_backend: GraphicsBackend::Vulkan,
                reduce_ui_animations: true,
                adaptive_monitoring_enabled: true,
            })
            .expect("settings update");

        let runtime = FoundationRuntimeStub;
        let overview = ff_runtime_api::RuntimeBackend::overview(&runtime).expect("overview ok");
        let mut bootstrap = AppBootstrap::new("0.1.0", &paths, overview.lifecycle_state.as_str());
        bootstrap.performance_profile = updated.active_performance_profile;

        assert_eq!(bootstrap.performance_profile, PerformanceProfile::Potato);
        assert_eq!(updated.preferred_graphics_backend, GraphicsBackend::Vulkan);
    }
}

use ff_core::{AppBootstrap, AppError};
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
    Ok(AppBootstrap::new(
        env!("CARGO_PKG_VERSION"),
        &state.paths,
        runtime_overview.lifecycle_state.as_str(),
    ))
}

#[tauri::command]
pub fn get_host_diagnostics() -> Result<HostDiagnostics, AppError> {
    collect_host_diagnostics()
}

#[tauri::command]
pub fn get_runtime_overview(state: State<'_, AppState>) -> Result<RuntimeOverview, AppError> {
    state.runtime.overview()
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
            status: "pending",
            summary: "SQLite persistence, migrations, guest profiles, offline settings.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 4,
            name: "Android Runtime PoC".to_string(),
            status: "pending",
            summary: "Boot minimal AOSP image, display, input, networking, audio, test APK install.".to_string(),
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
    use ff_core::AppPaths;
    use ff_runtime_api::FoundationRuntimeStub;

    #[test]
    fn roadmap_starts_with_phase_zero_completed() {
        let items = get_roadmap_status();
        assert_eq!(items[0].phase, 0);
        assert_eq!(items[0].status, "completed");
        assert_eq!(items[1].phase, 1);
    }

    #[test]
    fn host_diagnostics_command_returns_valid_cpu_info() {
        let diag = get_host_diagnostics().expect("host diagnostics should succeed");
        assert!(diag.cpu_logical_cores >= 1);
        assert!(!diag.cpu_arch.is_empty());
    }

    #[test]
    fn bootstrap_and_runtime_overview_return_guest_and_uninitialized_defaults() {
        let paths = AppPaths::resolve_and_create().expect("app paths should resolve");
        let runtime = FoundationRuntimeStub;
        let overview = ff_runtime_api::RuntimeBackend::overview(&runtime).expect("overview ok");
        let bootstrap = AppBootstrap::new("0.1.0", &paths, overview.lifecycle_state.as_str());
        assert_eq!(bootstrap.runtime_state, "uninitialized");
        assert_eq!(overview.target_abi, "x86_64");
    }
}

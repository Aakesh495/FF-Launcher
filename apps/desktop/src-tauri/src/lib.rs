mod commands;

use std::sync::Arc;

use ff_core::{logging, AppPaths};
use ff_database::Database;
use ff_runtime_api::{FoundationRuntimeStub, RuntimeBackend};
use tracing::{error, info, warn};

pub struct AppState {
    pub paths: AppPaths,
    pub db: Database,
    pub runtime: Arc<dyn RuntimeBackend>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::init_logging("ff_core=info,ff_database=info,ff_diagnostics=info,ff_launcher_desktop_lib=info");

    let paths = match AppPaths::resolve_and_create() {
        Ok(paths) => paths,
        Err(err) => {
            error!("failed to initialize FF Launcher local directories: {err}");
            panic!("unable to initialize FF Launcher directories: {err}");
        }
    };

    let db_path = paths.data_dir.join("ff_launcher.sqlite");
    let db = match Database::open(&db_path) {
        Ok(db) => db,
        Err(err) => {
            error!(path = %db_path.display(), "failed to initialize SQLite database: {err}");
            panic!("unable to initialize SQLite database: {err}");
        }
    };

    if let Err(err) = db.record_diagnostic_event(
        "lifecycle",
        "info",
        "FF Launcher desktop shell initialized with SQLite local core",
        None,
    ) {
        warn!("failed to record startup diagnostic event: {err}");
    }

    info!(
        data_dir = %paths.data_dir.display(),
        db_path = %db_path.display(),
        "starting FF Launcher desktop shell"
    );

    let state = AppState {
        paths,
        db,
        runtime: Arc::new(FoundationRuntimeStub),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_app_bootstrap,
            commands::get_host_diagnostics,
            commands::get_runtime_overview,
            commands::get_roadmap_status,
            commands::get_guest_profile,
            commands::update_guest_display_name,
            commands::get_app_settings,
            commands::update_app_settings,
            commands::list_diagnostic_events,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FF Launcher Tauri application");
}

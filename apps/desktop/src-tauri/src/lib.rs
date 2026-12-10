mod commands;

use std::sync::Arc;

use ff_core::{logging, AppPaths};
use ff_runtime_api::{FoundationRuntimeStub, RuntimeBackend};
use tracing::{error, info};

pub struct AppState {
    pub paths: AppPaths,
    pub runtime: Arc<dyn RuntimeBackend>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::init_logging("ff_core=info,ff_diagnostics=info,ff_launcher_desktop_lib=info");

    let paths = match AppPaths::resolve_and_create() {
        Ok(paths) => paths,
        Err(err) => {
            error!("failed to initialize FF Launcher local directories: {err}");
            panic!("unable to initialize FF Launcher directories: {err}");
        }
    };

    info!(data_dir = %paths.data_dir.display(), "starting FF Launcher desktop shell");

    let state = AppState {
        paths,
        runtime: Arc::new(FoundationRuntimeStub),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_app_bootstrap,
            commands::get_host_diagnostics,
            commands::get_runtime_overview,
            commands::get_roadmap_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FF Launcher Tauri application");
}

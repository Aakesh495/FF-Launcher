mod commands;
mod download_manager;
mod runtime_controller;

use std::sync::Arc;

use download_manager::StoreDownloadCoordinator;
use ff_core::{logging, AppPaths};
use ff_database::Database;
use ff_vm_manager::{has_provisioned_x86_64_runtime, QemuWhpxSupervisor};
use runtime_controller::RuntimeCoordinator;
use tracing::{error, info, warn};

pub struct AppState {
    pub paths: AppPaths,
    pub db: Arc<Database>,
    pub runtime: Arc<QemuWhpxSupervisor>,
    pub coordinator: Arc<RuntimeCoordinator>,
    pub store: Arc<StoreDownloadCoordinator>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::init_logging(
        "ff_core=info,ff_database=info,ff_diagnostics=info,ff_vm_manager=info,ff_launcher_desktop_lib=info",
    );

    let paths = match AppPaths::resolve_and_create() {
        Ok(paths) => paths,
        Err(err) => {
            error!("failed to initialize FF Launcher local directories: {err}");
            std::process::exit(1);
        }
    };

    let db_path = paths.data_dir.join("ff_launcher.sqlite");
    let db = match Database::open(&db_path) {
        Ok(db) => Arc::new(db),
        Err(err) => {
            error!(path = %db_path.display(), "failed to initialize SQLite database: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = db.record_diagnostic_event(
        "lifecycle",
        "info",
        "FF Launcher initialized with SQLite, WHPX gfxstream runtime, Store, APK Manager, and Performance Engine",
        None,
    ) {
        warn!("failed to record startup diagnostic event: {err}");
    }

    info!(
        data_dir = %paths.data_dir.display(),
        db_path = %db_path.display(),
        "starting FF Launcher desktop shell"
    );

    let has_image = has_provisioned_x86_64_runtime(&paths.runtimes_dir);
    let store = Arc::new(StoreDownloadCoordinator::new(&paths.data_dir));

    let state = AppState {
        paths,
        db,
        runtime: Arc::new(QemuWhpxSupervisor::new(has_image)),
        coordinator: Arc::new(RuntimeCoordinator::new(has_image)),
        store,
    };

    if let Err(err) = tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::get_app_bootstrap,
            commands::get_host_diagnostics,
            commands::get_runtime_overview,
            commands::get_runtime_capabilities,
            commands::select_runtime_profile,
            commands::get_runtime_session_status,
            commands::start_runtime,
            commands::stop_runtime,
            commands::restart_runtime,
            commands::recover_runtime,
            commands::open_android_display,
            commands::set_android_fullscreen,
            commands::get_roadmap_status,
            commands::get_guest_profile,
            commands::update_guest_display_name,
            commands::get_app_settings,
            commands::update_app_settings,
            commands::list_diagnostic_events,
            commands::get_store_catalogue,
            commands::get_store_page,
            commands::start_store_download,
            commands::pause_download,
            commands::resume_download,
            commands::cancel_download,
            commands::list_downloads,
            commands::install_downloaded_apk,
            commands::inspect_apk_file,
            commands::install_local_package,
            commands::list_control_profiles,
            commands::get_active_control_profile,
            commands::upsert_control_profile,
            commands::set_active_control_profile,
            commands::delete_control_profile,
            commands::apply_runtime_display_settings,
            commands::dispatch_control_action,
            commands::dispatch_qmp_events,
            commands::sync_and_list_my_games,
            commands::launch_installed_game,
            commands::stop_running_game,
            commands::uninstall_installed_game,
            commands::update_installed_game,
            commands::get_hardware_assessment,
            commands::get_live_telemetry,
            commands::get_optional_account_status,
            commands::validate_android_package_id,
            commands::get_download_queue_status,
            commands::shutdown_runtime,
        ])
        .run(tauri::generate_context!())
    {
        error!("error while running FF Launcher Tauri application: {err}");
        std::process::exit(1);
    }
}

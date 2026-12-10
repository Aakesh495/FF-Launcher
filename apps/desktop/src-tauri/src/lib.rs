mod commands;

use std::sync::Arc;

use ff_core::{logging, AppPaths};
use ff_database::Database;
use ff_vm_manager::QemuWhpxSupervisor;
use tracing::{error, info, warn};

pub struct AppState {
    pub paths: AppPaths,
    pub db: Database,
    pub runtime: Arc<QemuWhpxSupervisor>,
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
        "FF Launcher initialized with SQLite, WHPX runtime supervisor, Store, APK Manager, and Performance Engine",
        None,
    ) {
        warn!("failed to record startup diagnostic event: {err}");
    }

    info!(
        data_dir = %paths.data_dir.display(),
        db_path = %db_path.display(),
        "starting FF Launcher desktop shell"
    );

    let poc_iso = paths.runtimes_dir.join("poc").join("android-x86_64-9.0-r2.iso");
    let poc_kernel = paths.runtimes_dir.join("poc").join("kernel");
    let has_image = poc_iso.is_file() || poc_kernel.is_file();

    let state = AppState {
        paths,
        db,
        runtime: Arc::new(QemuWhpxSupervisor::new(has_image)),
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
            commands::get_store_catalogue,
            commands::inspect_apk_file,
            commands::get_hardware_assessment,
            commands::get_optional_account_status,
            commands::validate_android_package_id,
            commands::get_download_queue_status,
            commands::shutdown_runtime,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FF Launcher Tauri application");
}

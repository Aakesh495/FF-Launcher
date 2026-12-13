use std::path::Path;

use ff_accounts::OptionalAccountStatus;
use ff_android_manager::{validate_package_name, AdbBridge};
use ff_apk_manager::{inspect_package_for_abilist, ApkInspectionReport};
use ff_core::{AppBootstrap, AppError};
use ff_database::{
    AppSettingsRecord, ControlProfileRecord, DiagnosticEventRecord, DownloadRecord,
    GuestPackageSyncInput, LaunchHistoryRecord, LibraryGameRecord, LocalProfileRecord,
    UpdateAppSettingsInput, UpsertControlProfileInput,
};
use ff_diagnostics::{collect_host_diagnostics, HostDiagnostics};
use ff_downloads::DownloadState;
use ff_performance::{
    assess_hardware_with_override, collect_live_telemetry, HardwareAssessment,
    LiveTelemetrySnapshot, MonitoringMode,
};
use ff_runtime_api::{RuntimeBackend, RuntimeOverview, RuntimeProfileDescriptor};
use ff_store::{StoreCatalogue, StoreEntry};
use ff_vm_manager::{detect_runtime_profiles, QmpInputEvent};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::download_manager::{StoreInstallResult, StorePageResponseDto};
use crate::runtime_controller::RuntimeSessionStatus;
use crate::AppState;

async fn run_blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|err| AppError::runtime(format!("background operation aborted: {err}")))?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseRoadmapItem {
    pub phase: u8,
    pub name: String,
    pub status: &'static str,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreCatalogueResponse {
    pub catalogue_version: String,
    pub policy_note: String,
    pub entries: Vec<StoreEntry>,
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
    bootstrap.phase = "Phases 0–9 Core Modules Active".to_string();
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
pub fn get_runtime_capabilities(
    state: State<'_, AppState>,
) -> Result<Vec<RuntimeProfileDescriptor>, AppError> {
    let active_id = state
        .db
        .get_active_runtime_id()
        .unwrap_or_else(|_| "ff-aosp-x86_64".to_string());
    Ok(detect_runtime_profiles(
        &state.paths.runtimes_dir,
        &active_id,
    ))
}

#[tauri::command]
pub fn select_runtime_profile(
    state: State<'_, AppState>,
    runtime_id: String,
) -> Result<Vec<RuntimeProfileDescriptor>, AppError> {
    if state.runtime.lifecycle_state() == ff_runtime_api::RuntimeLifecycleState::Running {
        return Err(AppError::runtime(
            "Stop the active Android runtime before switching runtime profiles",
        ));
    }
    let updated = state.db.set_active_runtime_id(&runtime_id)?;
    let _ = state.db.record_diagnostic_event(
        "runtime",
        "info",
        &format!("Selected active Android runtime profile: {updated}"),
        None,
    );
    Ok(detect_runtime_profiles(&state.paths.runtimes_dir, &updated))
}

#[tauri::command]
pub fn get_runtime_session_status(
    state: State<'_, AppState>,
) -> Result<RuntimeSessionStatus, AppError> {
    Ok(state.coordinator.snapshot(&state.runtime))
}

#[tauri::command]
pub fn start_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
    headless: Option<bool>,
) -> Result<RuntimeSessionStatus, AppError> {
    state.coordinator.start_async(
        app,
        state.paths.clone(),
        state.db.clone(),
        state.runtime.clone(),
        headless.unwrap_or(false),
    )
}

#[tauri::command]
pub fn stop_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RuntimeSessionStatus, AppError> {
    state
        .coordinator
        .stop_async(app, state.db.clone(), state.runtime.clone())
}

#[tauri::command]
pub fn restart_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
    headless: Option<bool>,
) -> Result<RuntimeSessionStatus, AppError> {
    state.coordinator.restart_async(
        app,
        state.paths.clone(),
        state.db.clone(),
        state.runtime.clone(),
        headless.unwrap_or(false),
    )
}

#[tauri::command]
pub fn recover_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RuntimeSessionStatus, AppError> {
    state
        .coordinator
        .recover_async(app, state.db.clone(), state.runtime.clone())
}

#[tauri::command]
pub fn open_android_display(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RuntimeSessionStatus, AppError> {
    state.coordinator.open_display(&app, &state.runtime)
}

#[tauri::command]
pub fn set_android_fullscreen(
    app: AppHandle,
    state: State<'_, AppState>,
    fullscreen: bool,
) -> Result<RuntimeSessionStatus, AppError> {
    state
        .coordinator
        .set_fullscreen(&app, &state.runtime, fullscreen)
}

#[tauri::command]
pub async fn shutdown_runtime(state: State<'_, AppState>) -> Result<RuntimeOverview, AppError> {
    let runtime = state.runtime.clone();
    let db = state.db.clone();
    run_blocking(move || {
        if let Err(err) = runtime.stop() {
            let _ = db.record_diagnostic_event(
                "runtime",
                "error",
                &format!("Failed stopping runtime cleanly: {err}"),
                None,
            );
            return Err(err);
        }
        let _ = db.record_diagnostic_event("runtime", "info", "Stopped WHPX runtime cleanly", None);
        runtime.overview()
    })
    .await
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
        &format!(
            "Updated local guest display name to '{}'",
            updated.display_name
        ),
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
pub fn get_store_catalogue(
    query: Option<String>,
    category: Option<String>,
) -> Result<StoreCatalogueResponse, AppError> {
    let catalogue = StoreCatalogue::load_dev_catalogue()?;
    let entries = catalogue
        .search(query.as_deref().unwrap_or(""), category.as_deref())
        .into_iter()
        .cloned()
        .collect();
    Ok(StoreCatalogueResponse {
        catalogue_version: catalogue.catalogue_version,
        policy_note: catalogue.policy_note,
        entries,
    })
}

#[tauri::command]
pub fn get_store_page(
    state: State<'_, AppState>,
    query: Option<String>,
    category: Option<String>,
    featured_only: Option<bool>,
    page: Option<usize>,
    page_size: Option<usize>,
) -> Result<StorePageResponseDto, AppError> {
    state
        .store
        .query_page(&state.db, query, category, featured_only, page, page_size)
}

#[tauri::command]
pub fn start_store_download(
    app: AppHandle,
    state: State<'_, AppState>,
    entry_id: String,
) -> Result<DownloadRecord, AppError> {
    state
        .store
        .start_store_download(app, state.paths.clone(), state.db.clone(), &entry_id)
}

#[tauri::command]
pub fn pause_download(
    app: AppHandle,
    state: State<'_, AppState>,
    download_id: String,
) -> Result<DownloadRecord, AppError> {
    state.store.pause_download(&app, &state.db, &download_id)
}

#[tauri::command]
pub fn resume_download(
    app: AppHandle,
    state: State<'_, AppState>,
    download_id: String,
) -> Result<DownloadRecord, AppError> {
    state
        .store
        .resume_or_retry_download(app, state.paths.clone(), state.db.clone(), &download_id)
}

#[tauri::command]
pub fn cancel_download(
    app: AppHandle,
    state: State<'_, AppState>,
    download_id: String,
) -> Result<DownloadRecord, AppError> {
    state.store.cancel_download(&app, &state.db, &download_id)
}

#[tauri::command]
pub fn list_downloads(state: State<'_, AppState>) -> Result<Vec<DownloadRecord>, AppError> {
    state.db.list_downloads()
}

#[tauri::command]
pub async fn install_downloaded_apk(
    state: State<'_, AppState>,
    download_id: String,
    user_confirmed: bool,
) -> Result<StoreInstallResult, AppError> {
    let store = state.store.clone();
    let db = state.db.clone();
    let runtime = state.runtime.clone();
    run_blocking(move || store.install_downloaded(&db, &runtime, &download_id, user_confirmed))
        .await
}

#[tauri::command]
pub async fn inspect_apk_file(
    state: State<'_, AppState>,
    apk_path: String,
) -> Result<ApkInspectionReport, AppError> {
    let trimmed = apk_path.trim().to_string();
    if trimmed.is_empty() {
        return Err(AppError::validation(
            "please provide a local .apk, .apks, or .xapk file path",
        ));
    }
    let runtime = state.runtime.clone();
    run_blocking(move || {
        if let Some(serial) = runtime.active_adb_serial() {
            if let Ok(adb) = AdbBridge::discover_serial(&serial) {
                if matches!(adb.device_state().as_deref(), Ok("device")) {
                    let api = adb.api_level().unwrap_or(34);
                    let abis = adb
                        .supported_abis()
                        .unwrap_or_else(|_| vec!["x86_64".to_string()]);
                    let refs: Vec<&str> = abis.iter().map(String::as_str).collect();
                    return inspect_package_for_abilist(Path::new(&trimmed), api, &refs);
                }
            }
        }
        inspect_package_for_abilist(Path::new(&trimmed), 34, &["x86_64"])
    })
    .await
}

#[tauri::command]
pub async fn install_local_package(
    state: State<'_, AppState>,
    package_path: String,
    user_confirmed: bool,
) -> Result<StoreInstallResult, AppError> {
    let trimmed = package_path.trim().to_string();
    if trimmed.is_empty() {
        return Err(AppError::validation(
            "please provide a local .apk, .apks, or .xapk file path",
        ));
    }
    let store = state.store.clone();
    let db = state.db.clone();
    let runtime = state.runtime.clone();
    run_blocking(move || {
        store.install_local_bundle(&db, &runtime, Path::new(&trimmed), user_confirmed)
    })
    .await
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InputDispatchResult {
    pub dispatched: bool,
    pub latency_micros: u64,
    pub resolved_target: String,
}

#[tauri::command]
pub fn list_control_profiles(
    state: State<'_, AppState>,
) -> Result<Vec<ControlProfileRecord>, AppError> {
    state.db.list_control_profiles()
}

#[tauri::command]
pub fn get_active_control_profile(
    state: State<'_, AppState>,
) -> Result<ControlProfileRecord, AppError> {
    state.db.get_active_control_profile()
}

#[tauri::command]
pub async fn upsert_control_profile(
    state: State<'_, AppState>,
    input: UpsertControlProfileInput,
) -> Result<ControlProfileRecord, AppError> {
    let db = state.db.clone();
    let runtime = state.runtime.clone();
    run_blocking(move || {
        let saved = db.upsert_control_profile(&input)?;
        if saved.is_active {
            if let Some(serial) = runtime.active_adb_serial() {
                if let Ok(adb) = AdbBridge::discover_serial(&serial) {
                    if matches!(adb.device_state().as_deref(), Ok("device")) {
                        let _ = adb.apply_display_settings(
                            saved.target_width,
                            saved.target_height,
                            saved.target_dpi,
                            saved.target_fps,
                        );
                    }
                }
            }
        }
        let _ = db.record_diagnostic_event(
            "controls",
            "info",
            &format!("Saved gaming control profile '{}'", saved.name),
            None,
        );
        Ok(saved)
    })
    .await
}

#[tauri::command]
pub async fn set_active_control_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<ControlProfileRecord, AppError> {
    let db = state.db.clone();
    let runtime = state.runtime.clone();
    let coordinator = state.coordinator.clone();
    run_blocking(move || {
        let active = db.set_active_control_profile(&profile_id)?;
        if let Some(serial) = runtime.active_adb_serial() {
            if let Ok(adb) = AdbBridge::discover_serial(&serial) {
                if matches!(adb.device_state().as_deref(), Ok("device")) {
                    let _ = adb.apply_display_settings(
                        active.target_width,
                        active.target_height,
                        active.target_dpi,
                        active.target_fps,
                    );
                }
            }
            if runtime.has_display_window() {
                let _ = coordinator.set_fullscreen(&app, &runtime, active.fullscreen_preferred);
            }
        }
        let _ = db.record_diagnostic_event(
            "controls",
            "info",
            &format!("Activated gaming control profile '{}'", active.name),
            None,
        );
        Ok(active)
    })
    .await
}

#[tauri::command]
pub fn delete_control_profile(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<(), AppError> {
    state.db.delete_control_profile(&profile_id)?;
    let _ = state.db.record_diagnostic_event(
        "controls",
        "info",
        &format!("Deleted custom control profile '{profile_id}'"),
        None,
    );
    Ok(())
}

#[tauri::command]
pub async fn apply_runtime_display_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    width: u32,
    height: u32,
    dpi: u16,
    fps_cap: u16,
    fullscreen: Option<bool>,
) -> Result<RuntimeSessionStatus, AppError> {
    let runtime = state.runtime.clone();
    let coordinator = state.coordinator.clone();
    run_blocking(move || {
        let serial = runtime.active_adb_serial().ok_or_else(|| {
            AppError::runtime(
                "Android runtime is not running; start the runtime first to apply live display settings",
            )
        })?;
        let adb = AdbBridge::discover_serial(&serial)?;
        adb.apply_display_settings(width, height, dpi, fps_cap)?;

        if let Some(fs) = fullscreen {
            if runtime.has_display_window() {
                return coordinator.set_fullscreen(&app, &runtime, fs);
            }
        }
        Ok(coordinator.snapshot(&runtime))
    })
    .await
}

#[tauri::command]
pub fn dispatch_control_action(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: Option<String>,
    host_key: String,
    down: bool,
    norm_x: Option<f64>,
    norm_y: Option<f64>,
) -> Result<InputDispatchResult, AppError> {
    let profile = if let Some(pid) = profile_id {
        state
            .db
            .get_control_profile(&pid)?
            .ok_or_else(|| AppError::validation("control profile not found"))?
    } else {
        state.db.get_active_control_profile()?
    };

    let key_trimmed = host_key.trim();
    let binding = profile
        .bindings
        .iter()
        .find(|b| b.host_key.eq_ignore_ascii_case(key_trimmed))
        .ok_or_else(|| {
            AppError::validation(format!(
                "host key '{key_trimmed}' is not mapped in profile '{}'",
                profile.name
            ))
        })?;

    if binding.android_target == "hotkey:fullscreen" {
        if down {
            let next = !state.runtime.is_display_fullscreen();
            let _ = state
                .coordinator
                .set_fullscreen(&app, &state.runtime, next)?;
        }
        return Ok(InputDispatchResult {
            dispatched: true,
            latency_micros: 0,
            resolved_target: "hotkey:fullscreen".to_string(),
        });
    }

    let events = resolve_binding_qmp_events(binding, down, norm_x, norm_y)?;
    let latency_micros = state.runtime.send_input_events(&events)?;
    Ok(InputDispatchResult {
        dispatched: true,
        latency_micros,
        resolved_target: binding.android_target.clone(),
    })
}

#[tauri::command]
pub fn dispatch_qmp_events(
    state: State<'_, AppState>,
    events: Vec<QmpInputEvent>,
) -> Result<u64, AppError> {
    state.runtime.send_input_events(&events)
}

fn resolve_binding_qmp_events(
    binding: &ff_database::ControlBindingRecord,
    down: bool,
    override_x: Option<f64>,
    override_y: Option<f64>,
) -> Result<Vec<QmpInputEvent>, AppError> {
    let target = binding.android_target.trim();
    if let Some(qcode) = target.strip_prefix("qcode:") {
        return Ok(vec![QmpInputEvent::Key {
            qcode: qcode.to_string(),
            down,
        }]);
    }
    if let Some(btn) = target.strip_prefix("btn:") {
        let mut out = Vec::with_capacity(2);
        if let (Some(nx), Some(ny)) = (override_x.or(binding.norm_x), override_y.or(binding.norm_y))
        {
            out.push(QmpInputEvent::AbsMove {
                norm_x: nx,
                norm_y: ny,
            });
        }
        out.push(QmpInputEvent::MouseButton {
            button: btn.to_string(),
            down,
        });
        return Ok(out);
    }
    if target.starts_with("tap:") || binding.input_kind == "tap_zone" {
        let (nx, ny) = if let (Some(x), Some(y)) =
            (override_x.or(binding.norm_x), override_y.or(binding.norm_y))
        {
            (x, y)
        } else if let Some(rest) = target.strip_prefix("tap:") {
            let (xs, ys) = rest
                .split_once(',')
                .ok_or_else(|| AppError::validation("tap target must look like tap:0.50,0.50"))?;
            let px = xs
                .trim()
                .parse::<f64>()
                .map_err(|_| AppError::validation("invalid tap X coordinate"))?;
            let py = ys
                .trim()
                .parse::<f64>()
                .map_err(|_| AppError::validation("invalid tap Y coordinate"))?;
            (px, py)
        } else {
            return Err(AppError::validation("tap_zone binding missing coordinates"));
        };

        if down {
            return Ok(vec![
                QmpInputEvent::AbsMove {
                    norm_x: nx,
                    norm_y: ny,
                },
                QmpInputEvent::MouseButton {
                    button: "left".to_string(),
                    down: true,
                },
            ]);
        }
        return Ok(vec![QmpInputEvent::MouseButton {
            button: "left".to_string(),
            down: false,
        }]);
    }

    Err(AppError::validation(format!(
        "unsupported binding target '{target}'"
    )))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyGamesSnapshot {
    pub runtime_running: bool,
    pub games: Vec<LibraryGameRecord>,
    pub launch_history: Vec<LaunchHistoryRecord>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLaunchResult {
    pub package_name: String,
    pub pid: Option<u32>,
    pub control_profile_name: Option<String>,
}

#[tauri::command]
pub async fn sync_and_list_my_games(
    state: State<'_, AppState>,
) -> Result<MyGamesSnapshot, AppError> {
    let store = state.store.clone();
    let runtime = state.runtime.clone();
    let db = state.db.clone();
    run_blocking(move || {
        let hints = store.store_library_hints();
        let mut running_pids = std::collections::HashMap::new();
        let mut runtime_running = false;

        if let Some(serial) = runtime.active_adb_serial() {
            if let Ok(adb) = AdbBridge::discover_serial(&serial) {
                if matches!(adb.device_state().as_deref(), Ok("device")) {
                    runtime_running = true;
                    if let Ok(guest_pkgs) = adb.list_third_party_packages_detailed() {
                        let sync_inputs: Vec<GuestPackageSyncInput> = guest_pkgs
                            .iter()
                            .map(|p| GuestPackageSyncInput {
                                package_name: p.package_name.clone(),
                                version_name: p.version_name.clone(),
                                primary_cpu_abi: p.primary_cpu_abi.clone(),
                                first_install_time: p.first_install_time.clone(),
                            })
                            .collect();
                        for gp in &guest_pkgs {
                            if let Some(pid) = gp.running_pid {
                                running_pids.insert(gp.package_name.clone(), pid);
                            }
                        }
                        db.sync_guest_installed_packages(&sync_inputs, &hints)?;
                    }
                }
            }
        }

        let games = db.list_library_games(&hints, &running_pids)?;
        let launch_history = db.list_launch_history(15)?;
        Ok(MyGamesSnapshot {
            runtime_running,
            games,
            launch_history,
        })
    })
    .await
}

#[tauri::command]
pub async fn launch_installed_game(
    app: AppHandle,
    state: State<'_, AppState>,
    package_name: String,
) -> Result<GameLaunchResult, AppError> {
    let pkg = validate_package_name(&package_name)?.to_string();
    let runtime = state.runtime.clone();
    let db = state.db.clone();
    let coordinator = state.coordinator.clone();
    run_blocking(move || {
        let serial = runtime.active_adb_serial().ok_or_else(|| {
            AppError::runtime(
                "Android runtime is not running; start the runtime from Dashboard before playing",
            )
        })?;
        let adb = AdbBridge::discover_serial(&serial)?;
        if adb.device_state()? != "device" {
            return Err(AppError::runtime(
                "Android runtime ADB is not ready yet; wait for boot completion",
            ));
        }
        if !adb.has_package(&pkg)? {
            return Err(AppError::validation(format!(
                "Package '{pkg}' is not currently installed on the Android runtime; sync library to refresh"
            )));
        }

        let ctrl_profile = db.get_control_profile_for_package(&pkg).ok();
        let ctrl_name = ctrl_profile.as_ref().map(|p| p.name.clone());
        if let Some(ref ctrl) = ctrl_profile {
            let _ = db.set_active_control_profile(&ctrl.id);
            let _ = adb.apply_display_settings(
                ctrl.target_width,
                ctrl.target_height,
                ctrl.target_dpi,
                ctrl.target_fps,
            );
            if runtime.has_display_window() && ctrl.fullscreen_preferred {
                let _ = coordinator.set_fullscreen(&app, &runtime, true);
            }
        }
        if runtime.has_display_window() {
            let _ = runtime.focus_display_window();
        }

        adb.launch_package(&pkg)?;
        let mut pid = None;
        for _ in 0..4 {
            pid = adb.package_pid(&pkg).unwrap_or(None);
            if pid.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }

        let _ = db.record_game_launch(&pkg, "launched", Some(&format!("pid={:?}", pid)));
        let _ = db.record_diagnostic_event(
            "library",
            "info",
            &format!("Launched {pkg} on {serial} (pid={:?})", pid),
            None,
        );

        Ok(GameLaunchResult {
            package_name: pkg,
            pid,
            control_profile_name: ctrl_name,
        })
    })
    .await
}

#[tauri::command]
pub async fn stop_running_game(
    state: State<'_, AppState>,
    package_name: String,
) -> Result<(), AppError> {
    let pkg = validate_package_name(&package_name)?.to_string();
    let runtime = state.runtime.clone();
    let db = state.db.clone();
    run_blocking(move || {
        let serial = runtime
            .active_adb_serial()
            .ok_or_else(|| AppError::runtime("Android runtime is not running"))?;
        let adb = AdbBridge::discover_serial(&serial)?;
        adb.force_stop_package(&pkg)?;
        let _ = db.record_diagnostic_event(
            "library",
            "info",
            &format!("Stopped running game {pkg}"),
            None,
        );
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn uninstall_installed_game(
    state: State<'_, AppState>,
    package_name: String,
) -> Result<(), AppError> {
    let pkg = validate_package_name(&package_name)?.to_string();
    let runtime = state.runtime.clone();
    let db = state.db.clone();
    run_blocking(move || {
        let serial = runtime.active_adb_serial().ok_or_else(|| {
            AppError::runtime("Android runtime must be running to uninstall guest packages")
        })?;
        let adb = AdbBridge::discover_serial(&serial)?;
        adb.uninstall_package(&pkg)?;
        if adb.has_package(&pkg)? {
            return Err(AppError::runtime(format!(
                "Android PackageManager still reports '{pkg}' after uninstall"
            )));
        }

        let _ = db.ensure_game_record_for_package(&pkg, None, None, &[], None, None, "uninstalled");
        let _ = db.record_diagnostic_event(
            "library",
            "info",
            &format!("Uninstalled {pkg} from Android runtime {serial}"),
            None,
        );
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn update_installed_game(
    app: AppHandle,
    state: State<'_, AppState>,
    package_name: String,
) -> Result<DownloadRecord, AppError> {
    let pkg = validate_package_name(&package_name)?.to_string();
    let hints = state.store.store_library_hints();
    let hint = hints.get(&pkg).ok_or_else(|| {
        AppError::validation(format!("No FF Store update metadata found for '{pkg}'"))
    })?;
    if !hint.has_authorized_download {
        return Err(AppError::validation(format!(
            "No authorized direct update URL exists for '{pkg}'; import an updated bundle manually."
        )));
    }
    state
        .store
        .start_store_download(app, state.paths.clone(), state.db.clone(), &hint.game_id)
}

#[tauri::command]
pub async fn get_hardware_assessment(
    state: State<'_, AppState>,
) -> Result<HardwareAssessment, AppError> {
    let db = state.db.clone();
    let data_dir = state.paths.data_dir.clone();
    run_blocking(move || {
        let settings = db.get_app_settings()?;
        assess_hardware_with_override(
            &data_dir,
            settings.active_performance_profile,
            Some(settings.custom_vcpu_count),
            Some(settings.custom_memory_mb),
            Some(settings.custom_fps_cap),
        )
    })
    .await
}

#[tauri::command]
pub async fn get_live_telemetry(
    state: State<'_, AppState>,
    mode: Option<MonitoringMode>,
) -> Result<LiveTelemetrySnapshot, AppError> {
    let runtime = state.runtime.clone();
    let data_dir = state.paths.data_dir.clone();
    run_blocking(move || {
        let runtime_pid = runtime.active_pid();
        let effective_mode = mode.unwrap_or_else(|| {
            if runtime_pid.is_some() {
                MonitoringMode::Active
            } else {
                MonitoringMode::Idle
            }
        });
        collect_live_telemetry(&data_dir, runtime_pid, effective_mode)
    })
    .await
}

#[tauri::command]
pub fn get_optional_account_status(
    state: State<'_, AppState>,
) -> Result<OptionalAccountStatus, AppError> {
    let profile = state.db.get_guest_profile()?;
    Ok(OptionalAccountStatus::guest(profile.display_name))
}

#[tauri::command]
pub fn validate_android_package_id(package_name: String) -> Result<String, AppError> {
    Ok(validate_package_name(&package_name)?.to_string())
}

#[tauri::command]
pub fn get_download_queue_status(state: State<'_, AppState>) -> DownloadState {
    match state.db.list_downloads() {
        Ok(rows) if rows.iter().any(|d| d.status == "downloading") => DownloadState::Downloading,
        Ok(rows) if rows.iter().any(|d| d.status == "paused") => DownloadState::Paused,
        _ => DownloadState::Queued,
    }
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
            summary: "Dark gaming dashboard, FF Store, My Games, Downloads, Runtime, Performance, Settings, Account.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 3,
            name: "Local Core & Guest System".to_string(),
            status: "completed",
            summary: "SQLite persistence, migrations, offline guest profiles, settings, diagnostic events.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 4,
            name: "Android Runtime PoC (Phase 01 Foundation)".to_string(),
            status: "completed",
            summary: "Pure 64-bit AOSP 14 boots to sys.boot_completed=1 (~22.8–29.2s) under WHPX + hardware gfxstream (AMD Radeon ES 3.1 / Vulkan 1.3), QMP, ADB device, live PoC APK install/launch/uninstall, and 3-cycle restart/crash recovery verified.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 5,
            name: "FF Runtime Engine & Dashboard (Phase 02)".to_string(),
            status: "completed",
            summary: "Event-driven RuntimeCoordinator wired to Dashboard START/STOP/RESTART, 7-step boot progress, ADB status, Win32 display/fullscreen control, and error recovery.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 6,
            name: "FF Store & Download Pipeline (Phase 03)".to_string(),
            status: "completed",
            summary: "Paginated TTL-cached catalogue, search/categories/featured/details/artwork, event-driven resumable HTTPS downloader, pause/resume/retry/cancel, SHA-256 verification, and SQLite download persistence.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 7,
            name: "Download & APK Manager".to_string(),
            status: "completed",
            summary: "Streaming safe .apk/.apks/.xapk inspector, OBB validator, and atomic adb install-multiple deployment.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 8,
            name: "Gaming Center & My Games".to_string(),
            status: "completed",
            summary: "Live Android package sync via adb pm list packages -3, LAUNCH, UPDATE metadata check, and UNINSTALL verified; Free Fire ARM64 remains blocked on pure x86_64 without licensed ARM translation & GMS.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 9,
            name: "Performance Center & Telemetry".to_string(),
            status: "completed",
            summary: "4 resource profiles (Low Resource, Balanced, Performance, Custom) with host clamping, direct Win32 CPU/RAM/VM tree telemetry, honest sensor boundaries, and adaptive 1.5s/7s/Idle polling.".to_string(),
        },
        PhaseRoadmapItem {
            phase: 10,
            name: "Optional Account System".to_string(),
            status: "in_progress",
            summary: "ff-accounts Guest mode + Windows DPAPI secret protection verified; remote cloud sync API deferred.".to_string(),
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
    fn roadmap_includes_completed_phases() {
        let items = get_roadmap_status();
        assert_eq!(items[0].phase, 0);
        assert_eq!(items[0].status, "completed");
        assert!(items
            .iter()
            .any(|p| p.phase == 7 && p.status == "completed"));
    }

    #[test]
    fn host_diagnostics_command_returns_valid_cpu_info() {
        let diag = get_host_diagnostics().expect("host diagnostics should succeed");
        assert!(diag.cpu_logical_cores >= 1);
        assert!(!diag.cpu_arch.is_empty());
    }

    #[test]
    fn store_catalogue_command_returns_entries() {
        let cat = get_store_catalogue(None, None).expect("catalogue loads");
        assert!(cat.entries.len() >= 3);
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
                custom_vcpu_count: None,
                custom_memory_mb: None,
                custom_fps_cap: None,
            })
            .expect("settings update");

        let runtime = FoundationRuntimeStub;
        let overview = runtime.overview().expect("overview ok");
        let mut bootstrap = AppBootstrap::new("0.1.0", &paths, overview.lifecycle_state.as_str());
        bootstrap.performance_profile = updated.active_performance_profile;

        assert_eq!(bootstrap.performance_profile, PerformanceProfile::Potato);
        assert_eq!(updated.preferred_graphics_backend, GraphicsBackend::Vulkan);
    }

    #[test]
    fn runtime_coordinator_never_reports_false_running_state() {
        use crate::runtime_controller::{RuntimeBootStage, RuntimeCoordinator};
        use ff_runtime_api::RuntimeLifecycleState;
        use ff_vm_manager::QemuWhpxSupervisor;

        let supervisor = QemuWhpxSupervisor::new(true);
        let coordinator = RuntimeCoordinator::new(true);
        let snap = coordinator.snapshot(&supervisor);
        assert_eq!(snap.lifecycle_state, RuntimeLifecycleState::Stopped);
        assert_eq!(snap.boot_stage, RuntimeBootStage::Idle);
        assert_eq!(snap.boot_progress, 0);
        assert!(!snap.display_open);
        assert!(!snap.display_fullscreen);

        let uninit = RuntimeCoordinator::new(false);
        let uninit_sup = QemuWhpxSupervisor::new(false);
        assert_eq!(
            uninit.snapshot(&uninit_sup).lifecycle_state,
            RuntimeLifecycleState::Uninitialized
        );
    }

    #[test]
    fn resolves_keyboard_and_tap_zone_bindings_to_qmp_events() {
        let kb = ff_database::ControlBindingRecord {
            id: "b1".to_string(),
            control_profile_id: "ctrl-default".to_string(),
            action_name: "Forward".to_string(),
            input_kind: "keyboard".to_string(),
            host_key: "KeyW".to_string(),
            android_target: "qcode:w".to_string(),
            norm_x: None,
            norm_y: None,
            sensitivity_mult: 1.0,
            sort_order: 0,
        };
        let evs = resolve_binding_qmp_events(&kb, true, None, None).expect("keyboard resolves");
        assert_eq!(evs.len(), 1);

        let tap = ff_database::ControlBindingRecord {
            id: "b2".to_string(),
            control_profile_id: "ctrl-shooter".to_string(),
            action_name: "Fire".to_string(),
            input_kind: "tap_zone".to_string(),
            host_key: "MouseLeft".to_string(),
            android_target: "tap:0.86,0.74".to_string(),
            norm_x: Some(0.86),
            norm_y: Some(0.74),
            sensitivity_mult: 1.0,
            sort_order: 1,
        };
        let down_evs = resolve_binding_qmp_events(&tap, true, None, None).expect("tap down");
        assert_eq!(down_evs.len(), 2); // AbsMove + MouseButton(down=true)
        let up_evs = resolve_binding_qmp_events(&tap, false, None, None).expect("tap up");
        assert_eq!(up_evs.len(), 1); // MouseButton(down=false)
    }
}

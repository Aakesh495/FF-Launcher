use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use ff_android_manager::AdbBridge;
use ff_apk_manager::{inspect_package_for_abilist, ApkInspectionReport};
use ff_core::{AppError, AppPaths, CoreResult};
use ff_database::{Database, DownloadRecord, StoreLibraryHint, UpsertDownloadInput};
use ff_diagnostics::query_free_disk_mb;
use ff_downloads::{
    download_file_resumable, DownloadProgress, DownloadRequest, DownloadState,
    DOWNLOAD_CTRL_CANCEL, DOWNLOAD_CTRL_PAUSE, DOWNLOAD_CTRL_RUN,
};
use ff_store::{StoreCatalogueCache, StoreEntry, StorePageQuery};
use ff_vm_manager::{validate_storage_headroom, QemuWhpxSupervisor};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tracing::{error, info};

pub const DOWNLOAD_PROGRESS_EVENT: &str = "downloads://progress";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreEntryViewItem {
    #[serde(flatten)]
    pub entry: StoreEntry,
    pub install_status: String,
    pub download_id: Option<String>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorePageResponseDto {
    pub catalogue_version: String,
    pub policy_note: String,
    pub entries: Vec<StoreEntryViewItem>,
    pub categories: Vec<String>,
    pub page: usize,
    pub page_size: usize,
    pub total_entries: usize,
    pub total_pages: usize,
    pub cache_hit: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreInstallResult {
    pub package_name: String,
    pub inspection: ApkInspectionReport,
    pub installed: bool,
}

pub struct StoreDownloadCoordinator {
    cache: StoreCatalogueCache,
    controls: Mutex<HashMap<String, Arc<AtomicU8>>>,
}

impl StoreDownloadCoordinator {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            cache: StoreCatalogueCache::new(data_dir),
            controls: Mutex::new(HashMap::new()),
        }
    }

    pub fn store_library_hints(&self) -> HashMap<String, StoreLibraryHint> {
        let Ok((cat, _)) = self.cache.load_cached() else {
            return HashMap::new();
        };
        cat.entries
            .into_iter()
            .map(|e| {
                let pkg = e.package_name.clone();
                let hint = StoreLibraryHint {
                    game_id: e.id,
                    package_name: pkg.clone(),
                    title: e.title,
                    publisher: e.publisher,
                    category: e.category,
                    version: e.version,
                    min_android_api: e.min_android_api,
                    supported_abis: e.supported_abis,
                    has_authorized_download: e.download_url.is_some(),
                    artwork_url: e.artwork_url,
                    artwork_accent: e.artwork_accent,
                };
                (pkg, hint)
            })
            .collect()
    }

    pub fn query_page(
        &self,
        db: &Database,
        query: Option<String>,
        category: Option<String>,
        featured_only: Option<bool>,
        page: Option<usize>,
        page_size: Option<usize>,
    ) -> CoreResult<StorePageResponseDto> {
        let paged = self.cache.query_page(&StorePageQuery {
            query: query.unwrap_or_default(),
            category,
            featured_only: featured_only.unwrap_or(false),
            page: page.unwrap_or(1),
            page_size: page_size.unwrap_or(4),
        })?;

        let installs: HashMap<String, String> = db
            .list_game_install_states()
            .unwrap_or_default()
            .into_iter()
            .collect();
        let downloads = db.list_downloads().unwrap_or_default();

        let entries = paged
            .entries
            .into_iter()
            .map(|entry| {
                let active_dl = downloads.iter().find(|d| {
                    d.game_id.as_deref() == Some(entry.id.as_str())
                        || d.package_name.as_deref() == Some(entry.package_name.as_str())
                });
                let pkg_install = installs.get(&entry.package_name).cloned();
                let install_status = if let Some(state) = pkg_install {
                    if state == "installed" || state == "installing" {
                        state
                    } else if let Some(dl) = active_dl {
                        match dl.status.as_str() {
                            "queued" | "downloading" | "paused" | "failed" => dl.status.clone(),
                            "completed" => "downloaded".to_string(),
                            _ => state,
                        }
                    } else {
                        state
                    }
                } else if let Some(dl) = active_dl {
                    match dl.status.as_str() {
                        "completed" => "downloaded".to_string(),
                        "cancelled" => "available".to_string(),
                        other => other.to_string(),
                    }
                } else {
                    "available".to_string()
                };

                StoreEntryViewItem {
                    download_id: active_dl.map(|d| d.id.clone()),
                    downloaded_bytes: active_dl.map(|d| d.downloaded_bytes).unwrap_or(0),
                    total_bytes: active_dl.and_then(|d| d.total_bytes).or(entry.size_bytes),
                    entry,
                    install_status,
                }
            })
            .collect();

        Ok(StorePageResponseDto {
            catalogue_version: paged.catalogue_version,
            policy_note: paged.policy_note,
            entries,
            categories: paged.categories,
            page: paged.page,
            page_size: paged.page_size,
            total_entries: paged.total_entries,
            total_pages: paged.total_pages,
            cache_hit: paged.cache_hit,
        })
    }

    pub fn start_store_download(
        self: &Arc<Self>,
        app: AppHandle,
        paths: AppPaths,
        db: Arc<Database>,
        entry_id: &str,
    ) -> CoreResult<DownloadRecord> {
        let (cat, _) = self.cache.load_cached()?;
        let entry = cat.find_by_id(entry_id).cloned().ok_or_else(|| {
            AppError::validation(format!("unknown FF Store entry id: {entry_id}"))
        })?;

        let download_url = entry.download_url.clone().ok_or_else(|| {
            AppError::validation(format!(
                "{} has no authorized downloadable package yet",
                entry.title
            ))
        })?;

        let req_mb = entry
            .size_bytes
            .map(|b| (b / (1024 * 1024)).saturating_add(64))
            .unwrap_or(64);
        validate_storage_headroom(query_free_disk_mb(&paths.downloads_dir), req_mb)?;

        db.upsert_store_game(
            &entry.id,
            &entry.package_name,
            &entry.title,
            &entry.publisher,
            &entry.category,
            &format!("{:?}", entry.distribution_source),
            &entry.version,
            entry.min_android_api,
            &entry.supported_abis,
        )?;

        let dl_id = sanitize_dl_id(&entry.id);
        let file_name = format!("{dl_id}.apk");
        let dest = paths.downloads_dir.join(&file_name);

        let initial_input = UpsertDownloadInput {
            id: dl_id.clone(),
            game_id: Some(entry.id.clone()),
            source_url: download_url.clone(),
            destination_path: dest.display().to_string(),
            total_bytes: entry.size_bytes,
            downloaded_bytes: 0,
            sha256: entry.sha256.clone(),
            status: "queued".to_string(),
            error_message: None,
        };
        db.upsert_download(&initial_input)?;

        let record = db.get_download(&dl_id)?.ok_or_else(|| AppError::Internal {
            message: "failed reloading queued download record".to_string(),
        })?;
        let _ = app.emit(DOWNLOAD_PROGRESS_EVENT, &record);

        self.spawn_download_task(
            app,
            paths,
            db,
            dl_id,
            Some(entry.id),
            download_url,
            file_name,
            entry.sha256,
        )?;
        Ok(record)
    }

    pub fn pause_download(
        &self,
        app: &AppHandle,
        db: &Database,
        download_id: &str,
    ) -> CoreResult<DownloadRecord> {
        if let Ok(guard) = self.controls.lock() {
            if let Some(ctrl) = guard.get(download_id) {
                ctrl.store(DOWNLOAD_CTRL_PAUSE, Ordering::SeqCst);
            }
        }
        let rec = db
            .get_download(download_id)?
            .ok_or_else(|| AppError::validation("unknown download id"))?;
        if rec.status == "queued" {
            db.upsert_download(&UpsertDownloadInput {
                id: rec.id.clone(),
                game_id: rec.game_id.clone(),
                source_url: rec.source_url.clone(),
                destination_path: rec.destination_path.clone(),
                total_bytes: rec.total_bytes,
                downloaded_bytes: rec.downloaded_bytes,
                sha256: rec.sha256.clone(),
                status: "paused".to_string(),
                error_message: None,
            })?;
        }
        let updated = db.get_download(download_id)?.unwrap_or(rec);
        let _ = app.emit(DOWNLOAD_PROGRESS_EVENT, &updated);
        Ok(updated)
    }

    pub fn cancel_download(
        &self,
        app: &AppHandle,
        db: &Database,
        download_id: &str,
    ) -> CoreResult<DownloadRecord> {
        let mut active_task = false;
        if let Ok(guard) = self.controls.lock() {
            if let Some(ctrl) = guard.get(download_id) {
                ctrl.store(DOWNLOAD_CTRL_CANCEL, Ordering::SeqCst);
                active_task = true;
            }
        }
        let rec = db
            .get_download(download_id)?
            .ok_or_else(|| AppError::validation("unknown download id"))?;
        if !active_task {
            let part_path = format!("{}.part", rec.destination_path);
            let _ = std::fs::remove_file(&part_path);
            db.upsert_download(&UpsertDownloadInput {
                id: rec.id.clone(),
                game_id: rec.game_id.clone(),
                source_url: rec.source_url.clone(),
                destination_path: rec.destination_path.clone(),
                total_bytes: rec.total_bytes,
                downloaded_bytes: 0,
                sha256: rec.sha256.clone(),
                status: "cancelled".to_string(),
                error_message: None,
            })?;
        }
        let updated = db.get_download(download_id)?.unwrap_or(rec);
        let _ = app.emit(DOWNLOAD_PROGRESS_EVENT, &updated);
        Ok(updated)
    }

    pub fn resume_or_retry_download(
        self: &Arc<Self>,
        app: AppHandle,
        paths: AppPaths,
        db: Arc<Database>,
        download_id: &str,
    ) -> CoreResult<DownloadRecord> {
        let rec = db
            .get_download(download_id)?
            .ok_or_else(|| AppError::validation("unknown download id"))?;
        let file_name = Path::new(&rec.destination_path)
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| AppError::validation("invalid download destination filename"))?
            .to_string();

        db.upsert_download(&UpsertDownloadInput {
            id: rec.id.clone(),
            game_id: rec.game_id.clone(),
            source_url: rec.source_url.clone(),
            destination_path: rec.destination_path.clone(),
            total_bytes: rec.total_bytes,
            downloaded_bytes: rec.downloaded_bytes,
            sha256: rec.sha256.clone(),
            status: "queued".to_string(),
            error_message: None,
        })?;
        let updated = db.get_download(download_id)?.unwrap_or(rec.clone());
        let _ = app.emit(DOWNLOAD_PROGRESS_EVENT, &updated);

        self.spawn_download_task(
            app,
            paths,
            db,
            rec.id,
            rec.game_id,
            rec.source_url,
            file_name,
            rec.sha256,
        )?;
        Ok(updated)
    }

    pub fn install_downloaded(
        &self,
        db: &Database,
        runtime: &QemuWhpxSupervisor,
        download_id: &str,
        user_confirmed: bool,
    ) -> CoreResult<StoreInstallResult> {
        if !user_confirmed {
            return Err(AppError::validation(
                "Package installation requires explicit user confirmation",
            ));
        }
        let rec = db
            .get_download(download_id)?
            .ok_or_else(|| AppError::validation("download entry not found"))?;
        if rec.status != "completed" {
            return Err(AppError::validation(
                "package download must complete SHA-256 verification before installing",
            ));
        }

        let pkg_path = Path::new(&rec.destination_path);
        install_verified_package_with_tracking(
            db,
            runtime,
            pkg_path,
            rec.game_id.as_deref(),
            Some(rec.destination_path.as_str()),
            true,
        )
    }

    pub fn install_local_bundle(
        &self,
        db: &Database,
        runtime: &QemuWhpxSupervisor,
        package_path: &Path,
        user_confirmed: bool,
    ) -> CoreResult<StoreInstallResult> {
        install_verified_package_with_tracking(
            db,
            runtime,
            package_path,
            None,
            None,
            user_confirmed,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_download_task(
        self: &Arc<Self>,
        app: AppHandle,
        paths: AppPaths,
        db: Arc<Database>,
        dl_id: String,
        game_id: Option<String>,
        source_url: String,
        file_name: String,
        sha256: Option<String>,
    ) -> CoreResult<()> {
        let ctrl = Arc::new(AtomicU8::new(DOWNLOAD_CTRL_RUN));
        {
            let mut guard = self
                .controls
                .lock()
                .map_err(|_| AppError::runtime("download coordinator lock poisoned"))?;
            if guard.contains_key(&dl_id) {
                return Err(AppError::runtime("download is already active"));
            }
            guard.insert(dl_id.clone(), Arc::clone(&ctrl));
        }

        let coordinator = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            let req = DownloadRequest {
                id: dl_id.clone(),
                url: source_url.clone(),
                file_name,
                expected_sha256: sha256.clone(),
            };
            let dest_str = paths
                .downloads_dir
                .join(&req.file_name)
                .display()
                .to_string();

            let db_prog = Arc::clone(&db);
            let app_prog = app.clone();
            let game_id_prog = game_id.clone();
            let url_prog = source_url.clone();
            let sha_prog = sha256.clone();

            let res = download_file_resumable(
                &req,
                &paths.downloads_dir,
                ctrl,
                move |p: &DownloadProgress| {
                    let status_str = download_state_to_str(p.state).to_string();
                    let _ = db_prog.upsert_download(&UpsertDownloadInput {
                        id: p.id.clone(),
                        game_id: game_id_prog.clone(),
                        source_url: url_prog.clone(),
                        destination_path: p.destination_path.clone(),
                        total_bytes: p.total_bytes,
                        downloaded_bytes: p.downloaded_bytes,
                        sha256: sha_prog.clone(),
                        status: status_str,
                        error_message: None,
                    });
                    if let Ok(Some(rec)) = db_prog.get_download(&p.id) {
                        let _ = app_prog.emit(DOWNLOAD_PROGRESS_EVENT, &rec);
                    }
                },
            )
            .await;

            match res {
                Ok(final_prog) => {
                    if final_prog.state == DownloadState::Completed {
                        if let Some(gid) = &game_id {
                            let _ = db.mark_package_install_state(
                                gid,
                                "downloaded",
                                Some(&final_prog.destination_path),
                                sha256.as_deref(),
                            );
                        }
                        let _ = db.record_diagnostic_event(
                            "downloads",
                            "info",
                            &format!("Completed & SHA-256 verified download {}", final_prog.id),
                            None,
                        );
                        info!(id = %final_prog.id, verified = final_prog.sha256_verified, "download completed");
                    }
                }
                Err(err) => {
                    let msg = err.to_string();
                    error!(id = %dl_id, error = %msg, "download task failed");
                    let _ = db.upsert_download(&UpsertDownloadInput {
                        id: dl_id.clone(),
                        game_id: game_id.clone(),
                        source_url,
                        destination_path: dest_str,
                        total_bytes: None,
                        downloaded_bytes: 0,
                        sha256,
                        status: "failed".to_string(),
                        error_message: Some(msg.clone()),
                    });
                    if let Ok(Some(rec)) = db.get_download(&dl_id) {
                        let _ = app.emit(DOWNLOAD_PROGRESS_EVENT, &rec);
                    }
                    let _ = db.record_diagnostic_event("downloads", "error", &msg, None);
                }
            }

            if let Ok(mut guard) = coordinator.controls.lock() {
                guard.remove(&dl_id);
            }
        });

        Ok(())
    }
}

fn install_verified_package_with_tracking(
    db: &Database,
    runtime: &QemuWhpxSupervisor,
    package_path: &Path,
    game_id: Option<&str>,
    recorded_path: Option<&str>,
    user_confirmed: bool,
) -> CoreResult<StoreInstallResult> {
    if !user_confirmed {
        return Err(AppError::validation(
            "Package installation requires explicit user confirmation",
        ));
    }

    let serial = runtime.active_adb_serial().ok_or_else(|| {
        AppError::runtime(
            "Android runtime is not running; start the runtime from Dashboard before installing",
        )
    })?;
    let adb = AdbBridge::discover_serial(&serial)?;
    if adb.device_state()? != "device" {
        return Err(AppError::runtime(
            "Android runtime ADB is not in 'device' state yet; wait for boot to finish",
        ));
    }

    let api = adb.api_level().unwrap_or(34);
    let abis = adb
        .supported_abis()
        .unwrap_or_else(|_| vec!["x86_64".to_string()]);
    let abi_refs: Vec<&str> = abis.iter().map(String::as_str).collect();
    let preview = inspect_package_for_abilist(package_path, api, &abi_refs)?;

    if let Some(gid) = game_id {
        let _ =
            db.mark_package_install_state(gid, "installing", recorded_path, Some(&preview.sha256));
    }

    match adb.install_package_bundle(package_path, user_confirmed) {
        Ok(inspection) => {
            let pkg_name = inspection
                .package_name
                .clone()
                .ok_or_else(|| AppError::validation("package missing packageName"))?;
            if let Some(gid) = game_id {
                let _ = db.mark_package_install_state(
                    gid,
                    "installed",
                    recorded_path,
                    Some(&inspection.sha256),
                );
            } else {
                let path_str = package_path.display().to_string();
                let _ = db.ensure_game_record_for_package(
                    &pkg_name,
                    None,
                    inspection.version_name.as_deref(),
                    &inspection.supported_abis,
                    Some(&path_str),
                    Some(&inspection.sha256),
                    "installed",
                );
            }
            let _ = db.record_diagnostic_event(
                "apk",
                "info",
                &format!(
                    "Installed verified package {pkg_name} ({:?}) onto runtime {serial}",
                    inspection.format
                ),
                None,
            );
            Ok(StoreInstallResult {
                package_name: pkg_name,
                inspection,
                installed: true,
            })
        }
        Err(err) => {
            if let Some(gid) = game_id {
                let _ = db.mark_package_install_state(
                    gid,
                    "failed",
                    recorded_path,
                    Some(&preview.sha256),
                );
            }
            let _ = db.record_diagnostic_event(
                "apk",
                "error",
                &format!("Package installation failed: {err}"),
                None,
            );
            Err(err)
        }
    }
}

fn sanitize_dl_id(entry_id: &str) -> String {
    entry_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn download_state_to_str(state: DownloadState) -> &'static str {
    match state {
        DownloadState::Queued => "queued",
        DownloadState::Downloading => "downloading",
        DownloadState::Paused => "paused",
        DownloadState::Completed => "completed",
        DownloadState::Failed => "failed",
        DownloadState::Cancelled => "cancelled",
    }
}

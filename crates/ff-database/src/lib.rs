pub mod migrations;
pub mod models;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

use ff_core::{AppError, CoreResult, PerformanceProfile};
use ff_runtime_api::VmResourceSpec;
use rusqlite::{params, Connection};
use tracing::info;

use crate::migrations::{map_db_err, run_migrations};
use crate::models::{
    graphics_backend_to_str, parse_graphics_backend, parse_performance_profile,
    performance_profile_to_str,
};
pub use crate::models::{
    AppSettingsRecord, ControlBindingRecord, ControlProfileRecord, DiagnosticEventRecord,
    DownloadRecord, GuestPackageSyncInput, LaunchHistoryRecord, LibraryGameRecord,
    LocalProfileRecord, StoreLibraryHint, UpdateAppSettingsInput, UpsertControlBindingInput,
    UpsertControlProfileInput, UpsertDownloadInput,
};

pub const DEFAULT_GUEST_PROFILE_ID: &str = "guest-default";

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// Opens (or creates) the local SQLite database, verifies integrity with `quick_check`,
    /// applies pending migrations, and ensures the default Guest profile + settings exist.
    pub fn open(db_path: &Path) -> CoreResult<Self> {
        let mut conn = Connection::open(db_path).map_err(map_db_err)?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(map_db_err)?;

        let integrity: String = conn
            .query_row("PRAGMA quick_check", [], |row| row.get(0))
            .map_err(map_db_err)?;
        if integrity != "ok" {
            return Err(AppError::Internal {
                message: format!("SQLite integrity check failed: {integrity}"),
            });
        }

        run_migrations(&mut conn)?;
        seed_guest_defaults(&mut conn)?;

        info!(path = %db_path.display(), "SQLite local core database initialized");

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        let mut conn = Connection::open_in_memory().map_err(map_db_err)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(map_db_err)?;
        run_migrations(&mut conn)?;
        seed_guest_defaults(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn get_guest_profile(&self) -> CoreResult<LocalProfileRecord> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, display_name, is_guest, created_at
             FROM local_profiles WHERE id = ?1",
            [DEFAULT_GUEST_PROFILE_ID],
            |row| {
                let is_guest_int: i64 = row.get(2)?;
                Ok(LocalProfileRecord {
                    id: row.get(0)?,
                    display_name: row.get(1)?,
                    is_guest: is_guest_int == 1,
                    created_at: row.get(3)?,
                })
            },
        )
        .map_err(map_db_err)
    }

    pub fn update_guest_display_name(&self, display_name: &str) -> CoreResult<LocalProfileRecord> {
        let trimmed = display_name.trim();
        if trimmed.is_empty() || trimmed.len() > 40 {
            return Err(AppError::validation(
                "display name must be between 1 and 40 characters",
            ));
        }

        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE local_profiles
             SET display_name = ?1, updated_at = datetime('now')
             WHERE id = ?2",
            params![trimmed, DEFAULT_GUEST_PROFILE_ID],
        )
        .map_err(map_db_err)?;
        drop(conn);

        self.get_guest_profile()
    }

    pub fn get_app_settings(&self) -> CoreResult<AppSettingsRecord> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT profile_id, active_performance_profile, preferred_graphics_backend,
                    reduce_ui_animations, adaptive_monitoring_enabled,
                    custom_vcpu_count, custom_memory_mb, custom_fps_cap, updated_at
             FROM app_settings WHERE profile_id = ?1",
            [DEFAULT_GUEST_PROFILE_ID],
            |row| {
                let profile_str: String = row.get(1)?;
                let graphics_str: String = row.get(2)?;
                let reduce_anim: i64 = row.get(3)?;
                let adaptive_mon: i64 = row.get(4)?;
                let custom_vcpu: u8 = row.get(5)?;
                let custom_mem: u32 = row.get(6)?;
                let custom_fps: u16 = row.get(7)?;
                Ok((
                    row.get::<_, String>(0)?,
                    profile_str,
                    graphics_str,
                    reduce_anim == 1,
                    adaptive_mon == 1,
                    custom_vcpu,
                    custom_mem,
                    custom_fps,
                    row.get::<_, String>(8)?,
                ))
            },
        )
        .map_err(map_db_err)
        .and_then(
            |(
                profile_id,
                profile_str,
                graphics_str,
                reduce_ui_animations,
                adaptive_monitoring_enabled,
                custom_vcpu_count,
                custom_memory_mb,
                custom_fps_cap,
                updated_at,
            )| {
                let active_performance_profile = parse_performance_profile(&profile_str)
                    .ok_or_else(|| AppError::Internal {
                        message: format!("invalid stored performance profile: {profile_str}"),
                    })?;
                let preferred_graphics_backend =
                    parse_graphics_backend(&graphics_str).ok_or_else(|| AppError::Internal {
                        message: format!("invalid stored graphics backend: {graphics_str}"),
                    })?;
                Ok(AppSettingsRecord {
                    profile_id,
                    active_performance_profile,
                    preferred_graphics_backend,
                    reduce_ui_animations,
                    adaptive_monitoring_enabled,
                    custom_vcpu_count,
                    custom_memory_mb,
                    custom_fps_cap,
                    updated_at,
                })
            },
        )
    }

    pub fn update_app_settings(
        &self,
        input: &UpdateAppSettingsInput,
    ) -> CoreResult<AppSettingsRecord> {
        let current = self.get_app_settings()?;
        let custom_vcpu = input.custom_vcpu_count.unwrap_or(current.custom_vcpu_count);
        let custom_mem = input.custom_memory_mb.unwrap_or(current.custom_memory_mb);
        let custom_fps = input.custom_fps_cap.unwrap_or(current.custom_fps_cap);

        if !(1..=32).contains(&custom_vcpu) {
            return Err(AppError::validation(
                "customVcpuCount must be between 1 and 32",
            ));
        }
        if !(512..=32768).contains(&custom_mem) {
            return Err(AppError::validation(
                "customMemoryMb must be between 512 and 32768",
            ));
        }
        if !(15..=144).contains(&custom_fps) {
            return Err(AppError::validation(
                "customFpsCap must be between 15 and 144",
            ));
        }

        let profile_str = performance_profile_to_str(input.active_performance_profile);
        let graphics_str = graphics_backend_to_str(input.preferred_graphics_backend);
        let reduce_int = if input.reduce_ui_animations { 1 } else { 0 };
        let adaptive_int = if input.adaptive_monitoring_enabled {
            1
        } else {
            0
        };

        let conn = self.lock_conn()?;
        let tx = conn.unchecked_transaction().map_err(map_db_err)?;

        tx.execute(
            "UPDATE app_settings
             SET active_performance_profile = ?1,
                 preferred_graphics_backend = ?2,
                 reduce_ui_animations = ?3,
                 adaptive_monitoring_enabled = ?4,
                 custom_vcpu_count = ?5,
                 custom_memory_mb = ?6,
                 custom_fps_cap = ?7,
                 updated_at = datetime('now')
             WHERE profile_id = ?8",
            params![
                profile_str,
                graphics_str,
                reduce_int,
                adaptive_int,
                custom_vcpu,
                custom_mem,
                custom_fps,
                DEFAULT_GUEST_PROFILE_ID
            ],
        )
        .map_err(map_db_err)?;

        tx.execute(
            "UPDATE gaming_profiles
             SET is_active = CASE WHEN performance_mode = ?1 THEN 1 ELSE 0 END
             WHERE profile_id = ?2",
            params![profile_str, DEFAULT_GUEST_PROFILE_ID],
        )
        .map_err(map_db_err)?;

        tx.commit().map_err(map_db_err)?;
        drop(conn);

        self.get_app_settings()
    }

    pub fn get_active_runtime_id(&self) -> CoreResult<String> {
        let conn = self.lock_conn()?;
        let runtime_id: String = conn
            .query_row(
                "SELECT active_runtime_id FROM app_settings WHERE profile_id = ?1",
                [DEFAULT_GUEST_PROFILE_ID],
                |row| row.get(0),
            )
            .map_err(map_db_err)?;
        Ok(runtime_id)
    }

    pub fn set_active_runtime_id(&self, runtime_id: &str) -> CoreResult<String> {
        let trimmed = runtime_id.trim();
        if trimmed != "ff-aosp-x86_64" && trimmed != "ff-aosp-arm64-tcg" {
            return Err(AppError::validation(
                "runtimeId must be 'ff-aosp-x86_64' or 'ff-aosp-arm64-tcg'",
            ));
        }
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE app_settings
             SET active_runtime_id = ?1,
                 updated_at = datetime('now')
             WHERE profile_id = ?2",
            params![trimmed, DEFAULT_GUEST_PROFILE_ID],
        )
        .map_err(map_db_err)?;
        drop(conn);
        self.get_active_runtime_id()
    }

    pub fn record_diagnostic_event(
        &self,
        category: &str,
        severity: &str,
        message: &str,
        details_json: Option<&str>,
    ) -> CoreResult<()> {
        if !matches!(severity, "info" | "warning" | "error") {
            return Err(AppError::validation(
                "severity must be info, warning, or error",
            ));
        }

        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO diagnostic_events (category, severity, message, details_json)
             VALUES (?1, ?2, ?3, ?4)",
            params![category, severity, message, details_json],
        )
        .map_err(map_db_err)?;
        Ok(())
    }

    pub fn list_recent_diagnostic_events(
        &self,
        limit: usize,
    ) -> CoreResult<Vec<DiagnosticEventRecord>> {
        let clamped = limit.clamp(1, 100) as i64;
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, category, severity, message, created_at
                 FROM diagnostic_events
                 ORDER BY id DESC
                 LIMIT ?1",
            )
            .map_err(map_db_err)?;

        let rows = stmt
            .query_map([clamped], |row| {
                Ok(DiagnosticEventRecord {
                    id: row.get(0)?,
                    category: row.get(1)?,
                    severity: row.get(2)?,
                    message: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })
            .map_err(map_db_err)?;

        let mut events = Vec::new();
        for row in rows {
            events.push(row.map_err(map_db_err)?);
        }
        Ok(events)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_store_game(
        &self,
        id: &str,
        package_name: &str,
        title: &str,
        publisher: &str,
        category: &str,
        source_type: &str,
        version: &str,
        min_android_api: u32,
        supported_abis: &[String],
    ) -> CoreResult<()> {
        let abis_json = supported_abis.join(",");
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO games (id, package_name, title, publisher, category, source_type, version, min_android_api, supported_abis)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               publisher = excluded.publisher,
               category = excluded.category,
               source_type = excluded.source_type,
               version = excluded.version,
               min_android_api = excluded.min_android_api,
               supported_abis = excluded.supported_abis",
            params![
                id,
                package_name,
                title,
                publisher,
                category,
                source_type,
                version,
                min_android_api as i64,
                abis_json
            ],
        )
        .map_err(map_db_err)?;
        Ok(())
    }

    pub fn upsert_download(&self, input: &UpsertDownloadInput) -> CoreResult<()> {
        if !matches!(
            input.status.as_str(),
            "queued" | "downloading" | "paused" | "completed" | "failed" | "cancelled"
        ) {
            return Err(AppError::validation("invalid download status"));
        }
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO downloads (
                id, game_id, source_url, destination_path, total_bytes, downloaded_bytes,
                sha256, status, error_message, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, datetime('now'))
             ON CONFLICT(id) DO UPDATE SET
                game_id = excluded.game_id,
                source_url = excluded.source_url,
                destination_path = excluded.destination_path,
                total_bytes = excluded.total_bytes,
                downloaded_bytes = excluded.downloaded_bytes,
                sha256 = excluded.sha256,
                status = excluded.status,
                error_message = excluded.error_message,
                updated_at = datetime('now')",
            params![
                input.id,
                input.game_id,
                input.source_url,
                input.destination_path,
                input.total_bytes.map(|b| b as i64),
                input.downloaded_bytes as i64,
                input.sha256,
                input.status,
                input.error_message,
            ],
        )
        .map_err(map_db_err)?;
        Ok(())
    }

    pub fn list_downloads(&self) -> CoreResult<Vec<DownloadRecord>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT d.id, d.game_id, g.package_name, g.title, d.source_url, d.destination_path,
                        d.total_bytes, d.downloaded_bytes, d.sha256, d.status, d.error_message, d.updated_at
                 FROM downloads d
                 LEFT JOIN games g ON g.id = d.game_id
                 ORDER BY d.updated_at DESC, d.rowid DESC",
            )
            .map_err(map_db_err)?;

        let rows = stmt
            .query_map([], |row| {
                let total: Option<i64> = row.get(6)?;
                let downloaded: i64 = row.get(7)?;
                Ok(DownloadRecord {
                    id: row.get(0)?,
                    game_id: row.get(1)?,
                    package_name: row.get(2)?,
                    title: row.get(3)?,
                    source_url: row.get(4)?,
                    destination_path: row.get(5)?,
                    total_bytes: total.and_then(|v| u64::try_from(v).ok()),
                    downloaded_bytes: u64::try_from(downloaded).unwrap_or(0),
                    sha256: row.get(8)?,
                    status: row.get(9)?,
                    error_message: row.get(10)?,
                    updated_at: row.get(11)?,
                })
            })
            .map_err(map_db_err)?;

        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(map_db_err)?);
        }
        Ok(list)
    }

    pub fn get_download(&self, id: &str) -> CoreResult<Option<DownloadRecord>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT d.id, d.game_id, g.package_name, g.title, d.source_url, d.destination_path,
                        d.total_bytes, d.downloaded_bytes, d.sha256, d.status, d.error_message, d.updated_at
                 FROM downloads d
                 LEFT JOIN games g ON g.id = d.game_id
                 WHERE d.id = ?1",
            )
            .map_err(map_db_err)?;

        let mut rows = stmt
            .query_map([id], |row| {
                let total: Option<i64> = row.get(6)?;
                let downloaded: i64 = row.get(7)?;
                Ok(DownloadRecord {
                    id: row.get(0)?,
                    game_id: row.get(1)?,
                    package_name: row.get(2)?,
                    title: row.get(3)?,
                    source_url: row.get(4)?,
                    destination_path: row.get(5)?,
                    total_bytes: total.and_then(|v| u64::try_from(v).ok()),
                    downloaded_bytes: u64::try_from(downloaded).unwrap_or(0),
                    sha256: row.get(8)?,
                    status: row.get(9)?,
                    error_message: row.get(10)?,
                    updated_at: row.get(11)?,
                })
            })
            .map_err(map_db_err)?;

        match rows.next() {
            Some(row) => Ok(Some(row.map_err(map_db_err)?)),
            None => Ok(None),
        }
    }

    pub fn mark_package_install_state(
        &self,
        game_id: &str,
        install_state: &str,
        apk_path: Option<&str>,
        apk_sha256: Option<&str>,
    ) -> CoreResult<()> {
        if !matches!(
            install_state,
            "downloaded" | "installing" | "installed" | "failed" | "uninstalled"
        ) {
            return Err(AppError::validation("invalid game_installations state"));
        }
        let inst_id = format!("inst-{game_id}");
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO game_installations (
                id, game_id, runtime_instance_id, install_state, apk_path, apk_sha256, installed_at, updated_at
             ) VALUES (
                ?1, ?2, 'default-instance', ?3, ?4, ?5,
                CASE WHEN ?3 = 'installed' THEN datetime('now') ELSE NULL END,
                datetime('now')
             )
             ON CONFLICT(game_id, runtime_instance_id) DO UPDATE SET
                install_state = excluded.install_state,
                apk_path = COALESCE(excluded.apk_path, game_installations.apk_path),
                apk_sha256 = COALESCE(excluded.apk_sha256, game_installations.apk_sha256),
                installed_at = CASE WHEN excluded.install_state = 'installed' THEN datetime('now') ELSE game_installations.installed_at END,
                updated_at = datetime('now')",
            params![inst_id, game_id, install_state, apk_path, apk_sha256],
        )
        .map_err(map_db_err)?;
        Ok(())
    }

    pub fn list_game_install_states(&self) -> CoreResult<Vec<(String, String)>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT g.package_name, gi.install_state
                 FROM game_installations gi
                 JOIN games g ON g.id = gi.game_id
                 WHERE gi.runtime_instance_id = 'default-instance'",
            )
            .map_err(map_db_err)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(map_db_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_db_err)?);
        }
        Ok(out)
    }

    /// Lists all gaming control profiles with their ordered key/mouse bindings.
    pub fn list_control_profiles(&self) -> CoreResult<Vec<ControlProfileRecord>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, profile_id, name, package_name, is_active,
                        aim_sensitivity, mouse_dpi_scale, invert_y, fullscreen_preferred,
                        target_width, target_height, target_dpi, target_fps, updated_at
                 FROM control_profiles
                 WHERE profile_id = ?1
                 ORDER BY is_active DESC, (CASE WHEN id = 'ctrl-default' THEN 0 ELSE 1 END), name ASC",
            )
            .map_err(map_db_err)?;

        let mut profiles = stmt
            .query_map([DEFAULT_GUEST_PROFILE_ID], |row| {
                Ok(ControlProfileRecord {
                    id: row.get(0)?,
                    profile_id: row.get(1)?,
                    name: row.get(2)?,
                    package_name: row.get(3)?,
                    is_active: row.get::<_, i64>(4)? == 1,
                    aim_sensitivity: row.get(5)?,
                    mouse_dpi_scale: row.get(6)?,
                    invert_y: row.get::<_, i64>(7)? == 1,
                    fullscreen_preferred: row.get::<_, i64>(8)? == 1,
                    target_width: row.get(9)?,
                    target_height: row.get(10)?,
                    target_dpi: row.get(11)?,
                    target_fps: row.get(12)?,
                    updated_at: row.get(13)?,
                    bindings: Vec::new(),
                })
            })
            .map_err(map_db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_db_err)?;

        for prof in &mut profiles {
            prof.bindings = query_control_bindings(&conn, &prof.id)?;
        }
        Ok(profiles)
    }

    pub fn get_control_profile(&self, id: &str) -> CoreResult<Option<ControlProfileRecord>> {
        let profiles = self.list_control_profiles()?;
        Ok(profiles.into_iter().find(|p| p.id == id))
    }

    pub fn get_active_control_profile(&self) -> CoreResult<ControlProfileRecord> {
        let profiles = self.list_control_profiles()?;
        profiles
            .into_iter()
            .find(|p| p.is_active)
            .ok_or_else(|| AppError::Internal {
                message: "no active control profile exists".to_string(),
            })
    }

    pub fn get_control_profile_for_package(
        &self,
        package_name: &str,
    ) -> CoreResult<ControlProfileRecord> {
        let profiles = self.list_control_profiles()?;
        if let Some(pkg_match) = profiles
            .iter()
            .find(|p| p.package_name.as_deref() == Some(package_name))
            .cloned()
        {
            return Ok(pkg_match);
        }
        profiles
            .into_iter()
            .find(|p| p.is_active)
            .ok_or_else(|| AppError::Internal {
                message: "no active control profile exists".to_string(),
            })
    }

    pub fn upsert_control_profile(
        &self,
        input: &UpsertControlProfileInput,
    ) -> CoreResult<ControlProfileRecord> {
        validate_control_profile_input(input)?;
        let clean_name = input.name.trim();
        let clean_pkg = input
            .package_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let conn = self.lock_conn()?;
        let tx = conn.unchecked_transaction().map_err(map_db_err)?;

        tx.execute(
            "INSERT INTO control_profiles (
                id, profile_id, name, package_name, is_active,
                aim_sensitivity, mouse_dpi_scale, invert_y, fullscreen_preferred,
                target_width, target_height, target_dpi, target_fps, updated_at
             ) VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, datetime('now'))
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                package_name = excluded.package_name,
                aim_sensitivity = excluded.aim_sensitivity,
                mouse_dpi_scale = excluded.mouse_dpi_scale,
                invert_y = excluded.invert_y,
                fullscreen_preferred = excluded.fullscreen_preferred,
                target_width = excluded.target_width,
                target_height = excluded.target_height,
                target_dpi = excluded.target_dpi,
                target_fps = excluded.target_fps,
                updated_at = datetime('now')",
            params![
                input.id.trim(),
                DEFAULT_GUEST_PROFILE_ID,
                clean_name,
                clean_pkg,
                input.aim_sensitivity,
                input.mouse_dpi_scale,
                if input.invert_y { 1 } else { 0 },
                if input.fullscreen_preferred { 1 } else { 0 },
                input.target_width,
                input.target_height,
                input.target_dpi,
                input.target_fps,
            ],
        )
        .map_err(map_db_err)?;

        tx.execute(
            "DELETE FROM control_bindings WHERE control_profile_id = ?1",
            [input.id.trim()],
        )
        .map_err(map_db_err)?;

        for (idx, b) in input.bindings.iter().enumerate() {
            tx.execute(
                "INSERT INTO control_bindings (
                    id, control_profile_id, action_name, input_kind,
                    host_key, android_target, norm_x, norm_y, sensitivity_mult, sort_order
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    b.id.trim(),
                    input.id.trim(),
                    b.action_name.trim(),
                    b.input_kind.trim(),
                    b.host_key.trim(),
                    b.android_target.trim(),
                    b.norm_x,
                    b.norm_y,
                    b.sensitivity_mult,
                    idx as i32
                ],
            )
            .map_err(map_db_err)?;
        }

        tx.commit().map_err(map_db_err)?;
        drop(conn);

        self.get_control_profile(input.id.trim())?
            .ok_or_else(|| AppError::Internal {
                message: "upserted control profile not found".to_string(),
            })
    }

    pub fn set_active_control_profile(&self, id: &str) -> CoreResult<ControlProfileRecord> {
        let trimmed = id.trim();
        let conn = self.lock_conn()?;
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(1) FROM control_profiles WHERE id = ?1 AND profile_id = ?2",
                params![trimmed, DEFAULT_GUEST_PROFILE_ID],
                |row| row.get(0),
            )
            .map_err(map_db_err)?;
        if exists == 0 {
            return Err(AppError::validation(format!(
                "control profile '{trimmed}' does not exist"
            )));
        }

        let tx = conn.unchecked_transaction().map_err(map_db_err)?;
        tx.execute(
            "UPDATE control_profiles
             SET is_active = CASE WHEN id = ?1 THEN 1 ELSE 0 END,
                 updated_at = datetime('now')
             WHERE profile_id = ?2",
            params![trimmed, DEFAULT_GUEST_PROFILE_ID],
        )
        .map_err(map_db_err)?;
        tx.commit().map_err(map_db_err)?;
        drop(conn);

        self.get_active_control_profile()
    }

    pub fn delete_control_profile(&self, id: &str) -> CoreResult<()> {
        let trimmed = id.trim();
        if trimmed == "ctrl-default" {
            return Err(AppError::validation(
                "cannot delete the built-in default control profile",
            ));
        }
        let conn = self.lock_conn()?;
        let tx = conn.unchecked_transaction().map_err(map_db_err)?;
        tx.execute(
            "DELETE FROM control_profiles WHERE id = ?1 AND profile_id = ?2",
            params![trimmed, DEFAULT_GUEST_PROFILE_ID],
        )
        .map_err(map_db_err)?;

        let active_count: i64 = tx
            .query_row(
                "SELECT COUNT(1) FROM control_profiles WHERE profile_id = ?1 AND is_active = 1",
                [DEFAULT_GUEST_PROFILE_ID],
                |row| row.get(0),
            )
            .map_err(map_db_err)?;
        if active_count == 0 {
            tx.execute(
                "UPDATE control_profiles SET is_active = 1 WHERE id = 'ctrl-default'",
                [],
            )
            .map_err(map_db_err)?;
        }
        tx.commit().map_err(map_db_err)?;
        Ok(())
    }

    /// Synchronizes SQLite `games` and `game_installations` against the real Android guest PackageManager
    /// inside a single transaction. Never creates fake installed entries.
    pub fn sync_guest_installed_packages(
        &self,
        guest_pkgs: &[GuestPackageSyncInput],
        store_hints: &HashMap<String, StoreLibraryHint>,
    ) -> CoreResult<()> {
        let active_set: HashSet<&str> =
            guest_pkgs.iter().map(|p| p.package_name.as_str()).collect();

        let conn = self.lock_conn()?;
        let tx = conn.unchecked_transaction().map_err(map_db_err)?;

        // Mark previously installed rows absent from guest PM as uninstalled.
        let mut stale_ids = Vec::new();
        {
            let mut stmt = tx
                .prepare(
                    "SELECT gi.id, g.package_name
                     FROM game_installations gi
                     JOIN games g ON g.id = gi.game_id
                     WHERE gi.runtime_instance_id = 'default-instance'
                       AND gi.install_state = 'installed'",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(map_db_err)?;
            for row in rows {
                let (inst_id, pkg) = row.map_err(map_db_err)?;
                if !active_set.contains(pkg.as_str()) {
                    stale_ids.push(inst_id);
                }
            }
        }
        for inst_id in stale_ids {
            tx.execute(
                "UPDATE game_installations
                 SET install_state = 'uninstalled', updated_at = datetime('now')
                 WHERE id = ?1",
                [inst_id],
            )
            .map_err(map_db_err)?;
        }

        // Upsert every package confirmed present on Android guest.
        for gp in guest_pkgs {
            let hint = store_hints.get(&gp.package_name);
            let existing_game_id: Option<String> = tx
                .query_row(
                    "SELECT id FROM games WHERE package_name = ?1",
                    [&gp.package_name],
                    |row| row.get(0),
                )
                .ok();

            let game_id = if let Some(id) = existing_game_id {
                if let Some(ref ver) = gp.version_name {
                    tx.execute(
                        "UPDATE games SET version = ?1 WHERE id = ?2",
                        params![ver, &id],
                    )
                    .map_err(map_db_err)?;
                }
                id
            } else {
                let new_id = hint
                    .map(|h| h.game_id.clone())
                    .unwrap_or_else(|| format!("guest-{}", gp.package_name));
                let title = hint
                    .map(|h| h.title.clone())
                    .unwrap_or_else(|| derive_title_from_package(&gp.package_name));
                let publisher = hint
                    .map(|h| h.publisher.clone())
                    .unwrap_or_else(|| "User-Installed Android App".to_string());
                let category = hint
                    .map(|h| h.category.clone())
                    .unwrap_or_else(|| "Installed APK".to_string());
                let version = gp
                    .version_name
                    .clone()
                    .or_else(|| hint.map(|h| h.version.clone()))
                    .unwrap_or_else(|| "Installed".to_string());
                let min_api = hint.map(|h| h.min_android_api as i64).unwrap_or(24);
                let abis_str = gp
                    .primary_cpu_abi
                    .clone()
                    .or_else(|| hint.map(|h| h.supported_abis.join(",")))
                    .unwrap_or_else(|| "universal".to_string());

                tx.execute(
                    "INSERT INTO games (id, package_name, title, publisher, category, source_type, version, min_android_api, supported_abis)
                     VALUES (?1, ?2, ?3, ?4, ?5, 'guest_discovered', ?6, ?7, ?8)",
                    params![
                        new_id,
                        gp.package_name,
                        title,
                        publisher,
                        category,
                        version,
                        min_api,
                        abis_str
                    ],
                )
                .map_err(map_db_err)?;
                new_id
            };

            let inst_id = format!("inst-{game_id}");
            let inst_time = gp.first_install_time.as_deref();
            tx.execute(
                "INSERT INTO game_installations (
                    id, game_id, runtime_instance_id, install_state, installed_at, updated_at
                 ) VALUES (
                    ?1, ?2, 'default-instance', 'installed', COALESCE(?3, datetime('now')), datetime('now')
                 )
                 ON CONFLICT(game_id, runtime_instance_id) DO UPDATE SET
                    install_state = 'installed',
                    installed_at = COALESCE(game_installations.installed_at, ?3, datetime('now')),
                    updated_at = datetime('now')",
                params![inst_id, game_id, inst_time],
            )
            .map_err(map_db_err)?;
        }

        tx.commit().map_err(map_db_err)?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ensure_game_record_for_package(
        &self,
        package_name: &str,
        title: Option<&str>,
        version: Option<&str>,
        abis: &[String],
        apk_path: Option<&str>,
        apk_sha256: Option<&str>,
        install_state: &str,
    ) -> CoreResult<String> {
        let existing: Option<String> = {
            let conn = self.lock_conn()?;
            conn.query_row(
                "SELECT id FROM games WHERE package_name = ?1",
                [package_name],
                |row| row.get(0),
            )
            .ok()
        };

        let game_id = if let Some(id) = existing {
            id
        } else {
            let derived = title
                .filter(|s| !s.trim().is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| derive_title_from_package(package_name));
            let id = format!("local-{package_name}");
            self.upsert_store_game(
                &id,
                package_name,
                &derived,
                "User-Imported APK",
                "Local Import",
                "user_imported",
                version.unwrap_or("1.0"),
                24,
                abis,
            )?;
            id
        };

        self.mark_package_install_state(&game_id, install_state, apk_path, apk_sha256)?;
        Ok(game_id)
    }

    /// Lists real installed and downloaded library items enriched with store hints and live PIDs.
    pub fn list_library_games(
        &self,
        store_hints: &HashMap<String, StoreLibraryHint>,
        running_pids: &HashMap<String, u32>,
    ) -> CoreResult<Vec<LibraryGameRecord>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT g.id, g.package_name, g.title, g.publisher, g.category, g.source_type,
                        g.version, g.supported_abis, gi.install_state, gi.runtime_instance_id,
                        gi.installed_at, gi.apk_path,
                        (SELECT MAX(lh.launched_at) FROM launch_history lh WHERE lh.game_id = g.id) AS last_launched
                 FROM game_installations gi
                 JOIN games g ON g.id = gi.game_id
                 WHERE gi.runtime_instance_id = 'default-instance'
                   AND gi.install_state IN ('installed', 'downloaded', 'installing', 'failed')
                 ORDER BY (CASE WHEN gi.install_state = 'installed' THEN 0 ELSE 1 END),
                          COALESCE(last_launched, gi.installed_at, gi.updated_at) DESC,
                          g.title ASC",
            )
            .map_err(map_db_err)?;

        let rows = stmt
            .query_map([], |row| {
                let abis_raw: String = row.get(7)?;
                let supported_abis: Vec<String> = abis_raw
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .collect();
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    supported_abis,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, Option<String>>(11)?,
                    row.get::<_, Option<String>>(12)?,
                ))
            })
            .map_err(map_db_err)?;

        let mut list = Vec::new();
        for row in rows {
            let (
                game_id,
                package_name,
                title,
                publisher,
                category,
                source_type,
                db_version,
                supported_abis,
                install_state,
                runtime_instance_id,
                installed_at,
                apk_path,
                last_launched_at,
            ) = row.map_err(map_db_err)?;

            let hint = store_hints.get(&package_name);
            let installed_version = if install_state == "installed" {
                Some(db_version.clone())
            } else {
                None
            };
            let store_version = hint
                .map(|h| h.version.clone())
                .unwrap_or_else(|| db_version.clone());
            let has_authorized_download = hint.map(|h| h.has_authorized_download).unwrap_or(false);
            let update_available = is_update_available(
                installed_version.as_deref(),
                &store_version,
                has_authorized_download,
            );
            let running_pid = running_pids.get(&package_name).copied();

            list.push(LibraryGameRecord {
                game_id,
                package_name,
                title: hint.map(|h| h.title.clone()).unwrap_or(title),
                publisher: hint.map(|h| h.publisher.clone()).unwrap_or(publisher),
                category: hint.map(|h| h.category.clone()).unwrap_or(category),
                source_type,
                installed_version,
                store_version,
                update_available,
                install_state,
                runtime_instance_id,
                installed_at,
                last_launched_at,
                apk_path,
                supported_abis,
                is_running: running_pid.is_some(),
                running_pid,
                artwork_url: hint.and_then(|h| h.artwork_url.clone()),
                artwork_accent: hint.and_then(|h| h.artwork_accent.clone()),
                has_authorized_download,
            });
        }

        Ok(list)
    }

    pub fn record_game_launch(
        &self,
        package_name: &str,
        exit_status: &str,
        notes: Option<&str>,
    ) -> CoreResult<()> {
        let conn = self.lock_conn()?;
        let game_id: Option<String> = conn
            .query_row(
                "SELECT id FROM games WHERE package_name = ?1",
                [package_name],
                |row| row.get(0),
            )
            .ok();
        let Some(gid) = game_id else {
            return Ok(());
        };
        let lid = format!(
            "launch-{}-{}",
            package_name,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        );
        conn.execute(
            "INSERT INTO launch_history (id, game_id, runtime_instance_id, exit_status, notes)
             VALUES (?1, ?2, 'default-instance', ?3, ?4)",
            params![lid, gid, exit_status, notes],
        )
        .map_err(map_db_err)?;
        Ok(())
    }

    pub fn list_launch_history(&self, limit: usize) -> CoreResult<Vec<LaunchHistoryRecord>> {
        let clamped = limit.clamp(1, 50) as i64;
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT lh.id, lh.game_id, g.package_name, g.title, lh.runtime_instance_id,
                        lh.launched_at, lh.exit_status, lh.notes
                 FROM launch_history lh
                 JOIN games g ON g.id = lh.game_id
                 ORDER BY lh.launched_at DESC, lh.rowid DESC
                 LIMIT ?1",
            )
            .map_err(map_db_err)?;

        let rows = stmt
            .query_map([clamped], |row| {
                Ok(LaunchHistoryRecord {
                    id: row.get(0)?,
                    game_id: row.get(1)?,
                    package_name: row.get(2)?,
                    title: row.get(3)?,
                    runtime_instance_id: row.get(4)?,
                    launched_at: row.get(5)?,
                    exit_status: row.get(6)?,
                    notes: row.get(7)?,
                })
            })
            .map_err(map_db_err)?;

        let mut list = Vec::new();
        for row in rows {
            list.push(row.map_err(map_db_err)?);
        }
        Ok(list)
    }

    fn lock_conn(&self) -> CoreResult<std::sync::MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|_| AppError::Internal {
            message: "database mutex poisoned".to_string(),
        })
    }
}

fn seed_guest_defaults(conn: &mut Connection) -> CoreResult<()> {
    let tx = conn.transaction().map_err(map_db_err)?;

    tx.execute(
        "INSERT OR IGNORE INTO local_profiles (id, display_name, is_guest)
         VALUES (?1, ?2, 1)",
        params![DEFAULT_GUEST_PROFILE_ID, "Guest Gamer"],
    )
    .map_err(map_db_err)?;

    tx.execute(
        "INSERT OR IGNORE INTO runtimes (id, name, version, android_api_level, abi, backend_kind, installed)
         VALUES ('ff-aosp-x86_64', 'FF Android Runtime', '0.3.0-whpx-gfxstream', 34, 'x86_64', 'qemu-whpx-gfxstream', 1)",
        [],
    )
    .map_err(map_db_err)?;

    tx.execute(
        "INSERT OR IGNORE INTO runtime_instances (
            id, runtime_id, profile_id, name, state, vcpu_count, memory_mb,
            width, height, dpi, fps_cap, storage_quota_mb, graphics_backend
         ) VALUES (
            'default-instance', 'ff-aosp-x86_64', ?1, 'Primary Instance', 'stopped',
            4, 3072, 1280, 720, 240, 60, 16384, 'auto'
         )",
        params![DEFAULT_GUEST_PROFILE_ID],
    )
    .map_err(map_db_err)?;

    tx.execute(
        "INSERT OR IGNORE INTO app_settings (
            id, profile_id, active_performance_profile, preferred_graphics_backend,
            reduce_ui_animations, adaptive_monitoring_enabled
         ) VALUES (?1, ?2, 'balanced', 'auto', 0, 1)",
        params!["settings-guest-default", DEFAULT_GUEST_PROFILE_ID],
    )
    .map_err(map_db_err)?;

    for (mode, label, profile) in [
        ("potato", "Potato Mode", PerformanceProfile::Potato),
        ("balanced", "Balanced Mode", PerformanceProfile::Balanced),
        (
            "performance",
            "Performance Mode",
            PerformanceProfile::Performance,
        ),
        ("custom", "Custom Mode", PerformanceProfile::Custom),
    ] {
        let gp_id = format!("gp-guest-{mode}");
        let is_active = if matches!(profile, PerformanceProfile::Balanced) {
            1
        } else {
            0
        };
        tx.execute(
            "INSERT OR IGNORE INTO gaming_profiles (id, profile_id, name, performance_mode, is_active)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![gp_id, DEFAULT_GUEST_PROFILE_ID, label, mode, is_active],
        )
        .map_err(map_db_err)?;

        let spec = VmResourceSpec::from_profile(profile);
        let ps_id = format!("ps-guest-{mode}");
        let reduce = if matches!(profile, PerformanceProfile::Potato) {
            1
        } else {
            0
        };
        tx.execute(
            "INSERT OR IGNORE INTO profile_settings (
                id, gaming_profile_id, vcpu_count, memory_mb, width, height, dpi, fps_cap,
                graphics_backend, reduce_animations
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                ps_id,
                gp_id,
                spec.vcpu_count,
                spec.memory_mb,
                spec.width,
                spec.height,
                spec.dpi,
                spec.fps_cap,
                graphics_backend_to_str(spec.graphics_backend),
                reduce
            ],
        )
        .map_err(map_db_err)?;
    }

    tx.commit().map_err(map_db_err)?;
    seed_default_control_profiles(conn)?;
    Ok(())
}

fn derive_title_from_package(pkg: &str) -> String {
    let last = pkg.rsplit('.').next().unwrap_or(pkg);
    let mut chars = last.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => pkg.to_string(),
    }
}

fn is_update_available(
    installed_ver: Option<&str>,
    store_ver: &str,
    has_authorized_download: bool,
) -> bool {
    if !has_authorized_download {
        return false;
    }
    let Some(inst) = installed_ver else {
        return false;
    };
    let inst_t = inst.trim();
    let store_t = store_ver.trim();
    if inst_t.is_empty() || store_t.is_empty() || !store_t.starts_with(|c: char| c.is_ascii_digit())
    {
        return false;
    }
    inst_t != store_t
}

fn query_control_bindings(
    conn: &Connection,
    control_profile_id: &str,
) -> CoreResult<Vec<ControlBindingRecord>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, control_profile_id, action_name, input_kind,
                    host_key, android_target, norm_x, norm_y, sensitivity_mult, sort_order
             FROM control_bindings
             WHERE control_profile_id = ?1
             ORDER BY sort_order ASC",
        )
        .map_err(map_db_err)?;

    let bindings = stmt
        .query_map([control_profile_id], |row| {
            Ok(ControlBindingRecord {
                id: row.get(0)?,
                control_profile_id: row.get(1)?,
                action_name: row.get(2)?,
                input_kind: row.get(3)?,
                host_key: row.get(4)?,
                android_target: row.get(5)?,
                norm_x: row.get(6)?,
                norm_y: row.get(7)?,
                sensitivity_mult: row.get(8)?,
                sort_order: row.get(9)?,
            })
        })
        .map_err(map_db_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_db_err)?;
    Ok(bindings)
}

fn validate_control_profile_input(input: &UpsertControlProfileInput) -> CoreResult<()> {
    let id = input.id.trim();
    if id.is_empty()
        || id.len() > 64
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(AppError::validation("invalid control profile identifier"));
    }
    let name = input.name.trim();
    if name.is_empty() || name.len() > 60 {
        return Err(AppError::validation(
            "control profile name must be between 1 and 60 characters",
        ));
    }
    if !(0.1..=5.0).contains(&input.aim_sensitivity) {
        return Err(AppError::validation(
            "aimSensitivity must be between 0.1 and 5.0",
        ));
    }
    if !(0.25..=4.0).contains(&input.mouse_dpi_scale) {
        return Err(AppError::validation(
            "mouseDpiScale must be between 0.25 and 4.0",
        ));
    }
    if !(640..=3840).contains(&input.target_width) || !(480..=2160).contains(&input.target_height) {
        return Err(AppError::validation(
            "display resolution must be within 640x480 to 3840x2160",
        ));
    }
    if !(120..=640).contains(&input.target_dpi) {
        return Err(AppError::validation(
            "targetDpi must be between 120 and 640",
        ));
    }
    if !(15..=144).contains(&input.target_fps) {
        return Err(AppError::validation("targetFps must be between 15 and 144"));
    }
    if input.bindings.len() > 64 {
        return Err(AppError::validation(
            "maximum 64 key/mouse bindings per profile",
        ));
    }
    for b in &input.bindings {
        if !matches!(
            b.input_kind.as_str(),
            "keyboard" | "mouse_button" | "mouse_aim" | "tap_zone"
        ) {
            return Err(AppError::validation(format!(
                "invalid inputKind '{}'",
                b.input_kind
            )));
        }
        if b.action_name.trim().is_empty()
            || b.host_key.trim().is_empty()
            || b.android_target.trim().is_empty()
        {
            return Err(AppError::validation(
                "control binding actionName, hostKey, and androidTarget cannot be empty",
            ));
        }
        if let Some(nx) = b.norm_x {
            if !(0.0..=1.0).contains(&nx) {
                return Err(AppError::validation("normX must be between 0.0 and 1.0"));
            }
        }
        if let Some(ny) = b.norm_y {
            if !(0.0..=1.0).contains(&ny) {
                return Err(AppError::validation("normY must be between 0.0 and 1.0"));
            }
        }
        if !(0.1..=5.0).contains(&b.sensitivity_mult) {
            return Err(AppError::validation(
                "binding sensitivityMult must be between 0.1 and 5.0",
            ));
        }
    }
    Ok(())
}

fn seed_default_control_profiles(conn: &mut Connection) -> CoreResult<()> {
    let existing: i64 = conn
        .query_row(
            "SELECT COUNT(1) FROM control_profiles WHERE profile_id = ?1",
            [DEFAULT_GUEST_PROFILE_ID],
            |row| row.get(0),
        )
        .map_err(map_db_err)?;
    if existing > 0 {
        return Ok(());
    }

    let tx = conn.transaction().map_err(map_db_err)?;

    tx.execute(
        "INSERT INTO control_profiles (
            id, profile_id, name, package_name, is_active,
            aim_sensitivity, mouse_dpi_scale, invert_y, fullscreen_preferred,
            target_width, target_height, target_dpi, target_fps
         ) VALUES ('ctrl-default', ?1, 'Default Keyboard & Mouse', NULL, 1, 1.0, 1.0, 0, 0, 1280, 720, 240, 60)",
        [DEFAULT_GUEST_PROFILE_ID],
    )
    .map_err(map_db_err)?;

    let default_bindings = [
        (
            "b-def-w",
            "Move Forward / Up",
            "keyboard",
            "KeyW",
            "qcode:w",
            None,
            None,
        ),
        (
            "b-def-a",
            "Move Left",
            "keyboard",
            "KeyA",
            "qcode:a",
            None,
            None,
        ),
        (
            "b-def-s",
            "Move Back / Down",
            "keyboard",
            "KeyS",
            "qcode:s",
            None,
            None,
        ),
        (
            "b-def-d",
            "Move Right",
            "keyboard",
            "KeyD",
            "qcode:d",
            None,
            None,
        ),
        (
            "b-def-spc",
            "Jump / Confirm",
            "keyboard",
            "Space",
            "qcode:spc",
            None,
            None,
        ),
        (
            "b-def-esc",
            "Back / Pause",
            "keyboard",
            "Escape",
            "qcode:esc",
            None,
            None,
        ),
        (
            "b-def-lmb",
            "Primary Click / Tap",
            "mouse_button",
            "MouseLeft",
            "btn:left",
            Some(0.50),
            Some(0.50),
        ),
        (
            "b-def-rmb",
            "Secondary Click",
            "mouse_button",
            "MouseRight",
            "btn:right",
            Some(0.85),
            Some(0.50),
        ),
    ];
    for (idx, (bid, action, kind, key, target, nx, ny)) in default_bindings.iter().enumerate() {
        tx.execute(
            "INSERT INTO control_bindings (
                id, control_profile_id, action_name, input_kind,
                host_key, android_target, norm_x, norm_y, sensitivity_mult, sort_order
             ) VALUES (?1, 'ctrl-default', ?2, ?3, ?4, ?5, ?6, ?7, 1.0, ?8)",
            params![bid, action, kind, key, target, *nx, *ny, idx as i32],
        )
        .map_err(map_db_err)?;
    }

    tx.execute(
        "INSERT INTO control_profiles (
            id, profile_id, name, package_name, is_active,
            aim_sensitivity, mouse_dpi_scale, invert_y, fullscreen_preferred,
            target_width, target_height, target_dpi, target_fps
         ) VALUES ('ctrl-shooter', ?1, 'Arena Shooter Layout', NULL, 0, 1.35, 1.15, 0, 1, 1600, 900, 280, 60)",
        [DEFAULT_GUEST_PROFILE_ID],
    )
    .map_err(map_db_err)?;

    let shooter_bindings = [
        (
            "b-sht-w",
            "D-Pad Forward",
            "tap_zone",
            "KeyW",
            "tap:0.18,0.62",
            Some(0.18),
            Some(0.62),
        ),
        (
            "b-sht-a",
            "D-Pad Left",
            "tap_zone",
            "KeyA",
            "tap:0.12,0.72",
            Some(0.12),
            Some(0.72),
        ),
        (
            "b-sht-s",
            "D-Pad Back",
            "tap_zone",
            "KeyS",
            "tap:0.18,0.82",
            Some(0.18),
            Some(0.82),
        ),
        (
            "b-sht-d",
            "D-Pad Right",
            "tap_zone",
            "KeyD",
            "tap:0.24,0.72",
            Some(0.24),
            Some(0.72),
        ),
        (
            "b-sht-fire",
            "Fire Weapon",
            "tap_zone",
            "MouseLeft",
            "tap:0.86,0.74",
            Some(0.86),
            Some(0.74),
        ),
        (
            "b-sht-aim",
            "ADS / Scope",
            "tap_zone",
            "MouseRight",
            "tap:0.90,0.46",
            Some(0.90),
            Some(0.46),
        ),
        (
            "b-sht-jump",
            "Jump / Vault",
            "tap_zone",
            "Space",
            "tap:0.92,0.60",
            Some(0.92),
            Some(0.60),
        ),
        (
            "b-sht-reload",
            "Reload",
            "tap_zone",
            "KeyR",
            "tap:0.75,0.86",
            Some(0.75),
            Some(0.86),
        ),
    ];
    for (idx, (bid, action, kind, key, target, nx, ny)) in shooter_bindings.iter().enumerate() {
        tx.execute(
            "INSERT INTO control_bindings (
                id, control_profile_id, action_name, input_kind,
                host_key, android_target, norm_x, norm_y, sensitivity_mult, sort_order
             ) VALUES (?1, 'ctrl-shooter', ?2, ?3, ?4, ?5, ?6, ?7, 1.0, ?8)",
            params![bid, action, kind, key, target, *nx, *ny, idx as i32],
        )
        .map_err(map_db_err)?;
    }

    tx.commit().map_err(map_db_err)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_runtime_api::GraphicsBackend;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn guest_defaults_and_migrations_work_offline() {
        let db = Database::open_in_memory().expect("in-memory DB should open");
        let profile = db.get_guest_profile().expect("guest profile should exist");
        assert!(profile.is_guest);
        assert_eq!(profile.display_name, "Guest Gamer");

        let settings = db
            .get_app_settings()
            .expect("default settings should exist");
        assert_eq!(
            settings.active_performance_profile,
            PerformanceProfile::Balanced
        );
        assert_eq!(settings.preferred_graphics_backend, GraphicsBackend::Auto);
        assert!(!settings.reduce_ui_animations);
        assert!(settings.adaptive_monitoring_enabled);
    }

    #[test]
    fn settings_persist_across_reopen_and_migrations_are_idempotent() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("ff_launcher_db_test_{nonce}"));
        fs::create_dir_all(&temp_dir).unwrap();
        let db_path = temp_dir.join("ff_launcher.sqlite");

        {
            let db = Database::open(&db_path).expect("open 1");
            let updated = db
                .update_app_settings(&UpdateAppSettingsInput {
                    active_performance_profile: PerformanceProfile::Custom,
                    preferred_graphics_backend: GraphicsBackend::Direct3D11Angle,
                    reduce_ui_animations: true,
                    adaptive_monitoring_enabled: false,
                    custom_vcpu_count: Some(3),
                    custom_memory_mb: Some(2560),
                    custom_fps_cap: Some(75),
                })
                .expect("update should persist");
            assert_eq!(
                updated.active_performance_profile,
                PerformanceProfile::Custom
            );
            assert_eq!(updated.custom_vcpu_count, 3);
            assert_eq!(updated.custom_memory_mb, 2560);
            assert_eq!(updated.custom_fps_cap, 75);
            assert!(updated.reduce_ui_animations);

            db.record_diagnostic_event("database", "info", "settings updated", None)
                .expect("event should record");
        }

        {
            let db = Database::open(&db_path).expect("reopen should succeed");
            let settings = db.get_app_settings().expect("settings should reload");
            assert_eq!(
                settings.active_performance_profile,
                PerformanceProfile::Custom
            );
            assert_eq!(settings.custom_vcpu_count, 3);
            assert_eq!(settings.custom_memory_mb, 2560);
            assert_eq!(settings.custom_fps_cap, 75);
            assert_eq!(
                settings.preferred_graphics_backend,
                GraphicsBackend::Direct3D11Angle
            );
            assert!(settings.reduce_ui_animations);
            assert!(!settings.adaptive_monitoring_enabled);

            let events = db.list_recent_diagnostic_events(10).expect("events query");
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].category, "database");
        }

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn rejects_invalid_profile_display_name_and_severity() {
        let db = Database::open_in_memory().unwrap();
        assert!(db.update_guest_display_name("   ").is_err());
        assert!(db
            .record_diagnostic_event("core", "critical", "invalid severity", None)
            .is_err());
    }

    #[test]
    fn persists_store_downloads_and_install_states_cleanly() {
        let db = Database::open_in_memory().unwrap();
        db.upsert_store_game(
            "org.fdroid.fdroid",
            "org.fdroid.fdroid",
            "F-Droid Open Source Client",
            "F-Droid Contributors",
            "Open Source",
            "open_source_gpl",
            "1.20.0",
            24,
            &["x86_64".to_string()],
        )
        .expect("game upsert");

        db.upsert_download(&UpsertDownloadInput {
            id: "dl-org-fdroid".to_string(),
            game_id: Some("org.fdroid.fdroid".to_string()),
            source_url: "https://f-droid.org/F-Droid.apk".to_string(),
            destination_path: "downloads/org.fdroid.fdroid.apk".to_string(),
            total_bytes: Some(12774751),
            downloaded_bytes: 12774751,
            sha256: Some("a".repeat(64)),
            status: "completed".to_string(),
            error_message: None,
        })
        .expect("download upsert");

        db.mark_package_install_state(
            "org.fdroid.fdroid",
            "downloaded",
            Some("downloads/org.fdroid.fdroid.apk"),
            Some(&"a".repeat(64)),
        )
        .expect("mark downloaded");

        let rows = db.list_downloads().expect("list downloads");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title.as_deref(), Some("F-Droid Open Source Client"));
        let states = db.list_game_install_states().expect("list install states");
        assert_eq!(
            states,
            vec![("org.fdroid.fdroid".to_string(), "downloaded".to_string())]
        );
    }

    #[test]
    fn control_profiles_seed_persist_and_switch_cleanly() {
        let db = Database::open_in_memory().expect("open memory DB");
        let list = db.list_control_profiles().expect("seed profiles exist");
        assert!(list.len() >= 2);
        let active = db.get_active_control_profile().expect("active profile");
        assert_eq!(active.id, "ctrl-default");
        assert!(!active.bindings.is_empty());

        let custom = db
            .upsert_control_profile(&UpsertControlProfileInput {
                id: "ctrl-poc-custom".to_string(),
                name: "PoC Game Profile".to_string(),
                package_name: Some("com.fflauncher.poctest".to_string()),
                aim_sensitivity: 1.8,
                mouse_dpi_scale: 1.25,
                invert_y: true,
                fullscreen_preferred: true,
                target_width: 1920,
                target_height: 1080,
                target_dpi: 320,
                target_fps: 90,
                bindings: vec![UpsertControlBindingInput {
                    id: "b-custom-1".to_string(),
                    action_name: "Center Tap".to_string(),
                    input_kind: "tap_zone".to_string(),
                    host_key: "KeyF".to_string(),
                    android_target: "tap:0.50,0.50".to_string(),
                    norm_x: Some(0.5),
                    norm_y: Some(0.5),
                    sensitivity_mult: 1.0,
                }],
            })
            .expect("upsert custom profile");
        assert_eq!(custom.target_width, 1920);
        assert_eq!(custom.bindings.len(), 1);

        let pkg_lookup = db
            .get_control_profile_for_package("com.fflauncher.poctest")
            .expect("package profile lookup");
        assert_eq!(pkg_lookup.id, "ctrl-poc-custom");

        let switched = db
            .set_active_control_profile("ctrl-poc-custom")
            .expect("activate custom profile");
        assert!(switched.is_active);

        db.delete_control_profile("ctrl-poc-custom")
            .expect("delete custom falls back to ctrl-default");
        assert_eq!(
            db.get_active_control_profile().expect("fallback active").id,
            "ctrl-default"
        );
        assert!(db.delete_control_profile("ctrl-default").is_err());
    }

    #[test]
    fn rejects_invalid_control_profile_inputs() {
        let db = Database::open_in_memory().unwrap();
        let bad_sens = UpsertControlProfileInput {
            id: "ctrl-bad".to_string(),
            name: "Bad".to_string(),
            package_name: None,
            aim_sensitivity: 10.0,
            mouse_dpi_scale: 1.0,
            invert_y: false,
            fullscreen_preferred: false,
            target_width: 1280,
            target_height: 720,
            target_dpi: 240,
            target_fps: 60,
            bindings: vec![],
        };
        assert!(db.upsert_control_profile(&bad_sens).is_err());

        let bad_coords = UpsertControlProfileInput {
            id: "ctrl-bad-2".to_string(),
            name: "Bad2".to_string(),
            package_name: None,
            aim_sensitivity: 1.0,
            mouse_dpi_scale: 1.0,
            invert_y: false,
            fullscreen_preferred: false,
            target_width: 1280,
            target_height: 720,
            target_dpi: 240,
            target_fps: 60,
            bindings: vec![UpsertControlBindingInput {
                id: "b1".to_string(),
                action_name: "Tap".to_string(),
                input_kind: "tap_zone".to_string(),
                host_key: "KeyK".to_string(),
                android_target: "tap:1.5,0.5".to_string(),
                norm_x: Some(1.5),
                norm_y: Some(0.5),
                sensitivity_mult: 1.0,
            }],
        };
        assert!(db.upsert_control_profile(&bad_coords).is_err());
    }

    #[test]
    fn syncs_guest_installed_packages_and_tracks_launch_history() {
        let db = Database::open_in_memory().expect("open memory DB");
        let mut hints = HashMap::new();
        hints.insert(
            "org.fdroid.fdroid".to_string(),
            StoreLibraryHint {
                game_id: "org.fdroid.fdroid".to_string(),
                package_name: "org.fdroid.fdroid".to_string(),
                title: "F-Droid Open Source Client".to_string(),
                publisher: "F-Droid".to_string(),
                category: "Open Source".to_string(),
                version: "1.21.0".to_string(),
                min_android_api: 24,
                supported_abis: vec!["x86_64".to_string()],
                has_authorized_download: true,
                artwork_url: None,
                artwork_accent: Some("from-cyan-500/30".to_string()),
            },
        );

        db.sync_guest_installed_packages(
            &[
                GuestPackageSyncInput {
                    package_name: "org.fdroid.fdroid".to_string(),
                    version_name: Some("1.20.0".to_string()),
                    primary_cpu_abi: Some("x86_64".to_string()),
                    first_install_time: Some("2026-12-11 21:00:00".to_string()),
                },
                GuestPackageSyncInput {
                    package_name: "com.fflauncher.poctest".to_string(),
                    version_name: Some("1.0.0".to_string()),
                    primary_cpu_abi: None,
                    first_install_time: None,
                },
            ],
            &hints,
        )
        .expect("initial guest sync");

        let mut pids = HashMap::new();
        pids.insert("com.fflauncher.poctest".to_string(), 2057);

        let games = db
            .list_library_games(&hints, &pids)
            .expect("list library games");
        assert_eq!(games.len(), 2);
        let fdroid = games
            .iter()
            .find(|g| g.package_name == "org.fdroid.fdroid")
            .unwrap();
        assert_eq!(fdroid.installed_version.as_deref(), Some("1.20.0"));
        assert!(fdroid.update_available);

        let poc = games
            .iter()
            .find(|g| g.package_name == "com.fflauncher.poctest")
            .unwrap();
        assert!(poc.is_running);
        assert_eq!(poc.running_pid, Some(2057));

        db.record_game_launch("com.fflauncher.poctest", "launched", Some("pid=2057"))
            .expect("record launch");
        let history = db.list_launch_history(10).expect("launch history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].package_name, "com.fflauncher.poctest");

        // Uninstall removes stale installed state cleanly on next sync
        db.sync_guest_installed_packages(
            &[GuestPackageSyncInput {
                package_name: "org.fdroid.fdroid".to_string(),
                version_name: Some("1.21.0".to_string()),
                primary_cpu_abi: Some("x86_64".to_string()),
                first_install_time: None,
            }],
            &hints,
        )
        .expect("post-uninstall sync");

        let after = db.list_library_games(&hints, &HashMap::new()).unwrap();
        assert_eq!(after.len(), 1);
        assert!(!after[0].update_available);
    }

    #[test]
    fn active_runtime_profile_persists_and_validates() {
        let db = Database::open_in_memory().expect("in-memory db");
        assert_eq!(db.get_active_runtime_id().unwrap(), "ff-aosp-x86_64");
        assert_eq!(
            db.set_active_runtime_id("ff-aosp-arm64-tcg").unwrap(),
            "ff-aosp-arm64-tcg"
        );
        assert_eq!(db.get_active_runtime_id().unwrap(), "ff-aosp-arm64-tcg");
        assert!(db.set_active_runtime_id("invalid-runtime").is_err());
    }
}

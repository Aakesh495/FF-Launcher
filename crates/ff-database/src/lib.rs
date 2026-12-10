pub mod migrations;
pub mod models;

use std::path::Path;
use std::sync::Mutex;

use ff_core::{AppError, CoreResult, PerformanceProfile};
use ff_runtime_api::VmResourceSpec;
use rusqlite::{params, Connection};
use tracing::info;

use crate::migrations::{map_db_err, run_migrations};
pub use crate::models::{
    AppSettingsRecord, DiagnosticEventRecord, LocalProfileRecord, UpdateAppSettingsInput,
};
use crate::models::{
    graphics_backend_to_str, parse_graphics_backend, parse_performance_profile,
    performance_profile_to_str,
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
                    reduce_ui_animations, adaptive_monitoring_enabled, updated_at
             FROM app_settings WHERE profile_id = ?1",
            [DEFAULT_GUEST_PROFILE_ID],
            |row| {
                let profile_str: String = row.get(1)?;
                let graphics_str: String = row.get(2)?;
                let reduce_anim: i64 = row.get(3)?;
                let adaptive_mon: i64 = row.get(4)?;
                Ok((
                    row.get::<_, String>(0)?,
                    profile_str,
                    graphics_str,
                    reduce_anim == 1,
                    adaptive_mon == 1,
                    row.get::<_, String>(5)?,
                ))
            },
        )
        .map_err(map_db_err)
        .and_then(
            |(profile_id, profile_str, graphics_str, reduce_ui_animations, adaptive_monitoring_enabled, updated_at)| {
                let active_performance_profile = parse_performance_profile(&profile_str)
                    .ok_or_else(|| AppError::Internal {
                        message: format!("invalid stored performance profile: {profile_str}"),
                    })?;
                let preferred_graphics_backend = parse_graphics_backend(&graphics_str)
                    .ok_or_else(|| AppError::Internal {
                        message: format!("invalid stored graphics backend: {graphics_str}"),
                    })?;
                Ok(AppSettingsRecord {
                    profile_id,
                    active_performance_profile,
                    preferred_graphics_backend,
                    reduce_ui_animations,
                    adaptive_monitoring_enabled,
                    updated_at,
                })
            },
        )
    }

    pub fn update_app_settings(&self, input: &UpdateAppSettingsInput) -> CoreResult<AppSettingsRecord> {
        let profile_str = performance_profile_to_str(input.active_performance_profile);
        let graphics_str = graphics_backend_to_str(input.preferred_graphics_backend);
        let reduce_int = if input.reduce_ui_animations { 1 } else { 0 };
        let adaptive_int = if input.adaptive_monitoring_enabled { 1 } else { 0 };

        let conn = self.lock_conn()?;
        let tx = conn.unchecked_transaction().map_err(map_db_err)?;

        tx.execute(
            "UPDATE app_settings
             SET active_performance_profile = ?1,
                 preferred_graphics_backend = ?2,
                 reduce_ui_animations = ?3,
                 adaptive_monitoring_enabled = ?4,
                 updated_at = datetime('now')
             WHERE profile_id = ?5",
            params![
                profile_str,
                graphics_str,
                reduce_int,
                adaptive_int,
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

    pub fn record_diagnostic_event(
        &self,
        category: &str,
        severity: &str,
        message: &str,
        details_json: Option<&str>,
    ) -> CoreResult<()> {
        if !matches!(severity, "info" | "warning" | "error") {
            return Err(AppError::validation("severity must be info, warning, or error"));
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

    pub fn list_recent_diagnostic_events(&self, limit: usize) -> CoreResult<Vec<DiagnosticEventRecord>> {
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
        ("performance", "Performance Mode", PerformanceProfile::Performance),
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

        let settings = db.get_app_settings().expect("default settings should exist");
        assert_eq!(settings.active_performance_profile, PerformanceProfile::Balanced);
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
                    active_performance_profile: PerformanceProfile::Potato,
                    preferred_graphics_backend: GraphicsBackend::Direct3D11Angle,
                    reduce_ui_animations: true,
                    adaptive_monitoring_enabled: false,
                })
                .expect("update should persist");
            assert_eq!(updated.active_performance_profile, PerformanceProfile::Potato);
            assert!(updated.reduce_ui_animations);

            db.record_diagnostic_event("database", "info", "settings updated", None)
                .expect("event should record");
        }

        {
            let db = Database::open(&db_path).expect("reopen should succeed");
            let settings = db.get_app_settings().expect("settings should reload");
            assert_eq!(settings.active_performance_profile, PerformanceProfile::Potato);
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
}

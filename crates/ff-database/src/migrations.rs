use ff_core::{AppError, CoreResult};
use rusqlite::Connection;
use tracing::info;

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "001_initial_schema",
        sql: include_str!("../migrations/001_initial_schema.sql"),
    },
    Migration {
        version: 2,
        name: "002_gaming_controls",
        sql: include_str!("../migrations/002_gaming_controls.sql"),
    },
    Migration {
        version: 3,
        name: "003_performance_custom",
        sql: include_str!("../migrations/003_performance_custom.sql"),
    },
    Migration {
        version: 4,
        name: "004_runtime_profiles",
        sql: include_str!("../migrations/004_runtime_profiles.sql"),
    },
];

pub fn run_migrations(conn: &mut Connection) -> CoreResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );",
    )
    .map_err(map_db_err)?;

    for migration in MIGRATIONS {
        let already_applied: i64 = conn
            .query_row(
                "SELECT COUNT(1) FROM schema_migrations WHERE version = ?1",
                [migration.version],
                |row| row.get(0),
            )
            .map_err(map_db_err)?;

        if already_applied == 0 {
            info!(
                version = migration.version,
                name = migration.name,
                "applying SQLite migration"
            );
            let tx = conn.transaction().map_err(map_db_err)?;
            tx.execute_batch(migration.sql).map_err(map_db_err)?;
            tx.execute(
                "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
                rusqlite::params![migration.version, migration.name],
            )
            .map_err(map_db_err)?;
            tx.commit().map_err(map_db_err)?;
        }
    }

    Ok(())
}

pub(crate) fn map_db_err(err: rusqlite::Error) -> AppError {
    AppError::Internal {
        message: format!("database error: {err}"),
    }
}

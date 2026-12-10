# FF Launcher — Local Database Architecture (SQLite)

- **Crate:** `crates/ff-database`
- **Engine:** Embedded SQLite (`rusqlite` `bundled`, `WAL` journal mode, `foreign_keys = ON`, `PRAGMA quick_check` on startup)
- **Location at Runtime:** `%LOCALAPPDATA%\FFLauncher\data\ff_launcher.sqlite`

## Migrations
Tracked via `schema_migrations`:
- `001_initial_schema.sql`: Creates `users`, `local_profiles`, `runtimes`, `runtime_instances`, `games`, `game_installations`, `downloads`, `gaming_profiles`, `profile_settings`, `app_settings`, `launch_history`, and `diagnostic_events`.

## Guest-First Guarantees
- On first startup, `seed_guest_defaults` idempotently creates `guest-default` (`Guest Gamer`), default `app_settings`, and the three built-in `gaming_profiles` (`potato`, `balanced`, `performance`).
- Zero remote connectivity or user registration is required.
- All SQL queries use parameterized bindings (`?1`, `?2`).

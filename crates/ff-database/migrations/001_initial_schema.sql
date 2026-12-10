-- FF Launcher Initial Local SQLite Schema (Phase 3)
-- Guest-first architecture: all local tables operate cleanly without remote accounts.

CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY NOT NULL,
    email TEXT UNIQUE,
    display_name TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS local_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    is_guest INTEGER NOT NULL DEFAULT 1 CHECK (is_guest IN (0, 1)),
    linked_user_id TEXT NULL REFERENCES users(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS runtimes (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    android_api_level INTEGER NOT NULL,
    abi TEXT NOT NULL,
    backend_kind TEXT NOT NULL,
    image_path TEXT NULL,
    image_sha256 TEXT NULL,
    installed INTEGER NOT NULL DEFAULT 0 CHECK (installed IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS runtime_instances (
    id TEXT PRIMARY KEY NOT NULL,
    runtime_id TEXT NOT NULL REFERENCES runtimes(id) ON DELETE CASCADE,
    profile_id TEXT NOT NULL REFERENCES local_profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    state TEXT NOT NULL,
    vcpu_count INTEGER NOT NULL CHECK (vcpu_count >= 1 AND vcpu_count <= 32),
    memory_mb INTEGER NOT NULL CHECK (memory_mb >= 512),
    width INTEGER NOT NULL CHECK (width >= 640),
    height INTEGER NOT NULL CHECK (height >= 480),
    dpi INTEGER NOT NULL CHECK (dpi >= 120),
    fps_cap INTEGER NOT NULL CHECK (fps_cap >= 15 AND fps_cap <= 240),
    storage_quota_mb INTEGER NOT NULL CHECK (storage_quota_mb >= 2048),
    graphics_backend TEXT NOT NULL,
    disk_path TEXT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS games (
    id TEXT PRIMARY KEY NOT NULL,
    package_name TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    publisher TEXT NOT NULL,
    category TEXT NOT NULL,
    source_type TEXT NOT NULL,
    version TEXT NOT NULL,
    min_android_api INTEGER NOT NULL,
    supported_abis TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS game_installations (
    id TEXT PRIMARY KEY NOT NULL,
    game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    runtime_instance_id TEXT NOT NULL REFERENCES runtime_instances(id) ON DELETE CASCADE,
    install_state TEXT NOT NULL CHECK (install_state IN ('downloaded', 'installing', 'installed', 'failed', 'uninstalled')),
    apk_path TEXT NULL,
    apk_sha256 TEXT NULL,
    installed_at TEXT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(game_id, runtime_instance_id)
);

CREATE TABLE IF NOT EXISTS downloads (
    id TEXT PRIMARY KEY NOT NULL,
    game_id TEXT NULL REFERENCES games(id) ON DELETE SET NULL,
    source_url TEXT NOT NULL,
    destination_path TEXT NOT NULL,
    total_bytes INTEGER NULL,
    downloaded_bytes INTEGER NOT NULL DEFAULT 0,
    sha256 TEXT NULL,
    status TEXT NOT NULL CHECK (status IN ('queued', 'downloading', 'paused', 'completed', 'failed', 'cancelled')),
    error_message TEXT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS gaming_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL REFERENCES local_profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    performance_mode TEXT NOT NULL CHECK (performance_mode IN ('potato', 'balanced', 'performance')),
    is_active INTEGER NOT NULL DEFAULT 0 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS profile_settings (
    id TEXT PRIMARY KEY NOT NULL,
    gaming_profile_id TEXT NOT NULL UNIQUE REFERENCES gaming_profiles(id) ON DELETE CASCADE,
    vcpu_count INTEGER NOT NULL CHECK (vcpu_count >= 1 AND vcpu_count <= 32),
    memory_mb INTEGER NOT NULL CHECK (memory_mb >= 512),
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    dpi INTEGER NOT NULL,
    fps_cap INTEGER NOT NULL,
    graphics_backend TEXT NOT NULL,
    reduce_animations INTEGER NOT NULL DEFAULT 0 CHECK (reduce_animations IN (0, 1))
);

CREATE TABLE IF NOT EXISTS app_settings (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL UNIQUE REFERENCES local_profiles(id) ON DELETE CASCADE,
    active_performance_profile TEXT NOT NULL CHECK (active_performance_profile IN ('potato', 'balanced', 'performance')),
    preferred_graphics_backend TEXT NOT NULL CHECK (preferred_graphics_backend IN ('auto', 'vulkan', 'direct3d11_angle', 'swiftshader_fallback')),
    reduce_ui_animations INTEGER NOT NULL DEFAULT 0 CHECK (reduce_ui_animations IN (0, 1)),
    adaptive_monitoring_enabled INTEGER NOT NULL DEFAULT 1 CHECK (adaptive_monitoring_enabled IN (0, 1)),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS launch_history (
    id TEXT PRIMARY KEY NOT NULL,
    game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    runtime_instance_id TEXT NOT NULL REFERENCES runtime_instances(id) ON DELETE CASCADE,
    launched_at TEXT NOT NULL DEFAULT (datetime('now')),
    ended_at TEXT NULL,
    exit_status TEXT NULL,
    notes TEXT NULL
);

CREATE TABLE IF NOT EXISTS diagnostic_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    category TEXT NOT NULL,
    severity TEXT NOT NULL CHECK (severity IN ('info', 'warning', 'error')),
    message TEXT NOT NULL,
    details_json TEXT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

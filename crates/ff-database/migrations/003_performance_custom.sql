-- FF Launcher Phase 07 Custom Performance Mode & Tuning Columns

CREATE TABLE app_settings_v2 (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL UNIQUE REFERENCES local_profiles(id) ON DELETE CASCADE,
    active_performance_profile TEXT NOT NULL CHECK (active_performance_profile IN ('potato', 'balanced', 'performance', 'custom')),
    preferred_graphics_backend TEXT NOT NULL CHECK (preferred_graphics_backend IN ('auto', 'vulkan', 'direct3d11_angle', 'swiftshader_fallback')),
    reduce_ui_animations INTEGER NOT NULL DEFAULT 0 CHECK (reduce_ui_animations IN (0, 1)),
    adaptive_monitoring_enabled INTEGER NOT NULL DEFAULT 1 CHECK (adaptive_monitoring_enabled IN (0, 1)),
    custom_vcpu_count INTEGER NOT NULL DEFAULT 4 CHECK (custom_vcpu_count >= 1 AND custom_vcpu_count <= 32),
    custom_memory_mb INTEGER NOT NULL DEFAULT 3072 CHECK (custom_memory_mb >= 512 AND custom_memory_mb <= 32768),
    custom_fps_cap INTEGER NOT NULL DEFAULT 60 CHECK (custom_fps_cap >= 15 AND custom_fps_cap <= 144),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT INTO app_settings_v2 (
    id, profile_id, active_performance_profile, preferred_graphics_backend,
    reduce_ui_animations, adaptive_monitoring_enabled, updated_at
)
SELECT
    id, profile_id, active_performance_profile, preferred_graphics_backend,
    reduce_ui_animations, adaptive_monitoring_enabled, updated_at
FROM app_settings;

DROP TABLE app_settings;
ALTER TABLE app_settings_v2 RENAME TO app_settings;

CREATE TABLE gaming_profiles_v2 (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL REFERENCES local_profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    performance_mode TEXT NOT NULL CHECK (performance_mode IN ('potato', 'balanced', 'performance', 'custom')),
    is_active INTEGER NOT NULL DEFAULT 0 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT INTO gaming_profiles_v2 (id, profile_id, name, performance_mode, is_active, created_at)
SELECT id, profile_id, name, performance_mode, is_active, created_at FROM gaming_profiles;

-- Re-point profile_settings FK before dropping gaming_profiles
CREATE TABLE profile_settings_v2 (
    id TEXT PRIMARY KEY NOT NULL,
    gaming_profile_id TEXT NOT NULL UNIQUE REFERENCES gaming_profiles_v2(id) ON DELETE CASCADE,
    vcpu_count INTEGER NOT NULL CHECK (vcpu_count >= 1 AND vcpu_count <= 32),
    memory_mb INTEGER NOT NULL CHECK (memory_mb >= 512),
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    dpi INTEGER NOT NULL,
    fps_cap INTEGER NOT NULL,
    graphics_backend TEXT NOT NULL,
    reduce_animations INTEGER NOT NULL DEFAULT 0 CHECK (reduce_animations IN (0, 1))
);

INSERT INTO profile_settings_v2 SELECT * FROM profile_settings;
DROP TABLE profile_settings;
DROP TABLE gaming_profiles;

ALTER TABLE gaming_profiles_v2 RENAME TO gaming_profiles;
ALTER TABLE profile_settings_v2 RENAME TO profile_settings;

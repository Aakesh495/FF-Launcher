-- FF Launcher Phase 05 Gaming Controls Schema
-- Persists custom and game-specific keyboard/mouse profiles, sensitivities,
-- display resolution/DPI presets, FPS targets, and normalized touch/tap zones.

CREATE TABLE IF NOT EXISTS control_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL REFERENCES local_profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    package_name TEXT NULL,
    is_active INTEGER NOT NULL DEFAULT 0 CHECK (is_active IN (0, 1)),
    aim_sensitivity REAL NOT NULL DEFAULT 1.0 CHECK (aim_sensitivity >= 0.1 AND aim_sensitivity <= 5.0),
    mouse_dpi_scale REAL NOT NULL DEFAULT 1.0 CHECK (mouse_dpi_scale >= 0.25 AND mouse_dpi_scale <= 4.0),
    invert_y INTEGER NOT NULL DEFAULT 0 CHECK (invert_y IN (0, 1)),
    fullscreen_preferred INTEGER NOT NULL DEFAULT 0 CHECK (fullscreen_preferred IN (0, 1)),
    target_width INTEGER NOT NULL DEFAULT 1280 CHECK (target_width >= 640 AND target_width <= 3840),
    target_height INTEGER NOT NULL DEFAULT 720 CHECK (target_height >= 480 AND target_height <= 2160),
    target_dpi INTEGER NOT NULL DEFAULT 240 CHECK (target_dpi >= 120 AND target_dpi <= 640),
    target_fps INTEGER NOT NULL DEFAULT 60 CHECK (target_fps >= 15 AND target_fps <= 144),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_control_profiles_pkg
    ON control_profiles(profile_id, package_name);

CREATE TABLE IF NOT EXISTS control_bindings (
    id TEXT PRIMARY KEY NOT NULL,
    control_profile_id TEXT NOT NULL REFERENCES control_profiles(id) ON DELETE CASCADE,
    action_name TEXT NOT NULL,
    input_kind TEXT NOT NULL CHECK (input_kind IN ('keyboard', 'mouse_button', 'mouse_aim', 'tap_zone')),
    host_key TEXT NOT NULL,
    android_target TEXT NOT NULL,
    norm_x REAL NULL CHECK (norm_x IS NULL OR (norm_x >= 0.0 AND norm_x <= 1.0)),
    norm_y REAL NULL CHECK (norm_y IS NULL OR (norm_y >= 0.0 AND norm_y <= 1.0)),
    sensitivity_mult REAL NOT NULL DEFAULT 1.0 CHECK (sensitivity_mult >= 0.1 AND sensitivity_mult <= 5.0),
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_control_bindings_profile
    ON control_bindings(control_profile_id, sort_order);

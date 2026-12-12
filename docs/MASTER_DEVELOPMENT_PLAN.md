# FF Launcher — Master Development Plan (Phase 00 Audit & Roadmap)

**Project Directory:** `D:\Aakesh\H-Launcher`  
**Audit Date:** 2026-12-11  
**Baseline Release Build Tested:** `0.1.0` (`target/release/ff-launcher-desktop.exe`)

---

## 1. Complete Codebase Audit Summary

### 1.1 Workspace & Technology Stack
- **Desktop Shell:** Tauri `2.2` (`apps/desktop/src-tauri/`), React `19` (`apps/desktop/src/`), TypeScript, Tailwind CSS `4`, Vite `6.4.6`, Bun `1.4.2`.
- **Rust Workspace Crates (11 library crates + desktop binary crate):**
  1. `crates/ff-core` — Error types (`AppError`), `AppPaths`, tracing initialization, path-traversal guards (`safe_join`, `validate_safe_segment`), `PerformanceProfile`, `AppBootstrap`.
  2. `crates/ff-runtime-api` — `RuntimeBackend` trait, `RuntimeLifecycleState`, `GraphicsBackend`, `VmResourceSpec`, `RuntimeOverview`, `FoundationRuntimeStub`.
  3. `crates/ff-diagnostics` — Live Win32 CPU logical core count, `GlobalMemoryStatusEx` memory query, `GetDiskFreeSpaceExW` free storage query, `WHvGetCapability` WHPX probe, external tool discovery (`qemu-system-x86_64.exe`, `qemu-img.exe`, `adb.exe`).
  4. `crates/ff-database` — Bundled SQLite (`rusqlite` `0.32`), WAL mode, `PRAGMA quick_check`, migration runner (`001_initial_schema.sql`), guest defaults, settings/profile/diagnostic DAOs.
  5. `crates/ff-vm-manager` — `QemuWhpxSupervisor` (`QemuLaunchConfig`, `VmDriveSpec`, `VmDriveFormat`, `RuntimeManifest`), `QemuImgManager` (QCOW2 creation/snapshots/persistent `userdata`), `QmpClient` (`qmp_capabilities`, `query-status`, `quit`), stderr crash drain, QCOW2 (`QFI\xfb`) & ISO9660 (`CD001`) validation.
  6. `crates/ff-android-manager` — `AdbBridge` (`connect`, `disconnect`, `reconnect`, `device_state`, `getprop`, `list_packages`, `install_apk` with `user_confirmed` gate, `launch_package`, `uninstall_package`) and `validate_package_name`.
  7. `crates/ff-store` — `StoreCatalogue` reading `services/catalogue-api/dev-catalogue.json`, search/category filtering, HTTPS `downloadUrl` enforcement.
  8. `crates/ff-apk-manager` — Standard `.apk` ZIP central directory & binary `AndroidManifest.xml` parser (`inspect_apk`), ABI/minSdk inspection, v1/v2+ signature checks, SHA-256 digest calculation, security warnings.
  9. `crates/ff-downloads` — Resumable `.part` HTTP `Range` downloader (`download_file_resumable`) with pause/cancel atomic token and mandatory `verify_file_sha256` verification.
  10. `crates/ff-performance` — `assess_hardware`, `classify_hardware` (`Compatible`, `CompatibleWithLimitations`, `NotRecommended`, `Unsupported`), `clamp_vm_spec`, `EnumDisplayDevicesW` GPU probe, `MonitoringMode` cadence (`1500 ms` active, `7000 ms` background, paused idle).
  11. `crates/ff-accounts` — Offline Guest status + Windows DPAPI (`CryptProtectData`/`CryptUnprotectData`) encrypted token storage (`protect_secret_dpapi`/`unprotect_secret_dpapi`).
  12. `apps/desktop/src-tauri` — `AppState` (`paths`, `db`, `Arc<QemuWhpxSupervisor>`) and 16 registered Tauri IPC commands (`src/commands.rs`, `src/lib.rs`).

### 1.2 Frontend Routing, Components & Tauri IPC
- **Routing (`apps/desktop/src/App.tsx`):** Section state (`NavSectionId`) switches across 8 lazy-loaded views (`DashboardView`, `StoreView`, `LibraryView`, `DownloadsView`, `RuntimeView`, `PerformanceView`, `SettingsView`, `AccountView`).
- **Components (`apps/desktop/src/components/`):** `Sidebar.tsx`, `StatusPill.tsx`, `Panel.tsx` (`Card`, `SectionHeader`, `StatTile`), `ProfileSelector.tsx`, `PreviewBanner.tsx`.
- **IPC Client & Contracts:** `apps/desktop/src/lib/ipc.ts` + `shared/contracts/ipc.ts` (typed invoke wrappers + clean browser-preview fallback when `__TAURI_INTERNALS__` is absent).
- **Capabilities & CSP (`apps/desktop/src-tauri/`):** `capabilities/default.json` grants only `core:default` (no shell plugin or arbitrary FS access exposed to WebView). `tauri.conf.json` enforces `default-src 'self'`.

### 1.3 SQLite Schema & Migrations
- `crates/ff-database/migrations/001_initial_schema.sql` creates 12 tables: `users`, `local_profiles`, `runtimes`, `runtime_instances`, `games`, `game_installations`, `downloads`, `gaming_profiles`, `profile_settings`, `app_settings`, `launch_history`, and `diagnostic_events`.
- WAL mode, `foreign_keys = ON`, `busy_timeout = 5000`, and parameterized SQL bindings (`?1`, `?2`) are active.

### 1.4 Incomplete Features & Technical Debt Identified
| Area | Concrete Debt / Gap Observed | Target Remediation Phase |
|---|---|---|
| **Android Boot & Graphics HAL** | Stock `sdk_phone64_x86_64` (`x86_64-34_r04.zip`) bundles only Ranchu `goldfish_pipe` HALs (`composer3-service.ranchu`, `vulkan.ranchu.so`). `SurfaceFlinger` aborts under upstream QEMU 10.2.0 (`RenderEngine: no suitable EGLConfig found, giving up`), preventing `sys.boot_completed=1`, `PackageManager`, and live APK install/launch/uninstall. | Phase 01 |
| **Runtime-to-IPC Wiring** | `start`, `restart`, `wait_for_boot`, ADB status/diagnostics, guest display window embed/launch, fullscreen control, and live APK install/uninstall/launch commands are not exposed in `apps/desktop/src-tauri/src/commands.rs`. | Phase 01 & 02 |
| **Frontend Runtime Controls** | `RuntimeView.tsx` still displays Phase 2 labels (`"State: uninitialized"` amber badge, disabled `"Boot Runtime (Phase 4)"`, `"Shutdown (Phase 4)"`, `"Snapshot / Recover (Phase 5)"`). `DashboardView.tsx` has no START/STOP/RESTART runtime controls. | Phase 02 |
| **Store & Download Queue Wiring** | `StoreView.tsx` displays catalogue entries and has no download action button, pagination, or image caching. `get_download_queue_status` returns hardcoded `DownloadState::Queued`. | Phase 03 |
| **My Games Library Sync** | `LibraryView.tsx` displays `0 Installed`; `game_installations`, `games`, and `launch_history` SQLite tables lack CRUD DAOs and `adb shell pm list packages` sync. | Phase 06 |
| **Split APK & Free Fire Support** | `ff-apk-manager` rejects `.apks`/`.xapk` bundles (`inspect_apk` line 59). `Free Fire` / `Free Fire MAX` ARM translation feasibility under pure 64-bit WHPX AOSP is untested. | Phase 04 |
| **Controls & Performance Schema** | No key-mapping / control-profile SQLite tables or Windows-to-ADB/virtio input injection exist. `app_settings.active_performance_profile` CHECK constraint only permits `'potato'`, `'balanced'`, `'performance'` (missing `'low_resource'` and `'custom'`). | Phase 05 & 07 |
| **Production Rust Panic / Expect Debt** | Four `.expect(...)` calls (`crates/ff-vm-manager/src/lib.rs:673,747,815`; `apps/desktop/src-tauri/src/lib.rs:83`) and two `panic!` calls (`apps/desktop/src-tauri/src/lib.rs:26,35`) sit outside `#[cfg(test)]`. | Phase 01 & 08 |
| **Accessibility Debt** | `index.css` lacks global `:focus-visible` ring and `@media (prefers-reduced-motion: reduce)` handling; no skip-to-content link in `App.tsx`; filter buttons lack `aria-pressed`; WebView idle memory across 6 child processes is `381.75 MB` Working Set (`185.15 MB` private commit). | Phase 02 & 08 |

---

## 2. Empirical Phase 00 Baseline Summary

Measured on developer hardware (`AMD Ryzen 7 5825U`, 16 logical threads, 16 GB RAM, AMD Radeon Graphics, Windows Build `26300`) — see [PERFORMANCE_STANDARDS.md](./PERFORMANCE_STANDARDS.md) for methodology:
- **Launcher Cold Startup:** `1,947.5 ms` to `MainWindowHandle` (Release binary).
- **Launcher Warm Startup:** `1,650.6 ms` to `MainWindowHandle`.
- **Launcher Idle CPU (5s–10s window):** `0.0000%` on main `ff-launcher-desktop.exe` (`281.2 ms` cumulative).
- **Launcher Full Process Tree Idle Memory (7 processes = `1x ff-launcher-desktop.exe` + `6x msedgewebview2.exe`):** `381.75 MB` Working Set, `185.15 MB` Private Commit.
- **WHPX QEMU 10.2.0 QMP Ready:** `0.612 s`.
- **Android 14 (`sdk_phone64_x86_64`) WHPX Early Boot (`hvc0 console:/ $`):** `8.305 s` (`sys.boot_completed` blocked by Ranchu EGL dependency).
- **ADB Connect + `get-state` (`device`):** `105.8 ms`.
- **WHPX VM Process Footprint (~22s, `-smp 4 -m 3072`):** `974.99 MB` Working Set, `3,186.02 MB` Private Commit, `27.98 s` CPU time.

---

## 3. Master Execution Roadmap & Phase Gates

Progression strictly obeys dependency gates: a dependent phase cannot begin until critical acceptance criteria of its predecessor pass.

| Phase | Name | Primary Gate Criteria | Current Status |
|---|---|---|---|
| **00** | **Codebase Audit & Baseline** | Full repo audit, empirical baseline metrics, 5 standards/matrix docs created, regression checks green | **Completed (2026-12-11)** |
| **01** | **Android Runtime Foundation** | Pure 64-bit AOSP boots `sys.boot_completed=1` under WHPX with verified graphics backend (no silent TCG fallback), persistent `userdata`, ADB `device`, APK install/launch/uninstall, 3x restart & crash recovery | **Completed (2026-12-11 — Verified via `phase01_full_whpx_boot_apk_and_3cycle_recovery`)** |
| **02** | **Gaming Dashboard** | Verified real START/STOP/RESTART controls, live boot/ADB/QMP status, display window + fullscreen, responsive UI, crash recovery | **Completed (2026-12-11 — Verified via `phase02_windowed_display_and_fullscreen_toggle` & unit tests)** |
| **03** | **FF Store** | Authorized API/catalogue search, pagination, categories, cached artwork, live download progress, SHA-256 verification, retry/cancel | **Completed (2026-12-11 — Verified via `phase03_verified_fdroid_https_download_and_inspect` & Range tests)** |
| **04** | **Google Play & Free Fire** | Legitimate Play feasibility audit, Split APK (`.apks`/`.xapk`) support, ABI/signature/minSdk validation, Free Fire + Free Fire MAX compatibility evaluation & live test | **Completed (`04A` Feasibility + `04B` Split/OBB Engine Verified; GMS/ARM64 Protected Games Honestly Blocked)** |
| **05** | **Gaming Controls** | SQLite-persisted game-specific keyboard/mouse mappings, fullscreen/DPI/FPS settings, low-latency input dispatch | **Completed (2026-12-11 — Verified via `phase05_live_qmp_input_display_and_fullscreen_e2e`, QMP `6.0–6.2 ms`)** |
| **06** | **My Games** | Real guest package manager synchronization (`pm list packages`), Launch/Update/Uninstall backed by actual Android state | **Completed (2026-12-11 — Verified via `phase06_live_my_games_pm_sync_play_and_uninstall_e2e`)** |
| **07** | **Performance Center** | Balanced / Performance / Low Resource / Custom profiles, hardware-clamped VM/graphics/frame-pacing tuning, live Win32 + runtime telemetry | **Completed (2026-12-11 — Verified via `phase07_performance_center_telemetry_and_clamping_e2e`)** |
| **08** | **Code Quality & Accessibility** | Zero production `expect`/`unwrap`/`panic`, full WCAG 2.2 AA compliance, security review | **Completed (2026-12-12 — 0 Clippy Warnings, 13 Async Offloaded IPCs, WCAG Code Audit)** |
| **09** | **QA & Production Release** | Clean install, long-run soak, security/accessibility tests, before/after benchmarks, signed/verified Windows installer (`MSI`/`NSIS`) | **Release Candidate Verified (2026-12-12 — All 7 Live E2Es + NSIS/MSI Extract/Benchmarks Passed; Unsigned; Pending License & GitHub Publish)** |

---

## 4. Linked Standards Documents
- [PERFORMANCE_STANDARDS.md](./PERFORMANCE_STANDARDS.md)
- [CODE_QUALITY_STANDARDS.md](./CODE_QUALITY_STANDARDS.md)
- [ACCESSIBILITY_STANDARDS.md](./ACCESSIBILITY_STANDARDS.md)
- [COMPATIBILITY_MATRIX.md](./COMPATIBILITY_MATRIX.md)

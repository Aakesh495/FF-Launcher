# Changelog

All notable changes to **FF Launcher** are documented in this file based on verified Git commits and phase completion gates.

## [0.1.0-rc] — Phase 09 Release Candidate (2026-12-12, updated 2026-12-13)

### Added & Hardened (Operator Sign-Off Readiness, 2026-12-13)
- Added [docs/FINAL-OPERATOR-SIGNOFF.md](./docs/FINAL-OPERATOR-SIGNOFF.md) with pre-test safety checks, 9-view Narrator/NVDA & 200% DPI checklists, elevated PerMachine MSI procedure, unattended 120-minute soak instructions, failure diagnosis, retest steps, and evidence result template.
- Added [scripts/audit_uia_views.ps1](./scripts/audit_uia_views.ps1) (verified `18` UIA sweeps across all 9 views at default `1280x800` + `1024x680` with `0` unnamed or clipped controls).
- Added [scripts/verify_msi_permachine.ps1](./scripts/verify_msi_permachine.ps1) (`-CheckOnly` preflight verified; checks MSI SHA-256, PerMachine `Program Files` install, Start Menu/Desktop shortcuts, launch, DB init/preservation, `/fa` repair, and `/x` uninstall cleanup).
- Added [scripts/soak_2hour.ps1](./scripts/soak_2hour.ps1) (repeatable 120-minute CSV/log soak runner tracking start/end timestamps, host CPU %, desktop CPU/WS, process count, QEMU cleanup status, WER/exit crashes, app log status, disk free space, and SQLite DB hash preservation; 1-cycle live WHPX dry run passed cleanly).
- Added [scripts/sign_release.ps1](./scripts/sign_release.ps1) (`-CheckOnly` verified `NotSigned`; enforces self-signed rejection on store & `.pfx` certificates, SHA-256 + RFC-3161 signing, `/pa /all` verify, and `SHA256SUMS.txt` update).

### Changed & Polished
- Reconciled root [Cargo.toml](./Cargo.toml) and all 12 crate manifests from provisional `MIT OR Apache-2.0` to `license-file = "LICENSE"` matching the confirmed **Source-Available / All Rights Reserved** [LICENSE](./LICENSE).
- Fixed narrow/200%-DPI wrapping in `App.tsx` `<header>` (`min-h-14 flex-wrap gap-2 py-2`) and verified live Win32/WebView2 UI Automation exposure (`199` UIA nodes, `17` visible buttons, `0` unnamed buttons).
- Added [PHASE-09-PENDING-CHECKS.md](./PHASE-09-PENDING-CHECKS.md) tracking manual Narrator/NVDA, 200% DPI, elevated PerMachine MSI, multi-hour soak, Authenticode signing, runtime provisioning, and Free Fire limitations.
- Polished production UI across `Sidebar`, `StoreView`, `DashboardView`, `RuntimeView`, `AccountView`, `SettingsView`, `DownloadsView`, `LibraryView`, and `PerformanceView`: removed internal phase labels (`Ph X`, `Phase 10`) and raw markdown backticks, added live catalogue/library loading indicators and error surfacing, and wired `RuntimeView` preset selection to persistent SQLite settings.
- Hardened `.gitignore` exclusions for `.sqlite-shm`, `.sqlite-wal`, `.apks`, `.xapk`, `.obb`, `.iso`, `.pem`/`.pfx`/`.key` certificates, crash dumps, `backups/`, and `release/` directories while preserving verified safe fixtures under `tests/fixtures/`.
- Added release documentation ([README.md](./README.md), [CHANGELOG.md](./CHANGELOG.md), [THIRD-PARTY-NOTICES.md](./THIRD-PARTY-NOTICES.md)) and documented runtime setup + compatibility boundaries.

## [0.1.0] — Phases 00–08 Verified History

- **Phase 08 (`8e4423f`, `5b8ac73`) — Code Quality & Accessibility:**
  - Offloaded 13 blocking ADB, APK inspection, Win32 telemetry, and shutdown Tauri IPC commands onto `tokio::task::spawn_blocking`.
  - Cleared all Cargo Clippy warnings (`0` warnings across `--workspace --all-targets`), confirmed `0` non-test `unwrap()`/`expect()`/`panic!()`, and completed `// SAFETY:` comments on Win32 FFI `unsafe` blocks.
  - Applied WCAG 2.2 AA fixes: mobile drawer focus restoration (`App.tsx`), explicit `<label>` + `aria-live` / `role="alert"` banners, Arrow-key control pin nudging, `0` remaining low-contrast `zinc-500/600` classes, and screen-by-screen audit matrix.
- **Phase 07 (`67693cf`, `63c4433`) — Performance Center:**
  - Added `Custom` profile (`003_performance_custom.sql`), host-protected CPU/RAM clamping, native Win32 host + launcher + VM process tree telemetry (`GetSystemTimes`, `GlobalMemoryStatusEx`, `GetSystemPowerStatus`, `CreateToolhelp32Snapshot`), adaptive cadence (`1500 ms` / `7000 ms` / `Idle`), and honest unsupported sensor reporting.
- **Phase 06 (`9f7e367`, `3a22b38`) — My Games Library:**
  - Implemented single-call `adb` package sync + running PID lookup, SQLite transactional library state, launch history, real `PLAY`, `STOP`, `UPDATE`, and `UNINSTALL` controls.
- **Phase 05 (`f178f0a`, `5320e53`) — Gaming Controls:**
  - Added SQLite `control_profiles` + `control_bindings`, persistent `TCP_NODELAY` QMP `input-send-event` dispatch (`~6 ms`), live `wm size`/`density`/`FPS`, and 16:9 interactive Control Editor.
- **Phase 04A & 04B (`af96162`..`0268dae`) — Play Feasibility, DEX Fix & Split Bundles:**
  - Fixed DEX `map_list` ordering in test APK generator, added streaming Zip/Zip64 `.apk`/`.apks`/`.xapk` + OBB staging engine with strict traversal/signature guards, and documented honest GMS/ARM64 blocking for Free Fire / Free Fire MAX.
- **Phase 03 (`ecdf0ad`, `f5e49dd`) — FF Store & Resumable Downloads:**
  - Implemented TTL-cached paginated catalogue, HTTPS resumable HTTP `Range` downloader, SHA-256 verification, and SQLite download persistence.
- **Phase 02 (`37ccb71`, `f642770`, `be62b6e`) — Gaming Dashboard:**
  - Built `RuntimeCoordinator` 7-step async `START`/`STOP`/`RESTART`/`RECOVER` pipeline, Win32 display focus/fullscreen manager, and accessible dashboard UI.
- **Phase 01 (`9a3b669`, `b570997`) — Android Runtime Foundation:**
  - Verified pure 64-bit AOSP 14 boot (`sys.boot_completed=1`) under WHPX + `gfxstream`, QMP, ADB, APK lifecycle, and 3-cycle restart/crash recovery.
- **Phase 00 (`469bdfd`) — Greenfield Audit & Baseline:**
  - Established Tauri 2 + React 19 + TypeScript + Rust 12-crate monorepo, empirical baseline benchmarks, and architecture standards.

# FF Launcher — Development Roadmap

| Phase | Name | Status | Scope Summary |
|---|---|---|---|
| 0 | Technical Research & Feasibility | Completed | AOSP, QEMU, WHPX, x86-64/ARM, graphics, licensing, hardware ADR |
| 1 | Greenfield Foundation | Completed | Monorepo, Tauri 2 + React + TS + Tailwind, Rust core crates, native build |
| 2 | Premium Frontend | Completed | Dark gaming UI across all 8 sections, lazy-loaded views |
| 3 | Local Core & Guest System | Completed | SQLite (`ff-database`), migrations, guest profile, persisted settings |
| 4 | Android Runtime PoC (Phase 01 Foundation) | Completed | Pure-64-bit AOSP 14 (`sdk_phone64_x86_64`) boots to `sys.boot_completed=1` (`22.75–29.23 s`) under WHPX + hardware `gfxstream` (`AMD Radeon` ES 3.1 / Vulkan 1.3), QMP, ADB `device`, live `ff-poc-test.apk` install/launch/uninstall, and 3-cycle restart + forced crash recovery verified |
| 5 | FF Runtime Engine & Dashboard (Phase 02) | Completed | Event-driven `RuntimeCoordinator` wired to Dashboard `START`/`STOP`/`RESTART`, 7-step boot progress, ADB status, Win32 Qt display/borderless fullscreen toggle (`30.42 s` E2E), error recovery, and WCAG keyboard/reduced-motion upgrades |
| 6 | FF Store (Phase 03) | Completed | Paginated TTL-cached catalogue (`StoreCatalogueCache`), artwork metadata, throttled event-driven HTTP `Range` downloader, Pause/Resume/Retry/Cancel, SQLite persistence, and live HTTPS SHA-256 verification (`org.fdroid.fdroid`, `13.61 s`) |
| 7 | Download & APK Manager (Phase 04A/B) | Completed | Remediated `ff-poc-test.apk` DEX order (`111.75 s` 4-cycle gate), streaming `.apk`/`.apks`/`.xapk` inspector, OBB validation, atomic `adb install-multiple`, and honest GMS/ARM64 blocking (`phase04_split_xapk_obb_and_arm_block_e2e`) |
| 8 | Gaming Controls & Keymap Engine (Phase 05) | Completed | SQLite `control_profiles` + `control_bindings`, persistent `TCP_NODELAY` QMP `input-send-event` (`6.0–6.2 ms`), live `wm size`/`density`/`peak_refresh_rate`, fullscreen auto-apply, and interactive 16:9 Control Editor (`phase05_live_qmp_input_display_and_fullscreen_e2e`, `29.39 s`) |
| 9 | My Games Library (Phase 06) | Completed | Batched guest PM + PID sync (`1284 ms` cold, `1`-tx SQLite sync), cover/icon/version/date cards, real `PLAY` (with control profile & PID), `STOP`, `UPDATE`, `UNINSTALL`, launch history (`phase06_live_my_games_pm_sync_play_and_uninstall_e2e`, `36.70 s`) |
| 10 | Performance Engine & Telemetry (Phase 07) | Completed | `Low Resource`/`Balanced`/`Performance`/`Custom` SQLite migration & clamping, native Win32 CPU/RAM/VM tree telemetry (`192.57 ms`), adaptive `1.5s`/`7s`/Idle cadence, honest sensor boundaries (`phase07_performance_center_telemetry_and_clamping_e2e`, `34.27 s`) |
| 11 | Code Quality, Accounts & QA (Phase 08) | Completed | `0` Clippy warnings, `0` non-test `unwrap`/`expect`/`panic!`, 13 blocking IPC commands offloaded to `spawn_blocking`, `// SAFETY:` coverage, WCAG 2.2 AA view fixes & re-verified 4-profile telemetry (`41.03 s`) |
| 12 | Production Release (Phase 09 RC) | Release Candidate | All 7 live integration suites passed, UI polish + docs + third-party notices, cold `150.7 ms` / warm `63.1 ms` launch, NSIS clean install/uninstall & MSI integrity verified, RC artifacts staged; pending License confirmation & public GitHub publish |

# FF Launcher — Development Roadmap

| Phase | Name | Status | Scope Summary |
|---|---|---|---|
| 0 | Technical Research & Feasibility | Completed | AOSP, QEMU, WHPX, x86-64/ARM, graphics, licensing, hardware ADR |
| 1 | Greenfield Foundation | Completed | Monorepo, Tauri 2 + React + TS + Tailwind, Rust core crates, native build |
| 2 | Premium Frontend | Completed | Dark gaming UI across all 8 sections, lazy-loaded views |
| 3 | Local Core & Guest System | Completed | SQLite (`ff-database`), migrations, guest profile, persisted settings |
| 4 | Android Runtime PoC | In Progress (Blocked) | **Passed:** Pure-64-bit AOSP 14 image (`sdk_phone64_x86_64`) provisioned + `userdata.qcow2` persistence across restarts/crash recovery; QEMU+WHPX boots kernel/vold/apex/`zygote64` with zero 32-bit faults; ADB `device`, `x86_64`, `zygote64`, CI pipeline & Rust `ff-vm-manager` WHPX tests pass. **Failed:** `SurfaceFlinger` aborts (`no suitable EGLConfig found`), leaving `sys.boot_completed` empty and `package`/`activity` services `not found`; Cycle 1 ADB timed out in 12s window. **Blocked:** Stock SDK uses Ranchu `goldfish_pipe` HALs unavailable in QEMU 10.2.0, and local/standard runners lack >= 64 GB RAM / >= 350 GB SSD to compile `ff_x86_64_only` from AOSP source. **Not tested:** Live `pm install`/`am start`/`pm uninstall` on pure-64-bit WHPX |
| 5 | FF Runtime Engine | Pending | Full VM lifecycle, AOSP image provisioning, graphics, recovery |
| 6 | FF Store | Core Implemented | `ff-store` local dev catalogue, search/categories, HTTPS & policy checks |
| 7 | Download & APK Manager | Core Implemented | `ff-apk-manager` (standard `.apk`) & `ff-downloads` resumable HTTPS; split APKs later |
| 8 | Gaming Center | Pending | `My Games` launch flow & Free Fire real-runtime compatibility gate |
| 9 | Performance Engine | Core Implemented | `ff-performance` Win32 hardware tiering, GPU adapter probe, clamping, adaptive cadence |
| 10 | Optional Account System | In Progress | `ff-accounts` Guest mode + Windows DPAPI token protection; cloud sync API pending |
| 11 | QA & Compatibility | Pending | End-to-end runtime, security, recovery, low-spec PC test matrix |
| 12 | Production Release | Pending | Signed Windows installer, updater, runtime distribution |

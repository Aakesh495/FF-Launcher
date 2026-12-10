# FF Launcher — Project Status

**Last Updated:** 2026-12-10  
**Current Phase:** Phases 0–3, 6, 7, 9 Implemented & Tested; Phase 4 PoC Partially Verified (Real QEMU+WHPX+Android Kernel/SystemServer/SLIRP Working; Pure-64-bit AOSP & ADB `hostfwd` Open)

## Completed & Verified Milestones

- **Phase 0 — Technical Research & Feasibility (`Completed`)**
  - Documented [ADR-001](./docs/ADR-001-RUNTIME-ARCHITECTURE.md), architecture, security, runtime design, and database schema.
- **Phase 1 — Greenfield Foundation (`Completed & Verified`)**
  - Monorepo in `D:\Aakesh\H-Launcher` with Git, Bun workspace, Cargo workspace, portable `w64devkit` + Rust GNU toolchain helper ([scripts/with-toolchain.ps1](./scripts/with-toolchain.ps1)), Tauri 2 native `.exe` (`target/release/ff-launcher-desktop.exe` + `WebView2Loader.dll`) and MSI/NSIS bundles.
- **Phase 2 — Premium Frontend (`Completed & Verified`)**
  - Dark-graphite/black + purple/cyan responsive dashboard across all 8 views (`Dashboard`, `FF Store`, `My Games`, `Downloads`, `FF Runtime`, `Performance`, `Settings`, `Account`) with lazy-loaded chunks.
- **Phase 3 — Local Core & Guest System (`Completed & Verified`)**
  - `crates/ff-database` (`rusqlite` `bundled`, WAL mode, `PRAGMA quick_check`, schema migrations for 12 entities, offline Guest profile, persisted settings & diagnostic events) wired into Tauri IPC and verified at runtime (`%LOCALAPPDATA%\FFLauncher\data\ff_launcher.sqlite`).
- **Phase 6 — FF Store (`Core Implemented & Wired`)**
  - `crates/ff-store` + `services/catalogue-api/dev-catalogue.json` wired to `StoreView` via `get_store_catalogue` IPC (search, categories, HTTPS & distribution-policy enforcement).
- **Phase 7 — Download Manager & APK Manager (`Core Implemented & Wired`)**
  - `crates/ff-apk-manager` (ZIP parser + `flate2` + binary AXML manifest parser + ABI/minSdk/signature checks + SHA-256 + security warnings + user-confirmation gate) wired to `DownloadsView` (`inspect_apk_file`).
  - `crates/ff-downloads` (async `reqwest` streaming, `.part` HTTP `Range` resume, pause/cancel, SHA-256 check). Split `.apks`/`.xapk` bundles remain deferred to a later subphase.
- **Phase 9 — Performance Engine (`Core Implemented & Wired`)**
  - `crates/ff-performance` + `ff-diagnostics` probe live Win32 CPU logical cores, `GlobalMemoryStatusEx` RAM, `GetDiskFreeSpaceExW` storage, `EnumDisplayDevicesW` GPU adapter names, `WHvGetCapability` WHPX readiness, VM resource clamping, hardware classification, and adaptive monitoring cadence (`1.5s` active / `7s` background / idle paused).

## In-Progress & Open Blockers

- **Phase 4 — Android Runtime PoC (`In Progress — Partial Hardware Verification`)**
  - **Verified Working:**
    - `QEMU 10.2.0` (`qemu-system-x86_64.exe`, `qemu-img.exe`), `ADB 37.0.3`, and `android-x86_64-9.0-r2.iso` (965.7 MB) installed/downloaded.
    - `WHvGetCapability(HypervisorPresent) = 1` and QEMU `-accel whpx` operational on AMD Ryzen 7 5825U.
    - `ff-vm-manager` boots QEMU+WHPX, executes QMP `query-status`/`quit` over TCP, and creates/snapshots `qcow2` disks (`3/3` tests passing).
    - Android-x86 `9.0-r2` (`x86_64`) boots kernel, `/init`, `surfaceflinger` (`-display sdl,gl=on -device virtio-vga-gl`), `zygote64`, `system_server`, `pm list packages`, `adbd`, and SLIRP guest networking (`ping 10.0.2.2`, `0.55–0.85 ms`, 0% loss).
  - **Open Phase 4 Blockers:**
    1. Dual-ABI `android-x86_64-9.0-r2` 32-bit `zygote` (`app_process32`) hits `SIGSEGV (SI_KERNEL)` on `int 0x80`/`vdso32` under WHPX on AMD Zen 3, blocking full `sys.boot_completed=1`. Requires building a **pure 64-bit `zygote64` AOSP `x86_64` image**.
    2. Host-to-guest `adb connect 127.0.0.1:<port>` over QEMU SLIRP `hostfwd` reports `device offline` / timeout despite guest `adbd` listening on `:::5555` and `ping 10.0.2.2` succeeding.
    3. Live guest APK installation and app launch inside the booted Android VM are not yet verified.
- **Phase 5 (`Pending Phase 4`)**, **Phase 8 (`Pending Phase 4` — Free Fire untested)**, **Phase 10 (`ff-accounts` DPAPI local token protection verified; cloud sync backend pending)**, **Phases 11–12 (`Pending Phase 4` & code-signing certificate)**.

## Next Actions

1. Build or provision a pure 64-bit (`ro.zygote=zygote64`) AOSP `x86_64` image on Linux CI to eliminate 32-bit `int 0x80` WHPX crashes and verify `sys.boot_completed=1`.
2. Resolve QEMU SLIRP `hostfwd` -> `adbd` handshake (or `virtio-serial` / `vsock` ADB bridge) and demonstrate live test APK install & launch (completing Phase 4).
3. Proceed to Phase 5 full runtime integration and Phase 8 Free Fire compatibility testing.

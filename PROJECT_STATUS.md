# FF Launcher — Project Status

**Last Updated:** 2026-12-10  
**Current Phase:** Phases 0–3, 6, 7, 9 Implemented & Tested; Phase 4 PoC Hardware & Runtime Verification Executed (ADB SLIRP `device` + Restart Persistence, Pure-64-bit AOSP Spec, TCG `sys.boot_completed=1`, Test APK Tooling & VM Stability/Recovery Verified; Pure-64-bit AOSP Linux Image Build Pending for WHPX `pm install` Completion)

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
  - `crates/ff-performance` + `ff-diagnostics` probe live Win32 CPU logical cores, `GlobalMemoryStatusEx` RAM, `GetDiskFreeSpaceExW` shared storage helper, `EnumDisplayDevicesW` GPU adapter names, `WHvGetCapability` WHPX readiness, VM resource clamping, hardware classification, and adaptive monitoring cadence (`1.5s` active / `7s` background / idle paused).

## In-Progress & Open Blockers

- **Phase 4 — Android Runtime PoC (`In Progress — Blocked on Pure-64-bit AOSP Linux Image for WHPX App Install`)**
  - **Verified Working:**
    - `QEMU 10.2.0` (`qemu-system-x86_64.exe`, `qemu-img.exe`), `ADB 37.0.3`, OpenSSL `4.1.0`, and `android-x86_64-9.0-r2.iso` (965.7 MB) verified on Windows 11 x64 (`AMD Ryzen 7 5825U`, 16 GB RAM).
    - **Task 2 (ADB Connectivity Resolved):** Root-caused SLIRP `hostfwd` failure to missing `wifi_eth` DHCP lease plus Android `netd` policy-routing (`ip rule`) and `mangle`/`nat`/`filter` `iptables` chains (`xtables lock` contention solved with `iptables -w`). Applying `ip rule add from all lookup main pref 1`, `wifi_eth` `10.0.2.15/24` via `10.0.2.2`, ARP warm-up `ping -c 1 10.0.2.2`, `iptables -w` chain flush, and `service.adb.tcp.port=5555` yields `adb connect 127.0.0.1:<port>` -> `device`, `adb shell getprop ro.product.cpu.abi` -> `x86_64`, `adb shell pm list packages` -> `99` packages, and survives VM restart (`Boot 2` -> `device`, `adb shell getprop ro.build.version.release` -> `9`).
    - **Task 3 (Pure 64-bit AOSP Spec & WHPX vs TCG Proof):** Authored reproducible AOSP `x86_64`-only build artifacts ([build.env](./android/aosp-config/build.env), [ff_x86_64_only.mk](./android/device-config/ff_x86_64_only.mk), [BoardConfig.mk](./android/device-config/BoardConfig.mk), [build-aosp-x86_64.sh](./android/build-scripts/build-aosp-x86_64.sh), [AOSP_IMAGE_SPEC.md](./docs/AOSP_IMAGE_SPEC.md)). Empirical QEMU `-accel tcg` control confirmed zero `zygote`/`SIGSEGV` faults on the same ISO, proving the `app_process32` (`__kernel_vsyscall`/`__libc_int0x80`) `SIGSEGV (SI_KERNEL)` crash is strictly a 32-bit WHPX compatibility fault.
    - **Task 4 (TCG Complete Boot):** Under `-accel tcg` (with `pm.dexopt.first-boot=extract` set before package scan), `android-x86_64-9.0-r2` reached `zygote64`, `system_server`, `Service package: found`, and **`sys.boot_completed=1`**.
    - **Task 5 (Test APK Generation & Inspection):** Added [build_test_apk.py](./scripts/build_test_apk.py) generating harmless v1-signed `tests/fixtures/ff-poc-test.apk` (`com.fflauncher.poctest`, 2908 bytes); verified via `ff-apk-manager` unit test, pushed via `adb push` (0.000s), and streamed to `PackageInstaller` via `cmd package install-create -t` + `cmd package install-write` (`WRITE_RC=0`).
    - **Task 6 (Runtime Stability & Recovery):** `ff-vm-manager` and `ff-android-manager` enforce QCOW2 (`QFI\xfb`) and ISO9660 (`CD001`) header validation before spawn, pre-creation Win32 free-storage checks (`validate_storage_headroom` / `create_qcow2_checked`), repeated `restart()`, `drain_child_stderr` premature-exit capture + crash recovery, ADB `disconnect`/`reconnect`/`device_state`/`getprop`/`uninstall_package`, and SQLite `diagnostic_events` logging on runtime shutdown.
  - **Open Phase 4 Prerequisites / Blockers:**
    1. **Pure 64-bit (`ro.zygote=zygote64`) AOSP `x86_64` Runtime Image Not Yet Built:** Host is 16 GB RAM Windows 11 with no WSL Linux distribution (`wsl --list --verbose` empty); AOSP source compilation requires an Ubuntu 22.04/24.04 x86_64 build host (>= 64 GB RAM, >= 350 GB SSD), and direct `dl.google.com` system-image download throttled at ~18 KB/s. Without this image, WHPX cannot reach `sys.boot_completed=1`.
    2. **Live `pm install` Commit Blocked on Dual-ABI GApps Live-CD Under TCG:** On `android-x86_64-9.0-r2.iso` under software TCG (`tmpfs` `/data` + `com.android.vending` required package verifier + `com.google.android.gms` instant-app resolver + background `dex2oat`), `pm install` / `cmd package install-commit` blocks in `PackageManager` (`InstantAppResolverConnection` timeout) until `system_server`'s 60s Watchdog triggers (`sysrq: Show Blocked State`, `Broken pipe (32)`), leaving live `am start` and `pm uninstall` of `com.fflauncher.poctest` pending execution on a pure-64-bit WHPX image.
- **Phase 5 (`Pending Phase 4`)**, **Phase 8 (`Pending Phase 4` — Free Fire untested)**, **Phase 10 (`ff-accounts` DPAPI local token protection verified; cloud sync backend pending)**, **Phases 11–12 (`Pending Phase 4` & code-signing certificate)**.

## Next Actions

1. Execute [build-aosp-x86_64.sh](./android/build-scripts/build-aosp-x86_64.sh) on a >= 64 GB RAM Ubuntu 22.04/24.04 x86_64 build host or GitHub/self-hosted Linux runner to produce the pure 64-bit (`ro.zygote=zygote64`, no GApps) AOSP `x86_64` image + `runtime-manifest.json`.
2. Provision that image onto Windows (`%LOCALAPPDATA%\FFLauncher\runtimes\`), boot natively with `QemuWhpxSupervisor` (`-accel whpx`), and execute the live `pm install` -> `am start` -> `pm uninstall` check on `ff-poc-test.apk`.
3. Proceed to Phase 5 full runtime integration and Phase 8 Free Fire compatibility testing.

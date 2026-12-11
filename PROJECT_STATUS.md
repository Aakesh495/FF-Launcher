# FF Launcher — Project Status

**Last Updated:** 2026-12-11  
**Current Phase:** Phases 0–3, 6, 7, 9 Implemented & Tested; Phase 4 Pure-64-bit WHPX Finalization Executed (**NOT Complete — Blocked on `goldfish_pipe` HAL in Stock SDK Image / Missing 64 GB Ubuntu AOSP Source-Build Host**)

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

## Phase 4 — Pure 64-bit AOSP Runtime Verification Matrix (`In Progress — Blocked`)

### Passed
- **Pure 64-bit AOSP 14 Runtime Provisioned (`sdk_phone64_x86_64`):** Official AOSP API 34 (`x86_64-34_r04.zip`, `720,747,116` bytes, SHA-256 `b57f6386af25b0fe5488e77196b43c03778c6760e6f4311611d090391b9cb2b3`, flavor `sdk_phone64_x86_64-userdebug`, `UE1A.230829.036.A1`, zero GMS/Play Store) provisioned to `%LOCALAPPDATA%\FFLauncher\runtimes\android-14-x86_64\x86_64\` with persistent FBE-capable `ext4` `userdata.qcow2` (2048 MB) and `metadata.qcow2` under `instance-poc\`.
- **Reproducible Linux CI Build Config & Rust WHPX Provisioning:** Fixed [build.env](./android/aosp-config/build.env), [AndroidProducts.mk](./android/device-config/AndroidProducts.mk), [ff_x86_64_only.mk](./android/device-config/ff_x86_64_only.mk), [build-aosp-x86_64.sh](./android/build-scripts/build-aosp-x86_64.sh), [build-aosp-x86_64.yml](./.github/workflows/build-aosp-x86_64.yml), [AOSP_IMAGE_SPEC.md](./docs/AOSP_IMAGE_SPEC.md), `crates/ff-vm-manager` (`-cpu qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt`, direct `-kernel`/`-initrd`/`-append`, extra drives, `-serial`, `RuntimeManifest::load_and_validate`, `ensure_persistent_userdata_qcow2`, `has_provisioned_x86_64_runtime`), and `apps/desktop/src-tauri/src/lib.rs`.
- **QEMU 10.2.0 WHPX Kernel, Userspace & Zygote64 Boot:** Boots `kernel-ranchu` (`6.1.23-android14-4`), `vold`, `/metadata`, encrypted `/data` (`dm-38`), 12+ APEXes, `keystore2`, `netd`, `adbd`, `hvc0` root shell, and `zygote64` natively under `-machine q35,accel=whpx,kernel-irqchip=off -cpu qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt` with zero 32-bit `SIGSEGV` faults.
- **Host ADB Connectivity on Pure 64-bit WHPX:** `adb connect 127.0.0.1:<port>` -> `device`; `adb shell getprop ro.product.cpu.abi` -> `x86_64`; `adb shell getprop ro.zygote` -> `zygote64`.
- **Multi-Cycle Restart, Forced-Kill Recovery & Persistent `userdata.qcow2`:** Cycles 2–4 achieved QMP `running`, ADB `device`, clean `qmp-quit (rc=0)` restarts, survival of `/data/local/tmp/ff_persist_check` (`FF_PERSIST_V2`) across normal restarts and after forced `proc.kill() (rc=1)` crash recovery; all 33 Rust unit tests (`cargo test --workspace --offline`) including QMP WHPX restart/recovery tests pass outside sandbox.

### Failed
- **Android 14 Full Boot & Package/Activity Services (`sys.boot_completed` empty; `Service package: not found`; `Service activity: not found`):** Under upstream QEMU 10.2.0 WHPX, `SurfaceFlinger` fails at `RenderEngine: no suitable EGLConfig found, giving up` (`SIGABRT` signal 6), triggering `onrestart restart zygote` every ~5s and preventing `system_server` initialization.
- **WHPX Cycle 1 Cold-Boot ADB Timing (`test_whpx_a14_cycles.py`):** Cycle 1 reported `failed to connect to 127.0.0.1:54969` within its initial 12s wait window (Cycles 2, 3, and 4 connected cleanly in ~18.3–19.0s).
- **Sandboxed QEMU QMP Socket Tests:** Running `cargo test` inside the restricted terminal sandbox fails the two live QMP TCP tests with `connection timed out` because sandboxed child sockets are isolated; running outside the sandbox passes 33/33 tests.

### Blocked
- **Stock SDK `ranchu` Graphics HAL Dependency (`goldfish_pipe`):** `sdk_phone64_x86_64` (`vendor.img`) ships only `android.hardware.graphics.allocator@3.0-service.ranchu`, `composer3-service.ranchu`, `vulkan.ranchu.so`, `libEGL_angle.so`, and `libEGL_emulation.so` (zero `drm_hwcomposer`, `minigbm`, or `vulkan.pastel` SwiftShader drivers). Upstream QEMU 10.2.0 lacks Android Emulator's proprietary `goldfish_pipe` host renderer.
- **Reproducible AOSP Source Build (`ff_x86_64_only`) Execution:** Local Windows host has 16 GB RAM, ~160 GB free on `D:`, zero WSL/Docker Linux hosts, and standard GitHub-hosted runners lack the required >= 64 GB RAM and >= 350 GB SSD for full AOSP 14 compilation.

### Not tested
- **Live Pure-64-bit WHPX APK Lifecycle (`pm install` / `am start` / Process Startup / `pm uninstall`) for `ff-poc-test.apk`:** Blocked because `PackageManager` and `ActivityManager` cannot start while `SurfaceFlinger` aborts on missing `goldfish_pipe` / EGL host renderer. (Previously `ff-poc-test.apk` passed static inspection and streaming write verification on Android 9 TCG, not live install commit/launch on pure-64-bit WHPX.)
- **Phase 5 (`Pending Phase 4`)**, **Phase 8 (`Pending Phase 4` — Free Fire untested)**, **Phase 10 (`ff-accounts` DPAPI local token protection verified; cloud sync backend pending)**, **Phases 11–12 (`Pending Phase 4` & code-signing certificate)**.

## Next Actions

1. Provision a >= 64 GB RAM, >= 350 GB SSD Ubuntu 22.04/24.04 x86_64 self-hosted GitHub runner (`[self-hosted, linux, x64, aosp]`) to run [.github/workflows/build-aosp-x86_64.yml](./.github/workflows/build-aosp-x86_64.yml) / [build-aosp-x86_64.sh](./android/build-scripts/build-aosp-x86_64.sh) targeting pure 64-bit AOSP with upstream `virtio-gpu` + `drm_hwcomposer`/`minigbm` or SwiftShader (`vulkan.pastel`), OR integrate an Android `goldfish_pipe`-compatible renderer backend in Phase 5 research.
2. Deploy the resulting image + `runtime-manifest.json` under `%LOCALAPPDATA%\FFLauncher\runtimes\`, verify `sys.boot_completed=1`, `Service package: found`, `Service activity: found`, and complete the `ff-poc-test.apk` live install/launch/uninstall check under QEMU WHPX before marking Phase 4 COMPLETE.

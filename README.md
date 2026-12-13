# FF Launcher

A Windows 11 x64 Android gaming launcher built from scratch with **Tauri 2**, **React 19**, **TypeScript**, **Tailwind CSS 4**, **Rust**, **SQLite**, and a hardware-accelerated **Android AOSP + QEMU + WHPX** runtime.

> **Current Status:** Phase 09 **RELEASE CANDIDATE** (`v0.1.0-rc`, pre-release — automated QA & 7 live WHPX/HTTPS integration suites `PASS`; manual Narrator/NVDA, 200%-DPI, elevated PerMachine MSI, and 120-minute soak checks remain `PENDING`, while Authenticode signing is `BLOCKED` and Free Fire compatibility is a `DOCUMENTED LIMITATION` per [PHASE-09-PENDING-CHECKS.md](./PHASE-09-PENDING-CHECKS.md) and [docs/FINAL-OPERATOR-SIGNOFF.md](./docs/FINAL-OPERATOR-SIGNOFF.md)).
> See [PROJECT_STATUS.md](./PROJECT_STATUS.md), [CHANGELOG.md](./CHANGELOG.md), and [PHASE-09-FINAL-REPORT.md](./PHASE-09-FINAL-REPORT.md).
> **Licensing:** **Source-Available / All Rights Reserved** (see [LICENSE](./LICENSE)). No open-source license or reuse grant is provided. All Rust workspace manifests (`Cargo.toml` and `crates/*/Cargo.toml`) reference root `LICENSE` via `license-file`, alongside third-party attributions in [THIRD-PARTY-NOTICES.md](./THIRD-PARTY-NOTICES.md).

---

## Key Features

- **Guest-First Architecture:** Zero mandatory login or account creation required. All local settings, profiles, download history, and game metadata persist offline in SQLite (`%LOCALAPPDATA%\FFLauncher\data\ff_launcher.sqlite`).
- **FF Android Runtime Engine (`ff-runtime-api`, `ff-vm-manager`):** Pure 64-bit Android 14 (`sdk_phone64_x86_64`, `ro.zygote=zygote64`) executed under **Windows Hypervisor Platform (WHPX)** with hardware **gfxstream / Vulkan / ANGLE** graphics acceleration (never silently falls back to software CPU TCG), QMP lifecycle control, ADB device health monitoring, borderless fullscreen window management, and crash recovery.
- **FF Store & Resumable Downloader (`ff-store`, `ff-downloads`):** Paginated, TTL-cached authorized catalogue with search, category/featured filters, HTTPS enforcement, partial-file (`Range`) resume, pause/cancel/retry, and mandatory SHA-256 verification.
- **APK / APKS / XAPK Manager (`ff-apk-manager`):** Streaming Zip/Zip64 inspector with path-traversal and zip-bomb guards, ABI/minSDK compatibility checks, v1/v2+ signature inspection, OBB expansion staging, security warnings, and explicit 2-step user confirmation before install.
- **Gaming Controls (`ff-android-manager`, SQLite `control_profiles`):** Persistent `TCP_NODELAY` QMP key/mouse mapping, interactive 16:9 viewport pin editor (with keyboard arrow-key nudging), per-game control profiles, live resolution (`wm size`), DPI (`wm density`), FPS cap, and fullscreen preferences.
- **My Games Library (`ff-database`):** Synchronized with Android `PackageManager` (`pm list packages -3`), distinguishing installed vs downloaded-only packages, with real `PLAY`, `STOP`, `UPDATE`, `UNINSTALL`, and launch history.
- **Performance Center (`ff-performance`):** Four resource profiles (`Low Resource (Potato)`, `Balanced`, `Performance`, `Custom`) with host-safe CPU/RAM clamping, native Win32 host + launcher + runtime process-tree telemetry, adaptive cadence (`1.5 s` Active / `7.0 s` Background / `Idle` paused), and honest `"Unavailable"` reporting for unsupported non-admin sensors.
- **Accessibility & Security:** Keyboard navigation, focus restoration on modal drawers, `aria-live` / `role="alert"` banners, reduced-motion support (`prefers-reduced-motion` + in-app toggle), Windows DPAPI token protection (`ff-accounts`), parameterized SQLite queries, and strict Tauri CSP (`core:default` capabilities).

---

## Technology Stack

- **Desktop Shell:** Tauri 2 (`apps/desktop/src-tauri`)
- **Frontend:** React 19, TypeScript 5, Tailwind CSS 4, Lucide Icons, Bun (`apps/desktop/src`)
- **Backend & Core Crates:** Rust (`ff-core`, `ff-runtime-api`, `ff-diagnostics`, `ff-database`, `ff-vm-manager`, `ff-android-manager`, `ff-store`, `ff-apk-manager`, `ff-downloads`, `ff-performance`, `ff-accounts`), Tokio async runtime, bundled SQLite (`rusqlite`)
- **Android Virtualization:** QEMU + Android Emulator (`emulator.exe`) + WHPX + `gfxstream` (pure 64-bit AOSP 14 `x86_64`)

---

## System Requirements (Host PC)

- **OS:** Windows 11 x64 (with **Windows Hypervisor Platform** feature enabled in *Turn Windows features on or off*)
- **CPU:** 64-bit x86_64 processor with hardware virtualization (`SVM` / `VT-x`)
- **RAM:** 8 GB minimum recommended (16 GB tested; VM allocations automatically clamp to protect Windows host stability)
- **GPU:** DirectX 11 / Vulkan-capable GPU with current drivers for hardware `gfxstream`
- **WebView:** Microsoft Edge WebView2 Runtime (built into Windows 11)

---

## Installation Instructions (Desktop Shell + Documented Runtime Scope)

> **Important Distribution Scope:** The Windows installers (`FF Launcher_0.1.0_x64_en-US.msi` and `FF Launcher_0.1.0_x64-setup.exe`) package **the FF Launcher desktop application only**. Large AOSP system images and external Android Emulator / QEMU binaries are **not** bundled into the installer.

1. Enable **Windows Hypervisor Platform** in Windows Optional Features and reboot if prompted.
2. Run either `FF Launcher_0.1.0_x64-setup.exe` (NSIS) or `FF Launcher_0.1.0_x64_en-US.msi` (MSI).
   - *Note:* Phase 09 RC installers are currently **unsigned** (no Authenticode certificate attached), so Windows SmartScreen may prompt before launch.
3. Follow **Runtime Setup Instructions** below before clicking `START` to boot Android.

---

## Runtime Setup Instructions

FF Launcher requires two local runtime prerequisites to boot the Android 14 VM:

1. **Android Emulator & ADB Toolchain (`PATH` or `D:\Aakesh\Tools\android-emulator` fallback):**
   - `emulator.exe` (`>= 35.x` / tested on `37.4.3.0`, Apache-2.0, paired with QEMU GPL-2.0) accessible on `PATH` or installed under `D:\Aakesh\Tools\android-emulator\emulator\emulator.exe`.
   - `adb.exe` (`platform-tools`) on `PATH` (or bundled alongside the emulator tools).
2. **Pure 64-bit AOSP 14 (`x86_64`) System Image:**
   - Provision under `%LOCALAPPDATA%\FFLauncher\runtimes\android-14-x86_64\x86_64\`:
     - Required files: `kernel-ranchu`, `ramdisk.img`, `system.img`, `vendor.img`, `source.properties` (`AndroidVersion.ApiLevel=34`, `SystemImage.Abi=x86_64`).
   - Source options:
     - Build reproducibly from AOSP (`android-14.0.0_r50`) using [`android/build-scripts/build-aosp-x86_64.sh`](./android/build-scripts/build-aosp-x86_64.sh), OR
     - Install an authorized Android 14 (`API 34`, `x86_64`, non-GMS default tag) system image and verify archive SHA-256 checksums before unpacking.
   - Do not download or execute unverified binaries from untrusted mirrors.

---

## Build Instructions (Developers)

Prerequisites: **Bun** (`>= 1.3`), **Rust toolchain** (`x86_64-pc-windows-gnu` with `w64devkit` MinGW linker or `x86_64-pc-windows-msvc` + VS C++ Build Tools + Windows 11 SDK), **WiX / NSIS** (handled by Tauri bundler).

```powershell
# Type-check & build React frontend
bun run typecheck
bun run build

# Format, lint, and run Rust unit tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --offline
cargo test --workspace --offline

# Build release binary + MSI & NSIS Windows installers
bun run tauri:build
```

*Note for Windows Application Control environments:* If `rustup` proxy shims under `%USERPROFILE%\.cargo\bin` are blocked (`os error 4551`), prepend the installed toolchain `bin\` directory (e.g. `...\stable-x86_64-pc-windows-gnu\bin`) and MinGW linker directory directly to `PATH` and invoke `cargo.exe` directly.

---

## Known Limitations & Compatibility Boundaries

- **Free Fire (`com.dts.freefireth`) & Free Fire MAX (`com.dts.freefiremax`):** Compatibility is **not established** on the current runtime configuration:
  - **Unsupported Architecture:** Current AOSP 14 guest exposes `x86_64` ABI only, whereas Free Fire packages distribute ARM (`armeabi-v7a` / `arm64-v8a`) native libraries.
  - **Missing Dependencies:** Pure AOSP `sdk_phone64_x86_64` reports `ro.dalvik.vm.native.bridge=0` (no proprietary ARM translation) and includes zero Google Mobile Services (`GMS`) or Play Integrity.
  - **Untested Compatibility:** Actual in-game stability/input behavior inside FF Runtime is untested due to the missing ABI/GMS prerequisites; FF Launcher never injects code or bypasses anti-cheat, DRM, or Google licensing.
  - **Confirmed APK Guardrail:** Inspecting or staging ARM-only bundles honestly blocks incompatible installation with clear warnings.
- **Authenticode Code Signing:** Phase 09 RC executables and installers are currently **`NotSigned`** (zero signing certificate attached); Windows SmartScreen may warn until signed with a legitimate certificate per [PHASE-09-PENDING-CHECKS.md](./PHASE-09-PENDING-CHECKS.md).
- **Sensor Availability:** Standard non-admin Windows hosts do not reliably expose CPU die temperature or per-process GPU%/VRAM utilization without elevated or vendor-specific drivers; FF Launcher reports these values honestly as **Unavailable**.
- **Hardware Graphics Portability:** Hardware `gfxstream` requires WHPX and host GPU Vulkan/OpenGL ES translation support; unsupported drivers fail explicitly rather than silently switching to software CPU emulation.

---

## Security Notes

- Local data stays offline under `%LOCALAPPDATA%\FFLauncher\`; database queries use strict SQLite parameterized bindings.
- Child processes (`emulator.exe`, `qemu-system-x86_64`, `qemu-img.exe`, `adb.exe`) run via direct argument arrays without shell command interpolation.
- Imported `.apk` / `.apks` / `.xapk` packages enforce streaming ZIP/Zip64 bounds, path-traversal checks, signature checks, SHA-256 digests, and mandatory user confirmation prior to installation.
- Optional cloud tokens are protected using Windows **DPAPI** (`CryptProtectData`); credentials are never saved in plaintext.

---

## Troubleshooting

- **`START` disabled or reports missing runtime image:** Verify `%LOCALAPPDATA%\FFLauncher\runtimes\android-14-x86_64\x86_64` contains `kernel-ranchu`, `ramdisk.img`, `system.img`, and `vendor.img`, and `emulator.exe` is on `PATH`.
- **WHPX initialization error:** Ensure **Windows Hypervisor Platform** and CPU virtualization (BIOS `SVM` / `VT-x`) are enabled.
- **ADB `offline` or missing:** Wait for the 7-stage boot pipeline to reach stage 7 (`Android Boot` takes ~22–38s depending on cold cache), or click **Recover Runtime** if QEMU exits unexpectedly.

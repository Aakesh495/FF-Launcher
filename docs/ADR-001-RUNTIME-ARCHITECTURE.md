# ADR-001: FF Android Runtime, Virtualization, and Platform Feasibility

- **Status:** Accepted for Phase 1 Foundation (Pending Phase 4 PoC Verification)
- **Date:** 2026-12-10
- **Phase:** Phase 0 — Technical Research and Feasibility

## 1. Context

FF Launcher requires its own Windows-native Android gaming runtime rather than wrapping BlueStacks or LDPlayer. Before committing engineering effort to a full VM engine, Phase 0 evaluates AOSP, QEMU, Windows virtualization APIs, x86-64/ARM execution, graphics acceleration, input/audio, networking, open-source licensing, proprietary Android dependencies, and hardware requirements.

## 2. Environment Evidence Collected (Dev Machine)

Inspected on the developer target machine (`D:\Aakesh\H-Launcher`):
- **OS:** Windows Build `26300` (`Windows 10/11 Home Single Language 26H2` reported by NT CurrentVersion registry key)
- **CPU:** `AMD64 Family 25 Model 80 Stepping 0, AuthenticAMD` (AMD Ryzen 7 5825U, 16 logical processors)
- **Toolchains Verified:** `git 2.56.1.windows.2`, `bun 1.4.2`, `node v26.13.1`, `python 3.11.9`, `rustup` + `rustc 1.100.1` + `cargo 1.100.1` (`stable-x86_64-pc-windows-gnu` with bundled `x86_64-w64-mingw32-gcc` / `ld` / `dlltool`, plus `stable-x86_64-pc-windows-msvc`), WebView2 Runtime present.
- **Virtualization Constraints Observed:**
  - `Get-WindowsOptionalFeature -Online -FeatureName HypervisorPlatform` requires elevation to query/enable.
  - Because the host OS edition is **Home Single Language**, full **Hyper-V** management/HCS desktop features are not universally available to Home users, whereas **Windows Hypervisor Platform (WHPX)** is supported across Windows 10/11 Home, Pro, and Enterprise.
  - QEMU, Android SDK (`adb`), and MSVC Build Tools are not preinstalled on the host machine and must be accounted for in build tooling and Phase 4 runtime packaging.

## 3. Technical Evaluation

### 3.1 AOSP Build Requirements
- **Finding:** Building AOSP (Android 13/14/15 `x86_64` system, vendor, and kernel images) requires a Linux x86_64 build host (Ubuntu 22.04/24.04), 64 GB RAM recommended for Soong/Ninja builds, and ~300–400 GB disk space. Windows cannot natively build AOSP directly.
- **Decision:** Keep AOSP image build scripts (`android/`) targeting Linux build hosts / CI containers and consume versioned, checksum-verified prebuilt FF Android runtime artifacts on Windows.

### 3.2 QEMU & Windows Virtualization APIs (WHPX vs Hyper-V vs TCG)
- **Full Hyper-V / HCS:** Unavailable on Windows Home editions; eliminated as the primary consumer requirement.
- **WHPX (`WinHvPlatform.dll`):** Supported on Windows 10/11 Home and Pro; allows user-mode VMMs like QEMU (`-accel whpx`) to run x86-64 guest code natively via AMD-V/Intel VT-x + SLAT without requiring ring-0 custom kernel drivers.
- **QEMU TCG (Software Emulation):** No hardware virtualization required, but orders of magnitude too slow for 3D Android gaming. Suitable only as a diagnostic/failure indicator or extreme emergency fallback—not for gaming claims.
- **Decision:** Target **out-of-process QEMU + WHPX** as the Phase 4 PoC virtualization backend behind an abstract Rust `RuntimeBackend` trait (`ff-runtime-api`), so a future native WHPX/crosvm-style VMM or alternative backend can be swapped without touching the desktop UI or core launcher crates.

### 3.3 Android x86-64 vs ARM Compatibility & Translation
- **Finding:** AOSP supports `x86_64` natively (Goldfish/Ranchu and Cuttlefish targets), delivering near-native CPU execution under WHPX. However, most commercial mobile games (including Free Fire) ship ARM (`arm64-v8a` / `armeabi-v7a`) native `.so` libraries and may omit `x86_64` ABIs.
- **Translation Options:** Android's `NativeBridge` framework is Apache-2.0, but the actual fast ARM-to-x86_64 translators (`libndk_translation` from Google/ARC++ and `libhoudini` from Intel) are **proprietary closed-source binaries**. Furthermore, anti-cheat and obfuscated games frequently reject or malfunction under binary translation or virtualized environments.
- **Decision:**
  1. Phase 4 PoC validates pure `x86_64` AOSP booting, display, input, networking, audio, and `x86_64`/Java APK execution.
  2. APK Manager (`ff-apk-manager`) must inspect APK ABIs (`armeabi-v7a`, `arm64-v8a`, `x86`, `x86_64`) and honestly classify ARM-only APKs as incompatible unless an authorized translation layer is present and verified.
  3. Do **not** bundle proprietary `libndk_translation` or `libhoudini` binaries without explicit licensing rights, and do **not** claim Free Fire compatibility until tested end-to-end on the actual runtime in Phase 8.

### 3.4 Graphics Acceleration (gfxstream, ANGLE, VirGL, SwiftShader)
- **SwiftShader (CPU Vulkan/GLES):** Apache-2.0, high correctness for boot/CI/fallback diagnostics, insufficient throughput for 3D gaming.
- **VirGL (`virglrenderer`):** MIT-licensed, mature on Linux/Mesa, weaker Windows host driver ecosystem.
- **gfxstream + ANGLE:** Used by AOSP Cuttlefish and Android Emulator; streams guest GLES/Vulkan over `virtio-gpu` / pipe to Windows host where **ANGLE** (BSD-3-Clause) translates GLES to Direct3D 11/12 or Vulkan, and guest Vulkan passes through to the Windows GPU ICD (AMD Radeon / NVIDIA / Intel).
- **Decision:** Architect `RuntimeConfig.graphics_backend` around `Auto`, `Vulkan` / `Direct3D11 (ANGLE)` via `virtio-gpu` + `gfxstream` as the primary target, with `SwiftShader` retained strictly as a diagnostic/fallback option.

### 3.5 Input, Audio, and Networking
- **Input:** `virtio-input` (keyboard + mouse/multi-touch tablet) plus a Windows-side keymapping layer in Rust that translates game bindings to virtual touch/pointer events without touching game files.
- **Audio:** `virtio-snd` or QEMU `wasapi`/`dsound` host audio backend.
- **Networking:** QEMU user-mode SLIRP (`-netdev user`) with explicit localhost port forwarding (`127.0.0.1:<ephemeral_port>` -> guest ADB/agent control port). Requires zero administrator privileges and no third-party TAP/bridge kernel driver.

### 3.6 Open-Source Licensing & Proprietary Dependencies
| Component | License | Integration Boundary |
|---|---|---|
| Tauri 2, Tokio, Serde, Tracing | MIT / Apache-2.0 | Linked in Rust desktop/core crates |
| React, TypeScript, Vite, Tailwind | MIT | Frontend bundle |
| SQLite | Public Domain | Local state database |
| AOSP (User-space) | Apache-2.0 | Separate runtime image artifact |
| Linux Kernel (Guest) | GPLv2 | Separate guest kernel binary with source compliance |
| QEMU | GPLv2 | **Strict out-of-process execution** via CLI/QMP; never linked into Rust libraries |
| ANGLE | BSD-3-Clause | Host graphics translation library |
| GMS / Play Store / Widevine / `libndk_translation` / `libhoudini` | Proprietary | **Excluded** unless explicitly authorized; never claimed as certified |

### 3.7 Hardware Requirements (Preliminary Estimates — Pending Phase 4 & 9 Benchmarks)
These figures are engineering estimates and **must not** be presented as verified benchmarks until Phase 4 and Phase 9 measurements run on real hardware:
- **Minimum Viable (Basic x86-64 apps / Potato preset):** x86-64 CPU with AMD-V/VT-x + SLAT, WHPX supported, 8 GB host RAM (2–3 GB VM allocation), SSD, D3D11/Vulkan 1.1 GPU, Windows 10/11 x64.
- **Recommended (3D Gaming / Balanced-Performance preset):** 4+ physical cores (8+ threads, e.g., Ryzen 7 5825U baseline), 16 GB host RAM (4–6 GB VM allocation), SSD/NVMe, Vulkan 1.2+ / D3D11 GPU.

## 4. Risks & Mitigation Gates
1. **Windows App Control / MinGW Toolchain on Dev Machine:** Direct `.cargo\bin\rustc.exe` / `cargo.exe` proxy calls triggered `os error 4551` in this environment, while `rustup run stable-x86_64-pc-windows-gnu` with portable `w64devkit` (`as`, `dlltool`, `windres`) succeeded cleanly.
2. **WHPX Feature Enablement:** Confirmed operational locally (`WHvGetCapability(HypervisorPresent) = 1`) and QEMU 10.2.0 `-accel whpx` creates partitions without elevation.
3. **Phase 4 Empirical WHPX CPU & 32-bit Compat Findings (AMD Ryzen 7 5825U):**
   - `-cpu max` fails immediately with `WHPX: Unexpected VP exit code 4`. `-cpu qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt` boots cleanly.
   - Dual-ABI `zygote64_32` (`android-x86_64-9.0-r2.iso`) hits `SIGSEGV (SI_KERNEL)` in 32-bit `app_process32` (`__kernel_vsyscall` and `__libc_int0x80` even with `vdso32=0`), whereas 64-bit `zygote64` and `system_server` run cleanly. **Architectural Action:** Custom FF AOSP images for Phase 4/5 should target **pure 64-bit `zygote64` (`x86_64`)** (no 32-bit `zygote_secondary` loop) unless WHPX 32-bit syscall compatibility is resolved.
   - QEMU `-device virtio-vga` without `-display sdl,gl=on` causes `SurfaceFlinger` `SIGSEGV` in `GLExtensions::initWithEGLStrings`; `-display sdl,gl=on -device virtio-vga-gl` and SwiftShader `-vga std` (`nomodeset HWACCEL=0`) avoid this.
4. **Free Fire ARM + Anti-Cheat Compatibility:** Cannot be assumed until Phase 8 real-runtime verification.

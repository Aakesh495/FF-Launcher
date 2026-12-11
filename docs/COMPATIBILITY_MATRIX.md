# FF Launcher — Compatibility Matrix

**Last Updated:** 2026-12-11  
**Policy:** Entries are classified strictly from empirical tests in `D:\Aakesh\H-Launcher`. Any untested configuration is marked **Not Tested**.

---

## 1. Host Environment & Hypervisor Compatibility

| Component | Configuration | Status | Empirical Evidence / Notes |
|---|---|---|---|
| **Developer Baseline Host** | Windows Build `26300` (26H2 Home Single Language x64), AMD Ryzen 7 5825U (8C/16T), 16 GB RAM, AMD Radeon Graphics, SSD | **Verified (Primary Dev Target)** | `WHvGetCapability(HypervisorPresent) = 1`, `EnumDisplayDevicesW` probes AMD Radeon Graphics, QEMU WHPX runs without admin elevation. |
| **QEMU WHPX (`-machine q35,accel=whpx,kernel-irqchip=off`)** | `-cpu qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt` | **Verified (QMP + Kernel + Zygote64)** | Boots Android 14 `kernel-ranchu` `6.1.23` (`qmpReadySec=0.612s`, `consoleShellSec=8.305s`), 12+ APEXes, `keystore2`, `netd`, `adbd`, `zygote64`. |
| **QEMU WHPX `-cpu max`** | AMD Ryzen 7 5825U WHPX | **Incompatible (Fails)** | Fails immediately at launch with `WHPX: Unexpected VP exit code 4`. |
| **Dual-ABI 32-bit Zygote (`zygote64_32`)** | `android-x86_64-9.0-r2.iso` under `-accel whpx` | **Incompatible (Fails)** | `app_process32` hits `SIGSEGV (SI_KERNEL)` at `__kernel_vsyscall`/`__libc_int0x80`. Pure 64-bit `zygote64` required. |
| **QEMU TCG (`-accel tcg`)** | Software emulation fallback | **Diagnostic Only (Non-Gaming)** | Exceeds thermal/latency budgets for gaming; prohibited from silent fallback under WHPX gaming runs. |
| **Windows App Control / Unsigned `.exe`** | `PowerShell Start-Process target/release/ff-launcher-desktop.exe` | **Blocked on Dev Host Policy** | `Start-Process` raised App Control error; direct `CreateProcessW` succeeded in tests. Production release requires Authenticode signing (Phase 09). |

---

## 2. Android Image & Graphics Backend Matrix

| Target / Backend | ABI / Zygote | Graphics HAL | Status Under Upstream QEMU 10.2.0 WHPX | Notes |
|---|---|---|---|---|
| **AOSP 14 Stock SDK (`sdk_phone64_x86_64`) via WHPX `gfxstream` (`emulator.exe -accel on -gpu host`)** | Pure `x86_64` (`ro.zygote=zygote64`, zero GMS) | `gfxstream` -> Physical `AMD Radeon (TM) Graphics` (GLES `3.1`, Vulkan `1.3.260` `VkEmulation`) | **Verified (Boots `sys.boot_completed=1` in 22.75–29.23 s)** | Full boot, QMP, ADB (`device`), live APK install/launch (`pid=1952`)/uninstall, `userdata` persistence across restarts & forced crash recovery pass (`phase01_full_whpx_boot_apk_and_3cycle_recovery`). |
| **AOSP 14 Stock SDK (`sdk_phone64_x86_64`) via `-gpu auto` / `-gpu angle_indirect`** | Pure `x86_64` | `lavapipe` + `Google SwiftShader 4.0.0.1` (software) | **Avoided Silent Fallback** | Empirically detected `-gpu auto` & invalid `-gpu angle_indirect` falling back to SwiftShader; `ff-vm-manager` enforces `-gpu host` for hardware acceleration. |
| **AOSP 14 Stock SDK via Upstream QEMU `10.2.0` (`-machine q35,accel=whpx`)** | Pure `x86_64` (`ro.zygote=zygote64`) | `composer3-service.ranchu`, `vulkan.ranchu.so` | **Partial Boot / Graphics Blocked** | Kernel, `/data` FBE, `adbd`, and `zygote64` pass; `SurfaceFlinger` aborts on `no suitable EGLConfig found` due to missing `goldfish_pipe` host renderer. |
| **Custom AOSP 14 (`ff_x86_64_only`)** | Pure `x86_64` (`ro.zygote=zygote64`, `TARGET_2ND_ARCH` omitted) | `virtio-gpu` + `drm_hwcomposer`/`minigbm` / SwiftShader or `gfxstream` (target) | **Not Tested (Build Host Prerequisite)** | CI spec ready ([build-aosp-x86_64.yml](../.github/workflows/build-aosp-x86_64.yml)); requires `>= 64 GB RAM`, `>= 350 GB SSD` Ubuntu 22.04/24.04 x64 build host. |
| **VirGL / ANGLE / Vulkan Passthrough** | `x86_64` | Virtio-GPU VirGL / ANGLE D3D11 / Vulkan ICD | **Not Verified End-to-End** | Evaluated in ADR-001; QEMU Windows display (`sdl`/`gtk`, `virtio-vga-gl`, `gfxstream`) requires active Phase 01 validation against non-goldfish guest HALs. |
| **Android 9 (`android-x86_64-9.0-r2.iso`)** | Dual-ABI (`x86_64` + `x86`) | `virtio-vga-gl` / SwiftShader `-vga std` | **Deprecated for WHPX** | Boots `sys.boot_completed=1` only under slow TCG; 32-bit `zygote` crashes under WHPX; GMS `PackageManager` verifier stalled `pm commit`. |

---

## 3. Application, Store, APK & Game Compatibility

| Item | Package / Format | Required ABI / Dependencies | Status | Honest Assessment |
|---|---|---|---|---|
| **Harmless PoC Test App** | `tests/fixtures/ff-poc-test.apk` (`com.fflauncher.poctest`) | Pure Java/universal DEX (`standard_apk`, v1 signed) | **Verified End-to-End (WHPX Android 14)** | Inspected via `ff-apk-manager`, installed with confirmation gate, launched (`pid=1952`), persisted across clean restarts + forced crash recovery, and cleanly uninstalled. |
| **Split APK Bundles** | `.apks` / `.xapk` | Multi-APK session commit (`install-create`) | **Not Implemented Yet (Phase 04)** | Rejected explicitly by `ff-apk-manager::inspect_apk` (`Validation` error) until Phase 04 adds split-package parser & multi-APK `adb install-multiple`. |
| **Free Fire** | `com.dts.freefireth` | `armeabi-v7a` / `arm64-v8a` ARM native `.so` + anti-cheat / Play dependencies | **Not Tested (ARM-Only Risk)** | Requires verified ARM-to-x86_64 `NativeBridge` translation (`libndk_translation`/`libhoudini` licensing audit) and real-runtime anti-cheat compatibility testing in Phase 04/06. **Do not assume compatibility.** |
| **Free Fire MAX** | `com.dts.freefiremax` | `armeabi-v7a` / `arm64-v8a` + high-res assets | **Not Tested (ARM-Only Risk)** | Same ARM-translation and licensing/anti-cheat requirements as Free Fire; unverified until Phase 04 runtime execution. |
| **Google Play / GMS** | Play Store (`com.android.vending`) | Certified GMS license & CTS | **Excluded / Uncertified** | Proprietary Google binaries cannot be distributed without authorization; honest alternative is user-imported APKs and authorized store entries. |

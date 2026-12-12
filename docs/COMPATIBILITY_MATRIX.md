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
| **Harmless PoC Test App** | `tests/fixtures/ff-poc-test.apk` (`com.fflauncher.poctest`) | Pure Java/universal DEX (`standard_apk`, v1 signed) | **Verified End-to-End (WHPX Android 14)** | Remediated `scripts/build_test_apk.py` DEX `map_list` ascending offset ordering; installs, launches cleanly with sustained PID (`2057`), persists across `reboot -p` + forced crash recovery, and cleanly uninstalls (`111.75 s` 4-cycle E2E). |
| **Verified Open-Source Store App (F-Droid)** | `org.fdroid.fdroid` (HTTPS `f-droid.org/F-Droid.apk`) | Multi-ABI SDK-compiled DEX (`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64`) | **Verified End-to-End (WHPX Android 14)** | Downloaded & SHA-256 verified (`12,774,751` bytes), streamed install succeeded, launched cleanly and stayed running (`pid=2145` after 3s), persisted across `reboot -p` (`21.98 s`), and uninstalled cleanly. |
| **Split APK & XAPK + OBB Bundles** | `.apks` / `.xapk` (`tests/fixtures/ff-poc-split.xapk`) | Streaming safe parser + `adb install-multiple -r` + `/sdcard/Android/obb/<pkg>/` | **Verified End-to-End (WHPX Android 14)** | Safe ZIP/Zip64 CD inspection, split signature/package consistency checks, traversal/zip-bomb guards, atomic `install-multiple` + OBB push, sustained launch (`pid=2070`), clean uninstall (`phase04_split_xapk_obb_and_arm_block_e2e`), plus honest ARM64 block (`ff-poc-arm-blocked.xapk`). |
| **Free Fire** | `com.dts.freefireth` | `arm64-v8a` / `armeabi-v7a` ARM native `.so` + anti-cheat / Play Integrity | **Documented Limitation (Unsupported Architecture, Missing Dependencies & Untested)** | **Unsupported architecture:** `arm64-v8a`/`armeabi-v7a` vs `x86_64`-only guest (`ro.product.cpu.abilist=x86_64`). **Missing dependencies:** `ro.dalvik.vm.native.bridge=0`, zero GMS/Play Integrity. **Confirmed guardrail:** ARM-only bundles are rejected upfront by APK inspection. **Untested:** Live gameplay execution without authorized ARM translation & GMS. Never bypass anti-cheat/DRM. |
| **Free Fire MAX** | `com.dts.freefiremax` | `arm64-v8a` / `armeabi-v7a` + high-res assets | **Documented Limitation (Unsupported Architecture, Missing Dependencies & Untested)** | Same unsupported architecture, missing dependencies, and untested gameplay constraints on FF Runtime; publisher officially supports PC play via Google Play Games for PC. |
| **Google Play / GMS** | Play Store (`com.android.vending`) | Certified MADA license, physical hardware CDD & CTS | **Blocked / Excluded (Legal & CTS)** | Zero GMS packages installed on `sdk_phone64_x86_64`. Extracting Android Studio GMS images or distributing proprietary Google APKs violates MADA/SDK licensing. Honest alternative: user-imported bundles & authorized FF Store. |

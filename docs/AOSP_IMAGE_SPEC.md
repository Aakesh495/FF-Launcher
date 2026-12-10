# FF Launcher — Pure 64-bit AOSP `x86_64` Runtime Image Specification (Task 3)

## 1. Why Pure 64-bit (`ro.zygote=zygote64`) Is Required
During Phase 4 hardware verification on Windows 11 x64 (`AMD Ryzen 7 5825U`) with `QEMU 10.2.0 -accel whpx`:
- Dual-ABI `android-x86_64-9.0-r2.iso` (`ro.zygote=zygote64_32`) crashed repeatedly in 32-bit `app_process32` (`zygote`) via `SIGSEGV (SI_KERNEL)` at `[vdso] __kernel_vsyscall` and `__libc_int0x80` (even with `vdso32=0`).
- Under QEMU `-accel tcg`, 32-bit `zygote` did not crash, confirming the fault is specific to 32-bit syscall compatibility under Windows WHPX.
- `zygote64`, `surfaceflinger`, and `system_server` (64-bit `x86_64`) executed cleanly under WHPX when using `-cpu qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt`.

## 2. Target Image Configuration
- **AOSP Branch:** `android-14.0.0_rXX` / `aosp-android14-release`
- **Primary Target:** `aosp_cf_x86_64_only_phone-ap2a-userdebug` (or custom product `ff_x86_64_only` inheriting `aosp_x86_64_only` / `build/target/product/core_64_bit_only.mk`)
- **Required Properties (`device.mk` / `BoardConfig.mk`):**
  - `TARGET_ARCH := x86_64`
  - `TARGET_ARCH_VARIANT := x86_64`
  - `TARGET_2ND_ARCH :=` *(explicitly omitted — zero 32-bit ABI binaries or `app_process32`)*
  - `ro.zygote=zygote64`
  - `ro.product.cpu.abilist=x86_64`
  - `ro.product.cpu.abilist64=x86_64`
  - `ro.product.cpu.abilist32=` *(empty)*
- **Kernel & Graphics Stack:**
  - Upstream-compatible Linux GKI `x86_64` kernel with `virtio-blk`, `virtio-net`, `virtio-gpu` (`DRM_VIRTIO_GPU`), `virtio-input`, `CONFIG_ANDROID_BINDERFS=y`.
  - Userspace `gfxstream` / `mesa` + host `ANGLE` (`Direct3D 11` / `Vulkan`), with `SwiftShader` fallback for diagnostics.
  - `adbd` enabled over TCP port `5555` (`service.adb.tcp.port=5555`) with automated SLIRP `10.0.2.15` DHCP/network init.

## 3. Reproducibility & Licensing
- **Build Host Requirements:** Ubuntu 22.04/24.04 x86_64, >= 64 GB RAM, >= 350 GB free SSD, `repo` + AOSP build dependencies. (Cannot be compiled directly on this 16 GB Windows 11 host.)
- **Reproducibility:** Built by [build-aosp-x86_64.sh](../android/build-scripts/build-aosp-x86_64.sh), emitting a SHA-256 verified `runtime-manifest.json` matching [runtime-manifest.schema.json](../shared/schemas/runtime-manifest.schema.json).
- **Licensing:**
  - AOSP userspace: **Apache-2.0**
  - Linux guest kernel: **GPLv2** (distributed with corresponding source offer)
  - Proprietary GMS / Play Store / `libndk_translation` / `libhoudini`: **Excluded**

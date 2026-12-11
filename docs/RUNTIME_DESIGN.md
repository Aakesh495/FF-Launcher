# FF Launcher — Runtime Design

## Runtime Trait & Decoupling (`ff-runtime-api`)
- `RuntimeBackend` trait abstracts lifecycle, overview, and configuration (`VmResourceSpec`, `GraphicsBackend`, `RuntimeLifecycleState`) so Tauri UI and desktop crates never issue raw QEMU or Windows hypervisor calls.

## Phase 4 Concrete Supervisor (`ff-vm-manager` + `ff-android-manager`)
- **Hypervisor Backend:** Out-of-process `qemu-system-x86_64.exe` (10.2.0) with `-machine q35,accel=whpx,kernel-irqchip=off -cpu qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt` (x86-64-v2 feature flags required by Android 14 ART/bionic; never silently falls back to TCG).
- **Direct Kernel & Multi-Drive Boot Support:** `QemuLaunchConfig` supports optional `kernel_path`, `initrd_path`, `kernel_append`, `serial_port`, and ordered `extra_drives` (`VmDriveSpec` supporting `Raw` read-only `system.img`/`vendor.img` and `Qcow2` persistent `userdata.qcow2`/`metadata.qcow2`), plus `RuntimeManifest::load_and_validate`, `has_provisioned_x86_64_runtime`, and `ensure_persistent_userdata_qcow2`.
- **Control Plane:** QMP over localhost TCP (`127.0.0.1:<ephemeral_port>`) supporting greeting, capabilities negotiation, `query-status`, and graceful `quit` shutdown with bounded timeout + forced fallback termination and `stderr` crash capture (`drain_child_stderr`, `restart()`, `terminate_active_child_for_recovery()`).
- **Pre-Launch Validation & Storage Safety:**
  - `QemuLaunchConfig::validate()` verifies non-empty `qcow2` disks (`QFI\xfb` magic), ISO9660 images (`CD001` primary volume descriptor), and extra raw/qcow2 drives before spawning QEMU.
  - `QemuImgManager` invokes `ff_diagnostics::query_free_disk_mb` (`GetDiskFreeSpaceExW`) via `validate_storage_headroom` / `create_qcow2_checked` before creating `qcow2` overlays or snapshots.
- **Networking & ADB Bridge (`ff-android-manager`):**
  - QEMU SLIRP user-mode networking (`-netdev user,id=net0,hostfwd=tcp:127.0.0.1:<ephemeral_port>-:5555`) with guest-side `eth0`/`wifi_eth` `10.0.2.15/24` via `10.0.2.2`, ARP warm-up ping, `ip rule add pref 100 lookup main` (`100: from all lookup main`), and `iptables -w` chain flush so `netd` fwmark rules do not drop forwarded host ADB packets.
  - `AdbBridge` provides `connect`, `disconnect`, `reconnect`, `device_state`, `getprop`, `list_packages`, user-confirmed `install_apk`, `launch_package`, and `uninstall_package`.
- **Pure 64-bit WHPX `gfxstream` Runtime (Phase 01 Complete — 2026-12-11):**
  - `GfxstreamLaunchConfig` + `QemuWhpxSupervisor::start_gfxstream` / `restart_gfxstream` supervise the out-of-process AOSP QEMU WHPX engine (`emulator.exe` v37.4.3.0, `-accel on`, `-gpu host`, `-qemu -qmp tcp:...`) against the pure 64-bit `sdk_phone64_x86_64` Android 14 image (`ro.zygote=zygote64`, `ro.product.cpu.abi=x86_64`, zero GMS).
  - **Graphics Evaluation Finding:** Explicit `-gpu host` uses physical GPU `gfxstream` (`AMD Radeon (TM) Graphics`, OpenGL ES 3.1 + Vulkan `1.3.260` `VkEmulation`), whereas `-gpu auto` or `-gpu angle_indirect` silently fall back to `Google SwiftShader` + `Lavapipe`. FF Launcher maps hardware backends exclusively to `-gpu host` (never silent SwiftShader/TCG).
  - **Clean Persistence Shutdown Path:** `QemuWhpxSupervisor::stop()` issues guest `adb shell sync` + `adb shell reboot -p` for Android `emulator-*` instances so `/data` flushes cleanly to `userdata-qemu.img.qcow2` before falling back to QMP `quit` and `taskkill /F /T`. Verified across 3 restarts + forced crash recovery (`phase01_full_whpx_boot_apk_and_3cycle_recovery` passed all 4 cycles: `22.75s`–`29.23s` boot, `ff-poc-test.apk` install/launch `pid=1952`/uninstall, persistent package state).
- **Low-Latency Gaming Controls & Display Profile Pipeline (Phase 05 Complete — 2026-12-11):**
  - `QemuWhpxSupervisor` holds a persistent `TCP_NODELAY` `QmpClient` connection (`send_input_events`) dispatching whitelisted `input-send-event` payloads (`key`, `abs`, `btn`, `rel`) with zero per-key process spawning (`~6.0–6.2 ms` live QMP roundtrip vs `~58 ms` `adb shell` roundtrip).
  - `AdbBridge::apply_display_settings` updates live `wm size`, `wm density`, and `settings put system peak_refresh_rate` cleanly alongside `RuntimeCoordinator` auto-fullscreen from SQLite `control_profiles`.

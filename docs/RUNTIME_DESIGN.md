# FF Launcher — Runtime Design

## Runtime Trait & Decoupling (`ff-runtime-api`)
- `RuntimeBackend` trait abstracts lifecycle, overview, and configuration (`VmResourceSpec`, `GraphicsBackend`, `RuntimeLifecycleState`) so Tauri UI and desktop crates never issue raw QEMU or Windows hypervisor calls.

## Phase 4 Concrete Supervisor (`ff-vm-manager` + `ff-android-manager`)
- **Hypervisor Backend:** Out-of-process `qemu-system-x86_64.exe` (10.2.0) with `-machine q35,accel=whpx,kernel-irqchip=off -cpu qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt`.
- **Control Plane:** QMP over localhost TCP (`127.0.0.1:<ephemeral_port>`) supporting greeting, capabilities negotiation, `query-status`, and graceful `quit` shutdown with bounded timeout + forced fallback termination and `stderr` crash capture (`drain_child_stderr`, `restart()`, `terminate_active_child_for_recovery()`).
- **Pre-Launch Validation & Storage Safety:**
  - `QemuLaunchConfig::validate()` verifies non-empty `qcow2` disks (`QFI\xfb` magic) and ISO9660 images (`CD001` primary volume descriptor) before spawning QEMU.
  - `QemuImgManager` invokes `ff_diagnostics::query_free_disk_mb` (`GetDiskFreeSpaceExW`) via `validate_storage_headroom` / `create_qcow2_checked` before creating `qcow2` overlays or snapshots.
- **Networking & ADB Bridge (`ff-android-manager`):**
  - QEMU SLIRP user-mode networking (`-netdev user,id=net0,hostfwd=tcp:127.0.0.1:<ephemeral_port>-:5555`) requires guest-side `wifi_eth` static/DHCP lease (`10.0.2.15/24` gw `10.0.2.2`), ARP warm-up ping, `ip rule add from all lookup main pref 1`, and `iptables -w` chain flush (`filter`, `mangle`, `nat`) so `netd` fwmark rules do not drop forwarded host ADB packets (`offline` symptom resolved).
  - `AdbBridge` provides `connect`, `disconnect`, `reconnect`, `device_state`, `getprop`, `list_packages`, user-confirmed `install_apk`, `launch_package`, and `uninstall_package`.
- **Graphics & Display:** Host `virtio-vga-gl` (`-display sdl,gl=on`) for GPU-accelerated runs and SwiftShader (`-vga std`) for headless/fallback diagnostics.
- **AOSP Target Image Strategy:** Pure 64-bit (`ro.zygote=zygote64`, `TARGET_2ND_ARCH` omitted) AOSP `x86_64` built reproducibly from [`android/`](../android/) (see [AOSP_IMAGE_SPEC.md](./AOSP_IMAGE_SPEC.md)) because WHPX on AMD Zen 3 (`-accel whpx`) faults on dual-ABI 32-bit `app_process32` (`SIGSEGV` at `__kernel_vsyscall`/`__libc_int0x80`).

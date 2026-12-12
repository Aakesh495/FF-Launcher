# FF Launcher — Performance Standards & Baseline

**Last Updated:** 2026-12-11  
**Baseline Test Hardware:** AMD Ryzen 7 5825U (16 logical threads), 16 GB RAM, Integrated AMD Radeon Graphics, SSD, Windows Build `26300` (26H2), QEMU `10.2.0` (`-accel whpx`), ADB `37.0.3`.

---

## 1. Empirical Phase 00 Baseline Measurements

All figures below were measured directly on `D:\Aakesh\H-Launcher` (`v0.1.0` release binary `target/release/ff-launcher-desktop.exe` and `sdk_phone64_x86_64` API 34 WHPX test instance). No values are fabricated.

| Metric | Measured Baseline Value | Measurement Method / Notes |
|---|---|---|
| **Launcher Cold Startup** | `1,947.5 ms` | Spawn `ff-launcher-desktop.exe` via `CreateProcessW`; poll `MainWindowHandle != 0` at 50 ms intervals. |
| **Launcher Warm Startup** | `1,650.6 ms` | Second launch 1.5 s after process exit (`MainWindowHandle != 0`). |
| **Launcher Idle CPU (5s–10s window)** | `0.0000%` (`281.2 ms` main CPU total) | Delta `TotalProcessorTime` on `ff-launcher-desktop.exe` over 5 s idle window divided by 16 logical threads. |
| **Launcher Main Process Memory (Cold/Warm)** | `41.73 MB` / `41.93 MB` Working Set (`9.20 MB` / `9.23 MB` Private Commit) | `Get-Process` on `ff-launcher-desktop.exe` after 10 s idle. |
| **Launcher + WebView2 Full Process Tree Memory** | `381.75 MB` Working Set (`185.15 MB` Private Commit) across `7` processes | Recursive `Win32_Process` parent-child walk (`1x ff-launcher-desktop.exe` + `6x msedgewebview2.exe`) at 6 s idle. Direct WebView2 manager child CPU `~1,031–1,297 ms` over startup. |
| **Frontend Production Bundle Footprint** | `243.20 kB` entry JS (`75.99 kB` gzip), `36.38 kB` CSS (`6.62 kB` gzip), 8 lazy route chunks (`3.06–8.59 kB` each) | `vite v6.4.6` production build output. |
| **UI Responsiveness** | Zero active polling timers at idle; async IPC (`Promise.all`) | Audited in `App.tsx`, `lib/ipc.ts`. Runtime DOM frame-time & IPC latency probe queued for Phase 02/07. |
| **WHPX QMP Socket Ready Time** | `0.612 s` | Time from `qemu-system-x86_64.exe` spawn (`-smp 4 -m 3072`) to QMP `qmp_capabilities` response. |
| **Android 14 WHPX Early Shell Time** | `8.305 s` (`sys.boot_completed` **Blocked**) | Time to `hvc0 console:/ $` prompt under `kernel-ranchu` `6.1.23`. Full Android framework boot blocked on Ranchu `goldfish_pipe` EGL error. |
| **ADB Connect + State Check Time** | `105.8 ms` | `adb connect 127.0.0.1:<port>` + `adb get-state` (`device`) once guest TCP stack & `adbd` are ready. |
| **WHPX VM Process Footprint (~22s)** | `974.99 MB` Working Set, `3,186.02 MB` Private Commit, `27,984.4 ms` CPU time | `Get-Process` on `qemu-system-x86_64.exe` (`-smp 4 -m 3072`). |

> **Operational Observation on Windows Application Control:** PowerShell `Start-Process` raised `An Application Control policy has blocked this file` against unsigned `ff-launcher-desktop.exe` when tested after host session restart, whereas direct `CreateProcessW` (`subprocess.Popen`) launched cleanly. Code signing in Phase 09 is mandatory for seamless user execution across strict App Control environments.

---

## 2. Phase-by-Phase Performance Budgets & Rules

### 2.1 Desktop Launcher (`Tauri 2` + `React 19` + `Rust`)
- **Zero Idle Polling:** When the Android VM is stopped and FF Launcher is idle, background timers/threads must consume `0` continuous polling work (target `< 0.2%` CPU).
- **Bundle Discipline:** Keep every navigation view code-split (`React.lazy`) and avoid heavy runtime visualization/animation libraries; initial JS payload budget `<= 300 kB` raw / `<= 100 kB` gzip.
- **Virtualized Lists:** Large store catalogues and guest package lists (`> 50` rows) must use pagination or list virtualization to keep DOM node counts bounded.
- **Event-Driven IPC:** VM lifecycle state transitions, boot stage updates, and download progress should push Tauri events (`app.emit`) rather than high-frequency frontend `invoke` polling intervals.
- **SQLite Query Efficiency:**
  - Keep `PRAGMA journal_mode = WAL`, `synchronous = NORMAL`, `foreign_keys = ON`, `busy_timeout = 5000`.
  - Wrap batch updates (such as package list synchronization) in single SQLite transactions rather than per-row commits.
  - Index foreign keys / frequent filter columns as new tables become active in Phases 03–07.

### 2.2 Android Runtime & Host Hardware Protection
- **WHPX Only for Gaming:** QEMU `-accel whpx,kernel-irqchip=off` must never silently fall back to software TCG emulation during user game sessions.
- **Host-Protected Clamping (`crates/ff-performance`):**
  - Never allocate `> 50%` of host logical threads (clamped `1..=8` vCPU).
  - Never allocate RAM that leaves `< 4 GB` or `< 50%` for Windows (minimum floor `1024 MB`).
  - Reject VM creation when free SSD storage drops below required QCOW2 headroom (`ff_diagnostics::query_free_disk_mb`).
- **Four Resource Profiles (Targeted for Phase 07 Migration):**
  - **Low Resource (`Potato`):** `2 vCPU`, `2048 MB RAM`, `1280x720`, `240 DPI`, `30 FPS` cap, reduced UI animations, minimal background telemetry.
  - **Balanced:** `4 vCPU`, `4096 MB RAM` (clamped by host), `1600x900`, `280 DPI`, `60 FPS` cap.
  - **Performance:** Up to `6 vCPU` / `6144 MB RAM` (clamped by host), `1920x1080`, `320 DPI`, `90 FPS` cap where supported.
  - **Custom:** User-defined values within hardware-validated safe bounds.

### 2.3 Graphics & Input Efficiency
- **Zero Unnecessary Frame Copies:** Prefer direct surface / hardware-accelerated composition (`virtio-gpu` + `gfxstream`/ANGLE/Vulkan where verified) and avoid CPU PNG/RGB polling loops over ADB `screencap` for live gameplay display.
- **Event-Driven Input:** Dispatch key/mouse bindings on input events (`keydown`/`keyup`/pointer deltas) with zero busy-wait polling loops.

### 2.4 Adaptive Telemetry Cadence
- **Active View / Game Running:** `1–2 s` sampling (`1500 ms` default).
- **Background Launcher (VM active):** `5–10 s` sampling (`7000 ms` default).
- **Idle / VM Stopped:** Paused (`None`).

---

## 3. Benchmarking Discipline
- Every optimization claim in Phases 01–09 must record hardware spec, Windows build, Android build ID, QEMU version, rendering backend, resolution, workload, exact measurement script/method, and **Before vs After** delta.
- Missing hardware sensors (e.g., per-GPU VRAM/temperature on drivers without standard telemetry) must display `"Unavailable"` honestly. Never invent FPS estimates or fake acceleration flags.

---

## 4. Phase 07 Empirical Telemetry & Clamping Measurements (2026-12-11)

Measured via `phase07_performance_center_telemetry_and_clamping_e2e` on host hardware (HP 15-fc0533AU, AMD Ryzen 7 5825U `16T`, `15,711 MB` RAM, Windows 11 `x64`, `emulator.exe` v37.4.3.0 / QEMU + WHPX + `gfxstream`):

| Metric | Measured Value | Notes |
|---|---|---|
| **Custom Clamp Guard (`32 vCPU / 32768 MB / 90 FPS`)** | `8 vCPU`, `7,855 MB`, `90 FPS` | Reserves >= 2 host threads and safe host Windows RAM headroom |
| **Live Telemetry Snapshot Cost (`Active`, Win32 APIs)** | `192.57 ms` | Zero child-process spawning (`GetSystemTimes` + `Toolhelp32` + `GetProcessTimes`) |
| **Host CPU / RAM During Booted VM** | `38.7%` CPU, `12,201 / 15,711 MB` RAM | Collected cleanly over `1500 ms` active delta window |
| **Launcher Desktop Process Memory (`phase07_performance_e2e`)** | `10.2 MB` Working Set (backend runner process) | Native Win32 `K32GetProcessMemoryInfo` |
| **Android 14 WHPX VM Process Tree (`PID 24404`)** | `31.0%` CPU, `2,665.1 MB` WS, `4,299.0 MB` Commit | Aggregates `emulator` + `qemu-system-x86_64*` children |
| **Power & Non-Admin Sensors** | `AC Power (No OS Power-Saver Throttling)` | `cpuTempCelsius = None`, `gpuUsagePercent = None` (reported honestly as `Unavailable`) |
| **Frontend Lazy Chunk (`PerformanceView`)** | `15.79 kB` (`4.62 kB` gzip) | Zero polling timers instantiated when mode is `Idle` (`Paused`) |

---

## 5. Phase 08 Re-Verification & Async Offload Result (2026-12-12)

- **Main-Thread IPC Offloading (`apps/desktop/src-tauri/src/commands.rs`):** Converted 13 ADB, APK inspection, Win32 telemetry, and shutdown commands (`install_downloaded_apk`, `inspect_apk_file`, `install_local_package`, `upsert_control_profile`, `set_active_control_profile`, `apply_runtime_display_settings`, `sync_and_list_my_games`, `launch_installed_game`, `stop_running_game`, `uninstall_installed_game`, `get_hardware_assessment`, `get_live_telemetry`, `shutdown_runtime`) from synchronous handlers to `async fn` + `tokio::task::spawn_blocking`, keeping zero synchronous subprocess/Win32 stalls on Tauri's main UI event loop.
- **Re-Verified 4-Profile + Live WHPX Telemetry Run (`phase07_performance_center_telemetry_and_clamping_e2e`):** `41.03 s` total (`38.24 s` inner timer); `Potato`, `Balanced`, `Performance`, and clamped `Custom` (`8 vCPU / 7,855 MB / 90 FPS`) verified; live snapshot `237.04 ms`, Host `62.0%` CPU / `13,158 / 15,711 MB` RAM, Runner WS `9.7 MB`, WHPX VM (`PID 9996`) `32.7%` CPU, `2,528.5 MB` WS, `4,316.7 MB` Commit.

---

## 6. Phase 09 Release Candidate Before/After Benchmarks (2026-12-12)

Measured on primary Windows 11 x64 host (AMD Ryzen 7 5825U, 16 GB RAM, AMD Radeon Graphics) comparing **Phase 00 Baseline (`ff-launcher-desktop.exe`)** against **Phase 09 RC (`0.1.0`, `ff-launcher-desktop.exe`)**:

| Benchmark | Phase 00 Baseline | Phase 09 RC Measured | Notes |
|---|---|---|---|
| **Desktop Cold Window Open** | `1,947.5 ms` (`MainWindowHandle`) | **`150.7 ms`** (visible `FF Launcher` HWND) | Release build lazy-loads secondary views; non-blocking startup (`exit 0`) |
| **Desktop Warm Window Open** | `1,650.6 ms` (`MainWindowHandle`) | **`63.1 ms`** (visible `FF Launcher` HWND) | WebView2 runtime warm cache active |
| **Full Process Tree Idle Memory (`7` procs)** | `381.75 MB` WS (`185.15 MB` Priv) | **`374.95 MB` WS** (cold) / `379.23 MB` WS (warm) | Main Rust process: `42.62 MB` WS / `10.20 MB` Private Commit |
| **Main Process CPU During 5s Open/Idle** | `0.000%` (later settled) | `1.875%`–`2.812%` (first 5s startup+async fetch window) | Drops to zero timers when Runtime Center / Performance view idle |
| **AOSP 14 WHPX Cold Boot (`sys.boot_completed=1`)** | Early boot only (`8.305 s`, blocked before completion) | **`23.95 s`** (Cycle 1) / **`27.00–31.16 s`** (restarts) | Hardware `gfxstream` AMD Radeon ES 3.1 + Vulkan 1.3 (`phase01_runtime_e2e`) |
| **ADB Connect & Live Control QMP Dispatch** | `105.8 ms` ADB (`adb.exe` spawn per key unmeasured) | `5.37–6.24 ms` QMP (`TCP_NODELAY`) | `phase05_controls_e2e` verified live resolution + DPI + fullscreen |
| **Batched Guest PM Sync (`adb pm + ps + dumpsys`)** | Not implemented | **`1,609 ms`** (`phase06_my_games_e2e`) | Single batched ADB invocation + single SQLite transaction |
| **Win32 Live Telemetry Snapshot** | Not implemented | **`224.92 ms`** (`phase07_performance_e2e`) | Zero child spawns; WHPX VM tree `2,552.0 MB` WS / `4,376.6 MB` Commit |

# FF Launcher — Project Status

**Last Updated:** 2026-12-10  
**Current Phase:** Phase 1 — Greenfield Foundation (Core & Frontend Verified; Native Tauri Binary Compilation Blocked on Host C++ Linker/Binutils)

## Completed Milestones

- **Phase 0 — Technical Research & Feasibility (Completed)**
  - Evaluated AOSP build constraints, QEMU, Windows Hypervisor Platform (WHPX), Windows Home edition Hyper-V limits, Android `x86_64` vs ARM translation (`libndk_translation` / `libhoudini`), `gfxstream` + ANGLE vs VirGL/SwiftShader, SLIRP networking, open-source vs proprietary licensing, and hardware tier estimates.
  - Documented Architecture Decision Record in [docs/ADR-001-RUNTIME-ARCHITECTURE.md](./docs/ADR-001-RUNTIME-ARCHITECTURE.md).
  - Created core specification documents in `docs/`.

## In-Progress Tasks (Phase 1 — Greenfield Foundation)

- [x] Monorepo initialized in `D:\Aakesh\H-Launcher` with Git, Bun workspace (`package.json`), and Cargo workspace (`Cargo.toml`).
- [x] Shared TypeScript IPC contracts (`shared/contracts/ipc.ts`) and runtime manifest JSON schema (`shared/schemas/runtime-manifest.schema.json`).
- [x] Rust core crates implemented and unit-tested (`ff-core`, `ff-runtime-api`, `ff-diagnostics`).
- [x] React 19 + TypeScript + Tailwind CSS v4 + Vite frontend shell (`apps/desktop/src/`) built and type-checked with all 8 navigation sections and honest Phase 1 labeling.
- [x] Tauri 2 host crate (`apps/desktop/src-tauri/`) authored with least-privilege capabilities, CSP, generated icons, and IPC handlers (`get_app_bootstrap`, `get_host_diagnostics`, `get_runtime_overview`, `get_roadmap_status`).
- [ ] **Blocked:** Compiling & launching the native Windows Tauri 2 `.exe` (`ff-launcher-desktop`) on this machine.

## Blockers

1. **Missing Windows Native Build Toolchain for Tauri Host Binary (`apps/desktop/src-tauri`):**
   - `stable-x86_64-pc-windows-msvc` fails because Visual Studio / MSVC Build Tools (`link.exe` + Windows SDK) are not installed.
   - `stable-x86_64-pc-windows-gnu` fails when compiling `tauri` transitive crates (`windows-sys`, `parking_lot_core`) that use `#[link(kind = "raw-dylib")]`, because Rust's `self-contained\dlltool.exe` requires GNU `as.exe` (full MinGW-w64 / MSYS2 UCRT64 / `w64devkit`), which is not installed.
   - **Resolution needed from developer:** Install either **Visual Studio Build Tools (Desktop development with C++ + Windows 11 SDK)** *(recommended for Tauri 2 on Windows)* OR **MSYS2 / w64devkit MinGW-w64** (`dlltool.exe`, `as.exe`, `windres.exe` on `PATH`), then run `cargo tauri build` / `cargo tauri dev`.
2. **Windows Application Control Policy on `.cargo\bin` Shims:**
   - Direct execution of `rustc` / `cargo` via `C:\Users\aakes\.cargo\bin\` returns `os error 4551`. Running via `rustup run <toolchain> cargo ...` works cleanly.

## Known Limitations

- Frontend views for `FF Store`, `My Games`, `Downloads`, `Performance`, `Settings`, and `Account` are Phase 1 navigation shells clearly labeled with their scheduled phases; no fake live metrics or mock VM execution are fabricated.
- `ff-diagnostics` checks `WinHvPlatform.dll` presence and Win32 `GlobalMemoryStatusEx` RAM + CPU cores; active WHPX partition probing, GPU model/VRAM detection, QEMU binary detection, and AOSP image booting are deferred to Phase 4 / Phase 9.

## Next Actions

1. Developer installs **Visual Studio C++ Build Tools + Windows 11 SDK** (or full MinGW-w64) and verifies `apps/desktop/src-tauri` builds and launches the native Tauri 2 window.
2. Upon developer authorization, proceed to **Phase 2 — Premium Frontend** (or **Phase 3 — SQLite Local Core**) per the roadmap.

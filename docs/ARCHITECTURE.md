# FF Launcher — System Architecture

## 1. Architectural Principles

1. **Strict Privilege Separation:** The React/TypeScript frontend never spawns OS processes, touches the filesystem arbitrarily, or controls VMs directly. All privileged/system actions go through validated Tauri 2 IPC commands backed by Rust domain crates.
2. **Backend-Agnostic Runtime Abstraction:** `crates/ff-runtime-api` defines the runtime contract (`RuntimeBackend`, `RuntimeConfig`, `RuntimeStatus`, `RuntimeInstance`), decoupling the desktop shell and game library from QEMU/WHPX implementation details.
3. **Out-of-Process Virtualization:** The Android VM runs as an isolated child process supervised by Rust (`ff-vm-manager`, planned Phase 4/5) communicating over localhost QMP/ADB control channels.
4. **Guest-First Local Authority:** SQLite on the user's machine is the source of truth for local profiles, settings, downloads, and installed games. Optional cloud sync (Phase 10) layers on top without gating local play.
5. **Low-Resource Footprint:** Minimal idle background polling, lazy-loaded UI views, and zero persistent background daemons when the runtime is stopped.

## 2. Monorepo Layout

```text
ff-launcher/ (D:\Aakesh\H-Launcher)
├── apps/
│   └── desktop/             # Tauri 2 + React + TypeScript + Tailwind CSS desktop app
│       ├── src/             # Frontend UI, routing, components, typed IPC client
│       └── src-tauri/       # Tauri 2 host process, IPC commands, capabilities
├── crates/
│   ├── ff-core/             # Config, error types, paths, logging, input validation
│   ├── ff-runtime-api/      # Runtime traits, VM specs, graphics/profile contracts
│   └── ff-diagnostics/      # Host OS/CPU/RAM/virtualization inspection & diagnostic events
├── shared/
│   ├── contracts/           # Cross-language IPC command names & TypeScript contracts
│   └── schemas/             # JSON Schemas for core entities and runtime manifests
├── docs/                    # ADRs, Product Spec, Architecture, Security, Roadmap
├── scripts/                 # Build and verification helper scripts
├── Cargo.toml               # Rust workspace manifest
├── package.json             # Bun workspace root
└── PROJECT_STATUS.md        # Live milestone & verification tracker
```

Additional crates (`ff-database`, `ff-vm-manager`, `ff-android-manager`, `ff-apk-manager`, `ff-store`, `ff-downloads`, `ff-performance`) and `services/` / `android/` directories will be introduced incrementally in their assigned phases to avoid empty scaffolding.

## 3. IPC Boundary (Frontend <-> Rust)

All communication passes through Tauri 2 `invoke` commands defined in `apps/desktop/src-tauri/src/commands.rs`:
- `get_app_bootstrap`: Returns version, build target, active profile mode (Guest), paths, and runtime summary.
- `get_host_diagnostics`: Returns live host OS, CPU logical count/identifier, memory (where readable via Windows APIs), and virtualization/toolchain checks without inventing unavailable sensor data.
- `get_runtime_overview`: Returns current `RuntimeBackend` capabilities and lifecycle state (`Stopped` in Phase 1).
- `get_roadmap_status`: Returns phase status summary for honest feature readiness labeling.

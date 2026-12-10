# FF Launcher

A Windows 11 x64 Android gaming platform built from scratch with **Tauri 2**, **React + TypeScript**, **Tailwind CSS**, and **Rust**.

> **Current Status:** Phase 0 (Technical Research & Feasibility) & Phase 1 (Greenfield Foundation).  
> See [PROJECT_STATUS.md](./PROJECT_STATUS.md) and [docs/DEVELOPMENT_ROADMAP.md](./docs/DEVELOPMENT_ROADMAP.md) for current milestone progress.

## Architecture Overview

- `apps/desktop` — Tauri 2 + React + TypeScript + Tailwind CSS desktop application
- `crates/ff-core` — Shared config, structured errors, validation, and tracing setup
- `crates/ff-runtime-api` — Backend-agnostic Android runtime abstraction & lifecycle contracts
- `crates/ff-diagnostics` — Live Windows host hardware & virtualization environment probes
- `shared/` — Shared IPC contracts and JSON schemas
- `docs/` — Architecture Decision Records ([ADR-001](./docs/ADR-001-RUNTIME-ARCHITECTURE.md)), specs, and security design

## Development Prerequisites (Windows x64)

- **Bun** (`>= 1.3`)
- **Rust** (`rustup` toolchain; supports `x86_64-pc-windows-gnu` or `x86_64-pc-windows-msvc`)
- **Microsoft Edge WebView2 Runtime** (preinstalled on Windows 11)

## Useful Commands

```powershell
# Type-check & build frontend
bun run typecheck
bun run build

# Run Rust workspace tests (via rustup if cargo shim is restricted by App Control)
rustup run stable-x86_64-pc-windows-gnu cargo test --workspace
```

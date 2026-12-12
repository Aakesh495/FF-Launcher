# Third-Party Notices & Attributions

FF Launcher is built using open-source libraries and interacts with external Android runtime tools. This document records the primary third-party components observed in the workspace manifests (`Cargo.toml`, `Cargo.lock`, `apps/desktop/package.json`) and documented runtime architecture.

> **Important:** External Android runtime binaries (Android Emulator / QEMU) and AOSP system images are **not** bundled into the FF Launcher Windows desktop installer. Users provision runtime artifacts separately according to their respective licenses.

---

## 1. Rust Workspace Dependencies (`crates/*`, `apps/desktop/src-tauri`)

| Crate | Version Spec | License / Source Attribution |
|---|---|---|
| `tauri` / `tauri-build` | `2.x` | MIT OR Apache-2.0 ([Tauri Apps](https://tauri.app)) |
| `tokio` | `1.43` | MIT ([Tokio Contributors](https://tokio.rs)) |
| `rusqlite` | `0.32` (`bundled`) | MIT; bundles public-domain SQLite ([rusqlite](https://github.com/rusqlite/rusqlite)) |
| `serde` / `serde_json` | `1.0` | MIT OR Apache-2.0 ([Serde](https://serde.rs)) |
| `reqwest` | `0.13` (`native-tls`) | MIT OR Apache-2.0 |
| `sha2` | `0.11` | MIT OR Apache-2.0 (RustCrypto) |
| `flate2` | `1.1` | MIT OR Apache-2.0 |
| `thiserror` | `2.0` | MIT OR Apache-2.0 |
| `tracing` / `tracing-subscriber` | `0.1` / `0.3` | MIT |

See [Cargo.lock](./Cargo.lock) for exact resolved transitive dependency versions.

---

## 2. Frontend Dependencies (`apps/desktop/package.json`)

| Package | Version Spec | License Attribution |
|---|---|---|
| `react` / `react-dom` | `^19.0.0` | MIT (Meta Platforms, Inc.) |
| `lucide-react` | `^0.475.0` | ISC |
| `@tauri-apps/api` / `@tauri-apps/cli` | `^2.2.0` | MIT OR Apache-2.0 |
| `tailwindcss` / `@tailwindcss/vite` | `^4.0.0` | MIT |
| `typescript` | `^5.7.3` | Apache-2.0 |
| `vite` / `@vitejs/plugin-react` | `^6.1.0` / `^4.3.4` | MIT |

See [bun.lock](./bun.lock) for exact resolved transitive npm dependency versions.

---

## 3. External Runtime Components (Provisioned Separately)

| Component | Attribution & Licensing Notes | Bundled in Installer? |
|---|---|---|
| **Android Open Source Project (AOSP 14)** | Copyright The Android Open Source Project; predominantly **Apache-2.0** (Linux kernel modules GPL-2.0) | **No** (built or provisioned separately by user) |
| **Android Emulator (`emulator.exe`) & ADB (`platform-tools`)** | Copyright The Android Open Source Project; Apache-2.0 SDK tools (emulator engine incorporates QEMU under GPL-2.0-only) | **No** |
| **QEMU** | Copyright QEMU Project; **GPL-2.0-only** | **No** |
| **Microsoft Edge WebView2** | Microsoft WebView2 Runtime (preinstalled on Windows 11) | **No (OS-provided)** |

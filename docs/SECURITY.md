# FF Launcher — Security Architecture & Policy

## 1. Threat Model & Boundaries
- **Frontend Untrusted UI Boundary:** Tauri capabilities restrict frontend permissions to explicit IPC commands. No shell execution plugin or arbitrary filesystem access is exposed to the WebView.
- **Process Isolation:** Child processes (future QEMU runtime, ADB bridge) are spawned by Rust using explicit argument arrays (`std::process::Command` / `tokio::process::Command`)—never shell string interpolation.
- **Least Privilege:** FF Launcher runs as a standard Windows user. Features requiring Windows optional feature changes (e.g., enabling WHPX) must inform the user cleanly rather than running the desktop app permanently elevated.

## 2. File, APK, and Data Hygiene
- **Path Traversal Prevention:** `ff-core::validation` enforces canonicalized paths and safe filenames for downloads, runtime images, and imported APKs.
- **APK Safety:** SHA-256 checksums verify file integrity only—they never imply malware-free status. User confirmation is mandatory prior to every APK install.
- **Database Safety:** All future SQLite queries (Phase 3+) must use parameterized bindings (`?1`, `?2`).
- **Credentials (Phase 10):** Stored via Windows Credential Manager / DPAPI, never plaintext.

## 3. Logging & Error Handling
- Structured `tracing` logs with controlled verbosity and rotation (planned in Phase 3/5), redacting sensitive paths/tokens.
- Typed errors (`thiserror` in library crates, structured serializable `AppError` at Tauri IPC boundaries) so failures are surfaced honestly to the user.

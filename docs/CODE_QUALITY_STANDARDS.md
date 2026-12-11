# FF Launcher — Code Quality & Security Standards

**Last Updated:** 2026-12-11  
**Applies To:** All Rust crates (`crates/*`, `apps/desktop/src-tauri/`), React/TypeScript (`apps/desktop/src/`, `shared/`), and Android build scripts (`android/`, `scripts/`).

---

## 1. Rust Engineering Standards

1. **Strong Typing & Module Boundaries:**
   - System, process, SQLite, and filesystem operations live exclusively in typed Rust domain crates (`ff-core`, `ff-database`, `ff-vm-manager`, `ff-android-manager`, `ff-apk-manager`, `ff-downloads`, `ff-performance`, `ff-store`, `ff-accounts`).
   - Desktop commands (`apps/desktop/src-tauri/src/commands.rs`) remain thin validated orchestration wrappers using shared `AppError`.
2. **Error Handling (`No Production Panic/Unwrap/Expect`):**
   - Return `CoreResult<T>` (`Result<T, AppError>`) across all fallible library and Tauri command boundaries.
   - **Prohibited in non-test production code:** `.unwrap()`, `.expect(...)`, and `panic!(...)`.
   - **Phase 00 Audit Action Items (to clear in Phases 01 & 08):**
     - Replace `.take().expect(...)` in `crates/ff-vm-manager/src/lib.rs` (lines `673`, `747`, `815`) with explicit `ok_or_else(|| AppError::runtime(...))`.
     - Replace `panic!` (lines `26`, `35`) and `.expect(...)` (line `83`) in `apps/desktop/src-tauri/src/lib.rs` with logged clean user-facing error handling & non-zero exit.
3. **`unsafe` Rust Policy:**
   - Forbidden outside reviewed Win32 FFI bindings (`crypt32`/`kernel32` DPAPI in `ff-accounts`, `WinHvPlatform`/`GlobalMemoryStatusEx`/`GetDiskFreeSpaceExW` in `ff-diagnostics`, `EnumDisplayDevicesW` in `ff-performance`).
   - Every `unsafe` block requires an adjacent `// SAFETY:` comment documenting pointer lifetime and bounds guarantees.
4. **No Duplicated Logic or Silent Failures:**
   - Reuse `ff_core::validation` (`safe_join`, `validate_safe_segment`), `ff_diagnostics::find_tool_path`, and `ff_android_manager::validate_package_name`.
   - Never drop errors with empty `let _ = ...` on critical I/O or process shutdown paths; record failures via `tracing` and/or `diagnostic_events`.
5. **Public API Documentation & Clean Dependencies:**
   - Document all public traits, structs, enums, and functions with concise `///` doc comments.
   - Do not add crates or npm packages when std/existing workspace dependencies cover the task cleanly.

---

## 2. TypeScript & React Standards

1. **Strict Type Safety:** `tsc -b --noEmit` must pass with zero warnings/errors. All IPC payloads mirror Rust structs via `shared/contracts/ipc.ts`.
2. **UI Responsiveness & Listener Cleanup:**
   - Never block the React render thread with synchronous storage/process loops.
   - Every `useEffect` that starts timers, async fetches, or Tauri event listeners must return a cleanup/cancellation teardown (`unlisten()`, `clearInterval()`, `cancelled = true`).
3. **Predictable State & Honest Feedback:**
   - Separate loading, empty, error, and success states cleanly in every view.
   - Never synthesize `"running"`, `"installed"`, or FPS telemetry when the underlying Rust command reports otherwise.
4. **Zero Business Logic in Components:**
   - Components render state and emit typed intents via `apps/desktop/src/lib/ipc.ts`; validation, filesystem path checks, and VM rules stay in Rust.

---

## 3. SQLite & Security Requirements

1. **Parameterized Queries Only:** All SQL statements use `?1`, `?2` bindings; never interpolate user or package strings into SQL.
2. **Process & Input Validation:**
   - Spawn `qemu-system-x86_64.exe`, `qemu-img.exe`, and `adb.exe` strictly with `std::process::Command` / `tokio::process::Command` argument arrays — never `cmd /c` or shell interpolation of user inputs.
   - Validate package names (`validate_package_name`), file segments (`validate_safe_segment`), paths (`safe_join`), disk headers (`validate_qcow2_image`, `validate_iso_image`), and SHA-256 hex strings before acting.
3. **Network, Credential & APK Boundaries:**
   - Enforce `https://` URLs (`http://127.0.0.1` permitted only in local test harnesses).
   - Store optional authentication secrets via Windows DPAPI (`ff-accounts::protect_secret_dpapi`), never plaintext JSON/SQLite.
   - Display explicit user confirmation + ABI/minSdk/signature warnings before installing any imported APK.
   - Never inject code into games, modify APKs, or bypass anti-cheat/DRM/Google Play protections.
4. **Verification Gate:** Every commit/phase closes only after running:
   - `cargo test --workspace --offline`
   - `bun run typecheck`
   - `bun run build`
   - `bun run tauri:build`

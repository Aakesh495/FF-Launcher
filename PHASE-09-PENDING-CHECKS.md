# FF Launcher — Phase 09 Pending Checks & Verification Tracker

**Last Updated:** 2026-12-12  
**Release Classification:** **RELEASE CANDIDATE** (`v0.1.0-rc`, pre-release)

> Allowed Status Labels: `PASS`, `FAIL`, `PENDING`, `BLOCKED`, `NOT APPLICABLE`, `DOCUMENTED LIMITATION`. No check is marked `PASS` without direct tool/execution evidence.

---

## 1. Phase 09 Check Matrix

| Check | Status | Priority | Evidence | Remaining Action |
|---|---|---|---|---|
| **Narrator / NVDA Interactive Traversal** | `PENDING` | High | `Narrator.exe` verified present; live Win32/WebView2 UIA scan on `ff-launcher-desktop.exe` **PASSED** (`199` UIA nodes, `17` visible buttons, `0` unnamed buttons) | Perform live human keyboard + Windows Narrator / NVDA traversal across all 9 views, dialogs, error/loading states |
| **200% DPI Visual Scaling Layout** | `PENDING` | High | `App.tsx` `<header>` fixed with `min-h-14 flex-wrap gap-2 py-2` to avoid button/pill clipping on `512–640 CSS px` viewports; responsive CSS audit passed | Set Windows Display Scale to `200%` manually, capture layout evidence across all screens for clipping or overlap |
| **Elevated PerMachine MSI Install / Upgrade / Uninstall** | `BLOCKED` | High | Current user shell non-elevated (`IS_ADMIN=False`); `main.wxs` specifies `InstallScope="perMachine"` (`ProgramFiles64Folder\FF Launcher`); non-elevated `msiexec /a` cabinet extract **PASSED** (`exit 0`, `1` exe) | Run `msiexec /i` + upgrade + `/x` inside an elevated UAC Administrator prompt or disposable Windows 11 VM |
| **Multi-Hour Extended Stability Soak (`>= 2h`)** | `PENDING` | High | Real `231.53 s` (`3m 51s`) multi-cycle soak **PASSED** (`10` desktop open/close cycles Incl. active-startup close, WS `36.97–41.95 MB`, offline Store/DL/APK/DB unit suites, `phase01` 4-cycle WHPX + `phase03` + `phase07`, `db_preserved=True`) | Execute an unattended `>= 2–4 hour` soak session monitoring RAM/CPU/disk/handle growth over extended uptime |
| **Authenticode Code Signing** | `PENDING` | Medium–High | `Get-AuthenticodeSignature` reports `NotSigned` on `.exe`, `.msi`, `-setup.exe`; `0` code-signing certificates in `CurrentUser\My` / `LocalMachine\My`; `signtool.exe` not installed | Obtain a legitimate OV/EV code-signing certificate with user approval; sign with SHA-256 + RFC-3161 timestamp before wide public rollout |
| **Android Runtime Provisioning Documentation** | `DOCUMENTED LIMITATION` | Medium | `README.md`, `COMPATIBILITY_MATRIX.md`, `THIRD-PARTY-NOTICES.md`, and `RELEASE_NOTES.md` document desktop-only installer scope, WHPX, AOSP 14 `x86_64`, `emulator.exe`/`adb.exe`, SHA-256 verification, and troubleshooting | Keep clean-PC first-time setup instructions validated against external runtime packages |
| **Free Fire & Free Fire MAX Compatibility** | `DOCUMENTED LIMITATION` | High | `phase04_split_bundle` + `COMPATIBILITY_MATRIX.md` verify `ro.dalvik.vm.native.bridge=0` & zero GMS on pure `x86_64` AOSP 14; zero bypass of DRM/anti-cheat implemented | Never claim compatibility unless legitimate native `x86_64` / authorized ARM64 translation & GMS licensing are verified |
| **NSIS Clean Silent Install / Launch / Uninstall** | `PASS` | High | Installed cleanly to `D:\Aakesh\TempTest\NSIS_RC` (`exit 0`), launched `FF Launcher` HWND (`641.2 ms`, `exit 0`), cleanly uninstalled (`exit 0`, `DIR_REMAINING=False`), user SQLite SHA-256 unchanged | Complete |
| **Seven Live Integration Suites (`phase01`–`phase07`)** | `PASS` | High | All 7 suites executed individually and passed cleanly (`116.19 s`, `30.42 s`, `11.88 s`, `35.77 s`, `31.58 s`, `37.71 s`, `34.32 s`) | Complete |
| **Final Code, Security & Cargo License Audit** | `PASS` | High | `cargo metadata` confirms all 12 crates inherit root proprietary [LICENSE](./LICENSE); `git rev-list --all` secret scan = `0` hits; `cargo fmt --check`, `cargo clippy` (`0` warnings), `cargo test` (`48` unit passed), `typecheck`, `build`, `tauri:build` all exited `0` | Complete |

---

## 2. Manual QA Runbooks (For Operator Execution)

### A. Windows Narrator / NVDA Manual Test Procedure
1. Press `Win + Ctrl + Enter` to start **Windows Narrator** (or start **NVDA**).
2. Launch `ff-launcher-desktop.exe`.
3. Press `Tab` once -> confirm **"Skip to main content"** receives focus and moves focus into `<main id="main-content">`.
4. Navigate through all 9 sidebar items using `Tab`/`Shift+Tab` and activate each view (`Dashboard`, `FF Store`, `My Games`, `Downloads`, `Controls`, `FF Runtime`, `Performance`, `Settings`, `Account`):
   - Verify active nav item announces `current page`.
   - On `FF Store` and `Downloads`, test invalid path inspection error (`role="alert"`) and progress bar (`role="progressbar"`).
   - On `Downloads` and `My Games`, verify 2-step install/uninstall confirmation buttons announce clear labels.
   - On `Controls`, focus an overlay pin button and press Arrow keys to verify coordinate nudging without a mouse.
   - On `Performance`, `Settings`, and `Account`, click Save and verify status confirmation announces via `aria-live="polite"`.
5. On a narrow window (`< 768 CSS px`), open Mobile Navigation, press `Escape`, and verify focus returns to the `Open navigation` button.

### B. 200% Windows DPI Scaling Verification Procedure
1. Open **Windows Settings -> System -> Display -> Scale** and set to **200%** (or test on a `1920x1080`+ display at `200%`).
2. Launch `ff-launcher-desktop.exe` at default (`1280x800` physical) and resize down to minimum window size (`1024x680` physical = `512x340 CSS px`).
3. Visit every screen and confirm header badges wrap cleanly (`min-h-14 flex-wrap`), no buttons clip horizontally, and vertical scrolling reaches all cards/actions. Capture screenshots for Phase 09 sign-off.

### C. Elevated PerMachine MSI Procedure (Clean Test VM Recommended)
1. Copy `FF Launcher_0.1.0_x64_en-US.msi` and `SHA256SUMS.txt` into a clean disposable Windows 11 x64 VM.
2. Verify checksum: `Get-FileHash ".\FF Launcher_0.1.0_x64_en-US.msi" -Algorithm SHA256`.
3. From an **Administrator** PowerShell prompt run: `msiexec /i ".\FF Launcher_0.1.0_x64_en-US.msi" /l*v install.log`.
4. Confirm installation into `C:\Program Files\FF Launcher\`, launch via Start Menu/Desktop shortcut, confirm clean SQLite init under `%LOCALAPPDATA%\FFLauncher\data\ff_launcher.sqlite`, restart app, then test upgrade/uninstall (`msiexec /x ... /l*v uninstall.log`) confirming binaries/shortcuts remove cleanly while `%LOCALAPPDATA%\FFLauncher\` behavior matches expectations.

### D. Future Authenticode Code-Signing Procedure (When Authorized Certificate Is Available)
1. Never store `.pfx`/`.p12` certificates, HSM tokens, or passwords in the repository or GitHub commits.
2. With an approved OV/EV certificate installed or HSM-backed on the release signing machine (and Windows SDK `signtool.exe` installed):
   ```powershell
   signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /sha1 <CERT_THUMBPRINT> target\release\ff-launcher-desktop.exe
   # Rebuild/re-package MSI & NSIS (or sign installers directly via Tauri signing hook / signtool)
   signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /sha1 <CERT_THUMBPRINT> "FF Launcher_0.1.0_x64-setup.exe" "FF Launcher_0.1.0_x64_en-US.msi"
   signtool verify /pa /all "FF Launcher_0.1.0_x64-setup.exe" "FF Launcher_0.1.0_x64_en-US.msi"
   ```

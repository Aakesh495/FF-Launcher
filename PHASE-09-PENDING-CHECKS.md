# FF Launcher — Phase 09 Pending Checks & Verification Tracker

**Last Updated:** 2026-12-13  
**Release Classification:** **RELEASE CANDIDATE** (`v0.1.0-rc`, pre-release)

> Allowed Status Labels: `PASS`, `FAIL`, `PENDING`, `BLOCKED`, `NOT APPLICABLE`, `DOCUMENTED LIMITATION`. Operator sign-off summary also maps these into `Passed` / `Failed` / `Blocked` / `Awaiting Operator`. No check is marked `PASS` without direct execution evidence.

---

## 1. Phase 09 Check Matrix

| Check | Status | Priority | Evidence | Remaining Action |
|---|---|---|---|---|
| **Automated 9-View UIA & Constrained Layout Audit** | `PASS` | High | [audit_uia_views.ps1](./scripts/audit_uia_views.ps1) run across all 9 views + `1024x680` resize (`D:\Aakesh\Backups\uia-audit-latest.txt`): `0` unnamed controls, `0` clipped buttons (`UIA_AUDIT_TOTAL_FAILURES=0`) | None (automated prerequisite complete) |
| **Narrator / NVDA Interactive Traversal** | `PENDING` *(Awaiting Operator)* | High | `Narrator.exe` verified present; UIA tree verified across all 9 views above | Perform live human keyboard + Windows Narrator / NVDA auditory traversal across all 9 views, dialogs, error/loading states |
| **200% DPI Visual Scaling Layout** | `PENDING` *(Awaiting Operator)* | High | `App.tsx` `<header>` fixed with `min-h-14 flex-wrap gap-2 py-2`; `1024x680` UIA sweep (`Controls`, `Performance`, `FF Store`) passed with `clip=0`, `unnamed=0` | Set Windows Display Scale to `200%` manually, capture layout evidence across all 9 screens for clipping or overlap |
| **PerMachine MSI Config Inspection & Checksum Gate** | `PASS` | High | `target\release\wix\x64\main.wxs` verified (`InstallScope="perMachine"`, `UpgradeCode="e6ca68d5-24bb-58c8-97ef-dd70f049a9f6"`, `ProgramFiles64Folder\FF Launcher`); non-elevated `msiexec /a` **PASSED** (`exit 0`); [verify_msi_permachine.ps1](./scripts/verify_msi_permachine.ps1) `-CheckOnly` **PASSED** (`9,027,584` B, SHA-256 `30fbaa6a...`) | None (unprivileged verification complete) |
| **Elevated PerMachine MSI Install / Upgrade / Uninstall** | `BLOCKED` | High | Current shell is non-elevated (`IS_ADMINISTRATOR=False`); [verify_msi_permachine.ps1](./scripts/verify_msi_permachine.ps1) refuses non-elevated execution with exit `2` instead of bypassing UAC | Run `.\scripts\verify_msi_permachine.ps1` inside an elevated UAC Administrator prompt (or disposable Windows 11 VM) |
| **Repeatable Soak Harness Dry Run (`1` cycle)** | `PASS` | High | [soak_2hour.ps1](./scripts/soak_2hour.ps1) `-DurationMinutes 2 -MaxCycles 1` **PASSED** (`exit 0`, `61.73 s`, desktop WS `42.45 MB`, 17 crate tests + `phase07_performance_e2e` live WHPX passed, `emulator(pid=26280)` finished flushing cleanly at ~19s -> `stray=NONE`, DB SHA-256 unchanged `1FE8F611...`, CSV `soak-20261213-105615.csv`); prior `231.53 s` soak also passed | None (harness dry run complete) |
| **Multi-Hour Extended Stability Soak (`>= 2h`)** | `PENDING` *(Awaiting Operator)* | High | Repeatable `120`-minute runner validated above | Execute `.\scripts\soak_2hour.ps1 -DurationMinutes 120` continuously for `>= 2` hours and review the generated CSV under `D:\Aakesh\Backups\soak-logs\` |
| **Authenticode Code Signing & Script Readiness** | `PENDING` *(Awaiting Operator)* | Medium–High | [sign_release.ps1](./scripts/sign_release.ps1) `-CheckOnly` **PASSED** (`NotSigned` across `.exe`, `.msi`, `-setup.exe`; `0` certs; `signtool.exe` `NOT_INSTALLED`; refuses self-signed certs cleanly) | Obtain a legitimate OV/EV code-signing certificate + `signtool.exe` with operator approval and run `.\scripts\sign_release.ps1 -Thumbprint <SHA1>` |
| **Android Runtime Provisioning Documentation** | `DOCUMENTED LIMITATION` | Medium | `README.md`, `COMPATIBILITY_MATRIX.md`, `THIRD-PARTY-NOTICES.md`, and `RELEASE_NOTES.md` document desktop-only installer scope, WHPX, AOSP 14 `x86_64`, `emulator.exe`/`adb.exe`, SHA-256 verification, and troubleshooting | Keep clean-PC first-time setup instructions validated against external runtime packages |
| **Free Fire & Free Fire MAX Compatibility** | `DOCUMENTED LIMITATION` | High | `phase04_split_bundle` + `COMPATIBILITY_MATRIX.md` verify `ro.dalvik.vm.native.bridge=0` & zero GMS on pure `x86_64` AOSP 14; zero bypass of DRM/anti-cheat implemented | Never claim compatibility unless legitimate native `x86_64` / authorized ARM64 translation & GMS licensing are verified |
| **NSIS Clean Silent Install / Launch / Uninstall** | `PASS` | High | Installed cleanly to `D:\Aakesh\TempTest\NSIS_RC` (`exit 0`), launched `FF Launcher` HWND (`641.2 ms`, `exit 0`), cleanly uninstalled (`exit 0`, `DIR_REMAINING=False`), user SQLite SHA-256 unchanged | Complete |
| **Seven Live Integration Suites (`phase01`–`phase07`)** | `PASS` | High | All 7 suites executed individually and passed cleanly (`116.19 s`, `30.42 s`, `11.88 s`, `35.77 s`, `31.58 s`, `37.71 s`, `34.32 s`) | Complete |
| **Final Code, Security & Cargo License Audit** | `PASS` | High | `cargo metadata` confirms all 12 crates inherit root proprietary [LICENSE](./LICENSE); `git rev-list --all` secret scan = `0` hits; `cargo fmt --check`, `cargo clippy` (`0` warnings), `cargo test` (`48` unit passed), `typecheck`, `build`, `tauri:build` all exited `0` | Complete |

### Automated UIA Counts Across All 9 Views (`scripts/audit_uia_views.ps1`)
| View | Total UIA Nodes | Buttons (Unnamed / Clipped) | Edits / Combos / Checks / Sliders (Unnamed) |
|---|---|---|---|
| `Dashboard` | `201` | `17` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `FF Store` | `120` | `21` (`0` / `0`) | `1` / `0` / `0` / `0` (`0`) |
| `My Games` | `51` | `16` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `Downloads` | `45` | `10` (`0` / `0`) | `1` / `0` / `0` / `0` (`0`) |
| `Controls` | `139` | `44` (`0` / `0`) | `18` / `9` / `2` / `2` (`0`) |
| `FF Runtime` | `149` | `19` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `Performance` | `110` | `18` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `Settings` | `75` | `14` (`0` / `0`) | `0` / `1` / `2` / `0` (`0`) |
| `Account` | `54` | `11` (`0` / `0`) | `1` / `0` / `0` / `0` (`0`) |
| `Controls@1024x680` | `139` | `44` (`0` / `0`) | `18` / `9` / `2` / `2` (`0`) |
| `Performance@1024x680` | `117` | `18` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `FF Store@1024x680` | `119` | `21` (`0` / `0`) | `1` / `0` / `0` / `0` (`0`) |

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
1. Copy `FF Launcher_0.1.0_x64_en-US.msi` and `SHA256SUMS.txt` into a clean disposable Windows 11 x64 VM (or use the repository checkout).
2. Run preflight without elevation: `powershell -NoProfile -ExecutionPolicy Bypass -File ".\scripts\verify_msi_permachine.ps1" -CheckOnly`.
3. From an **Administrator** PowerShell prompt run the full automated PerMachine test (clean silent install -> shortcut & `C:\Program Files\FF Launcher\` check -> desktop launch & SQLite init check -> reinstall/repair pass -> uninstall & cleanup check -> DB SHA-256 preservation):
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File ".\scripts\verify_msi_permachine.ps1"
   ```
   *(Or manually run `msiexec /i ".\FF Launcher_0.1.0_x64_en-US.msi" /l*v install.log` and `msiexec /x ... /l*v uninstall.log`.)*

### D. Multi-Hour Soak Test Procedure (`>= 2h`)
1. Run the repeatable 120-minute soak runner (logs timestamped `.csv` telemetry + `.log` under `D:\Aakesh\Backups\soak-logs\`):
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File ".\scripts\soak_2hour.ps1" -DurationMinutes 120
   ```
2. Verify all cycles report `PASS`, desktop Working Set stabilizes without unbounded growth, `stray_procs` stays `NONE`, and `db_sha256` remains preserved.

### E. Future Authenticode Code-Signing Procedure (When Authorized Certificate Is Available)
1. Never store `.pfx`/`.p12` certificates, HSM tokens, or passwords in the repository or GitHub commits, and never substitute self-signed certificates for production signing.
2. Check current readiness first: `powershell -NoProfile -ExecutionPolicy Bypass -File ".\scripts\sign_release.ps1" -CheckOnly`.
3. Once an approved OV/EV certificate (`<CERT_THUMBPRINT>`) is installed/HSM-backed alongside Windows SDK `signtool.exe`, sign and verify the desktop executable, MSI, and NSIS installers plus regenerate `SHA256SUMS.txt`:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File ".\scripts\sign_release.ps1" -Thumbprint <CERT_THUMBPRINT>
   ```

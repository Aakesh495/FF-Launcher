# FF Launcher — Phase 09 Pending Checks & Verification Tracker

**Last Updated:** 2026-12-13  
**Release Classification:** **RELEASE CANDIDATE** (`v0.1.0-rc`, pre-release)

> Allowed Status Labels: `PASS`, `FAIL`, `PENDING`, `BLOCKED`, `DOCUMENTED LIMITATION`. Every `PASS` requires direct execution evidence. Full operator procedures, required permissions, failure diagnosis, retest steps, and result template live in [docs/FINAL-OPERATOR-SIGNOFF.md](./docs/FINAL-OPERATOR-SIGNOFF.md).

---

## 1. Phase 09 Check Matrix

| Check | Status | Priority | Evidence & Log Locations | Command Executed / Remaining Action |
|---|---|---|---|---|
| **Automated 9-View UIA & `1024x680` Layout Audit** | `PASS` | High | [audit_uia_views.ps1](./scripts/audit_uia_views.ps1) ran all 18 UIA sweeps (9 views default `1280x800` + 9 views `1024x680` per [uia-audit-latest.txt](file:///D:/Aakesh/Backups/uia-audit-latest.txt)): `0` unnamed controls, `0` clipped buttons (`UIA_AUDIT_TOTAL_FAILURES=0`) | Executed `audit_uia_views.ps1 -ReportPath "D:\Aakesh\Backups\uia-audit-latest.txt"`; automated prerequisite complete |
| **Narrator / NVDA Interactive Traversal** | `PENDING` | High | `Narrator.exe` verified present; live UIA tree verified across all 9 views (`UIA_AUDIT_TOTAL_FAILURES=0`) | **Remaining (Standard User):** Run manual Narrator/NVDA 9-view checklist in [FINAL-OPERATOR-SIGNOFF.md](./docs/FINAL-OPERATOR-SIGNOFF.md#L33-L48) (Runbook A) |
| **200% DPI Visual Scaling Layout** | `PENDING` | High | `App.tsx` `<header>` wraps (`min-h-14 flex-wrap gap-2 py-2`); `tauri.conf.json` `minWidth=1024,minHeight=680` audited cleanly across all 9 views (`clip=0`, `unnamed=0`) | **Remaining (Standard User):** Set Windows Display Scale to `200%`, inspect all 9 views visually at `1280x800` & `1024x680`, save screenshots to `D:\Aakesh\Backups\dpi-200-evidence\` (Runbook B) |
| **PerMachine MSI Config Inspection & Preflight** | `PASS` | High | [main.wxs](./target/release/wix/x64/main.wxs) verified (`InstallScope="perMachine"`, `UpgradeCode="e6ca68d5-24bb-58c8-97ef-dd70f049a9f6"`, `MajorUpgrade`, `ProgramFiles64Folder\FF Launcher`, WebView2 check); `msiexec /a` **PASS** (`exit 0`); `-CheckOnly` **PASS** (`9,027,584` B, SHA-256 `30FBAA6A...`) | Executed `verify_msi_permachine.ps1 -ExpectedSha256 "30fbaa6a..." -CheckOnly`; preflight complete |
| **Elevated PerMachine MSI Install / Reinstall / Uninstall** | `PASS` | High | Operator executed elevated [verify_msi_permachine.ps1](./scripts/verify_msi_permachine.ps1) (`IS_ADMINISTRATOR=True`): `MSI_INSTALL=PASS` (`exit 0`, `C:\Program Files\FF Launcher\ff-launcher-desktop.exe`, `start_menu=True`, `desktop_shortcut=True`), `MSI_LAUNCH=PASS`, `MSI_REINSTALL=PASS` (`exit 0`), `MSI_UNINSTALL=PASS` (`exit 0`, `shortcuts_removed=true`), `DB_PRESERVED=True` (`1FE8F611...`), `PERMACHINE_MSI_ALL_CHECKS=PASS`; logs verified under `D:\Aakesh\Backups\msi-verification-logs\` (`msi_install.log`, `msi_reinstall_repair.log`, `msi_uninstall.log`) | Complete (`Upgrade` over a distinct prior version & fresh clean-VM DB init remain `PENDING` until older baseline tested) |
| **Multi-Hour Extended Stability Soak (`>= 120` min)** | `PENDING` | High | Initial run from `C:\Users\aakes` (`soak-20261213-113937.log`) **FAIL** (`exit 101`, missing `$root` working dir — fixed in `scripts/soak_2hour.ps1`). Active run [soak-20261213-114111.log](file:///D:/Aakesh/Backups/soak-logs/soak-20261213-114111.log) & `.csv` currently in progress: `28` consecutive cycles completed (`1565.6 s` = ~`26.1 min` elapsed), `0` failed cycles, `ws=29.39–31.86 MB`, `cpu=1–16%`, `qemu=CLEAN_EXIT`, `crashes=0`, DB SHA-256 preserved `1FE8F611...` | Wait for active `soak-20261213-114111` run to complete full `>= 7200 s` (`120` min) with `SOAK_COMPLETE`, then analyze full CSV |
| **NSIS Clean Silent Install / Launch / Uninstall + Remaining UI/Upgrade Checks** | `PASS` *(Silent)* / `PENDING` *(Interactive/Upgrade)* | High | Silent `/S` install to `D:\Aakesh\TempTest\NSIS_RC`, launch (`641.2 ms`), `/S` uninstall (`exit 0`, `DIR_REMAINING=False`), DB preservation (`1FE8F611...`) **PASS** | Remaining: interactive non-silent NSIS wizard UI, manual Start Menu/Desktop shortcut double-click, and prior-version upgrade check (held until active soak exits) |
| **Authenticode Code Signing & Script Verification** | `BLOCKED` | Medium–High | [sign_release.ps1](./scripts/sign_release.ps1) `-CheckOnly` **PASS** (`NotSigned` across `.exe`, `.msi`, `-setup.exe`; `0` certs; `signtool.exe` `NOT_INSTALLED`; rejects self-signed store certs & self-signed `.pfx`) | **Blocker:** Legitimate CA OV/EV certificate & Windows SDK `signtool.exe` unavailable. Run `sign_release.ps1` once available (Runbook E) |
| **External Android Runtime Provisioning (Host Test PC)** | `PASS` | Medium | Clean external WHPX + pure `x86_64` AOSP 14 image validated in `phase01`–`phase07`; installer cleanly scopes desktop launcher only (`README.md`, `COMPATIBILITY_MATRIX.md`) | Documented scope preserved cleanly |
| **Free Fire & Free Fire MAX Compatibility** | `DOCUMENTED LIMITATION` | High | `phase04_split_bundle` + `COMPATIBILITY_MATRIX.md` verify `ro.dalvik.vm.native.bridge=0` & zero GMS on pure `x86_64` AOSP 14; incompatible ARM bundles rejected without bypassing DRM/anti-cheat | **Blocked / Documented Limitation:** Authorized ARM64 translation & licensed GMS unavailable; compatibility untested without legitimate dependencies |
| **NSIS Clean Silent Install / Launch / Uninstall** | `PASS` | High | Installed cleanly to `D:\Aakesh\TempTest\NSIS_RC` (`exit 0`), launched `FF Launcher` HWND (`641.2 ms`, `exit 0`), cleanly uninstalled (`exit 0`, `DIR_REMAINING=False`), user SQLite SHA-256 unchanged | Complete |
| **Seven Live Integration Suites (`phase01`–`phase07`)** | `PASS` | High | All 7 suites executed individually and passed cleanly (`116.19 s`, `30.42 s`, `11.88 s`, `35.77 s`, `31.58 s`, `37.71 s`, `34.32 s`) | Complete |
| **Final Code, Security & Cargo License Audit** | `PASS` | High | `cargo metadata` confirms proprietary [LICENSE](./LICENSE); repo secret scan clean; `cargo fmt --check`, `cargo clippy` (`0` warnings), `cargo test --offline` (`48` unit passed), `bun run typecheck`, `bun run build`, `bun run tauri:build` all exited `0` | Preserved existing release hashes verified intact |

### Automated UIA Counts Across All 9 Views (`scripts/audit_uia_views.ps1`)
| View | Total UIA Nodes (`Default` / `1024x680`) | Buttons (Unnamed / Clipped) | Edits / Combos / Checks / Sliders (Unnamed) |
|---|---|---|---|
| `Dashboard` | `201` / `201` | `17` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `FF Store` | `120` / `120` | `21` (`0` / `0`) | `1` / `0` / `0` / `0` (`0`) |
| `My Games` | `51` / `51` | `16` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `Downloads` | `45` / `45` | `10` (`0` / `0`) | `1` / `0` / `0` / `0` (`0`) |
| `Controls` | `139` / `139` | `44` (`0` / `0`) | `18` / `9` / `2` / `2` (`0`) |
| `FF Runtime` | `149` / `149` | `19` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `Performance` | `110` / `110` | `18` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `Settings` | `75` / `75` | `14` (`0` / `0`) | `0` / `1` / `2` / `0` (`0`) |
| `Account` | `54` / `54` | `11` (`0` / `0`) | `1` / `0` / `0` / `0` (`0`) |

---

## 2. Manual QA Runbooks (For Operator Execution)

### A. Windows Narrator / NVDA Manual Test Procedure
1. Press `Win + Ctrl + Enter` to start **Windows Narrator** (or start **NVDA** + optionally enable Speech Viewer to capture speech logs).
2. Launch `D:\Aakesh\H-Launcher\target\release\ff-launcher-desktop.exe`.
3. Press `Tab` once -> confirm **"Skip to main content"** receives focus and activates into `<main id="main-content">`.
4. Navigate through all 9 sidebar items using `Tab`/`Shift+Tab` and activate each view (`Dashboard`, `FF Store`, `My Games`, `Downloads`, `Controls`, `FF Runtime`, `Performance`, `Settings`, `Account`):
   - Verify active navigation button announces `current page` (`aria-current="page"`).
   - On `FF Store` and `Downloads`, test an invalid path or error inspection (`role="alert"`) and active progress indicator (`role="progressbar"`).
   - On `Downloads` and `My Games`, verify 2-step install/uninstall confirmation dialogs/buttons announce clear accessible names without color-only state cues.
   - On `Controls`, focus a key-overlay pin button and press Arrow keys to verify coordinate nudging without a mouse.
   - On `Performance`, `Settings`, and `Account`, trigger Save/apply and verify confirmation status announces via `aria-live="polite"`.
5. Resize window `< 768 CSS px` (`< 1536 px` at 200% DPI), open Mobile Navigation drawer, press `Escape`, and confirm keyboard focus returns to the `Open navigation` button.
6. **Evidence to record:** View-by-view pass/fail notes, any focus-order/announcement issues, and optional NVDA speech output or screenshots.

### B. 200% Windows DPI Scaling Verification Procedure
1. Open **Windows Settings -> System -> Display -> Scale** and set scaling to **200%** (recommended on a `1920x1080`+ monitor).
2. Launch `D:\Aakesh\H-Launcher\target\release\ff-launcher-desktop.exe` at default size (`1280x800` physical = `640x400 CSS px`), then test resized down to `1024x680` physical (`512x340 CSS px`).
3. Visit every one of the 9 views (`Dashboard`, `FF Store`, `My Games`, `Downloads`, `Controls`, `FF Runtime`, `Performance`, `Settings`, `Account`) and check:
   - Header status pills/buttons wrap cleanly (`min-h-14 flex-wrap`) without right-edge clipping.
   - Sidebar / mobile drawer opens cleanly and does not trap focus or overlap cards.
   - Tables, game cards, Store listings, Download bars, Control pins, and Performance metrics avoid horizontal overflow or clipped labels.
   - Confirm reduced-motion behavior if `reduce_ui_animations` or OS Reduced Motion is toggled.
4. **Evidence to record:** Screenshots (`Win + Shift + S`) saved outside the Git repo (e.g. `D:\Aakesh\Backups\dpi-200-evidence\`) plus layout pass/fail notes per view.

### C. Elevated PerMachine MSI Procedure (Clean Test VM Recommended)
1. **Prerequisite:** Preserve user data backup at `D:\Aakesh\Backups\FFLauncher-pre-phase09-2026-12-12\` (recommended: run inside a clean disposable Windows 11 x64 VM, or confirm DB preservation checks on host).
2. Optional unprivileged preflight from normal PowerShell:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\verify_msi_permachine.ps1" -ExpectedSha256 "30fbaa6a3b8becc554ecdfeeedec8beee8e64df4333ace494cb511e8b48c2587" -CheckOnly
   ```
3. Right-click Windows Terminal / PowerShell -> **Run as administrator**, approve UAC, and run:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\verify_msi_permachine.ps1" -ExpectedSha256 "30fbaa6a3b8becc554ecdfeeedec8beee8e64df4333ace494cb511e8b48c2587"
   ```
4. The script verifies:
   - Silent PerMachine install (`/i ... /qn`) into `C:\Program Files\FF Launcher\ff-launcher-desktop.exe` (log: `msi_install.log`).
   - Installed binary launch (`4s` alive + clean launch check) and Start Menu / executable availability.
   - MSI reinstall/repair (`/fa ... /qn`, log: `msi_reinstall_repair.log`).
   - Silent uninstall (`/x ... /qn`, log: `msi_uninstall.log`) and full removal of `C:\Program Files\FF Launcher\ff-launcher-desktop.exe`.
   - Before/after SHA-256 check on `%LOCALAPPDATA%\FFLauncher\data\ff_launcher.sqlite`.
5. *(Optional manual test: launch via Start Menu/Desktop shortcut to confirm normal UI session startup and DB initialization before running `/x` uninstall.)*
6. **Evidence to record:** Console output (`PERMACHINE_MSI_ALL_CHECKS=PASS`) and generated logs in `D:\Aakesh\Backups\msi-verification-logs\` (`msi_install.log`, `msi_reinstall_repair.log`, `msi_uninstall.log`).

### D. Multi-Hour Soak Test Procedure (`>= 2h`)
1. **Prerequisites:** Close any standalone emulator/desktop instances so port `5554` / WHPX lock starts clean; keep AC power connected (`PORT_5554_LISTENERS=0`, `ACTIVE_PROCS=0`).
2. Start the 120-minute unattended soak test:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\soak_2hour.ps1" -DurationMinutes 120
   ```
3. Each cycle exercises: visible desktop cold launch + `WM_CLOSE` exit (`exit=0`), offline Store/Downloads/APK/Database unit suites (`17` tests), live WHPX Android 14 `phase07_performance_e2e`, clean emulator/QEMU teardown verification (`<= 30s`, `qemu_status=CLEAN_EXIT`), host CPU %, desktop CPU/WS, OS process count, WER/exit crash count, app log status, disk free space, and user SQLite DB SHA-256 preservation.
4. **Evidence to record:** Timestamped CSV (`soak-YYYYMMDD-HHMMSS.csv`) and `.log` under `D:\Aakesh\Backups\soak-logs\`, final `SOAK_COMPLETE` summary, total elapsed time (`>= 7200s`), min/max `desktop_ws_mb`, `crash_count=0`, `qemu_status=CLEAN_EXIT`, and zero failed cycles. See [FINAL-OPERATOR-SIGNOFF.md](./docs/FINAL-OPERATOR-SIGNOFF.md#L118-L143) for failure diagnosis and retest steps.

### E. Future Authenticode Code-Signing Procedure (When Authorized Certificate Is Available)
1. Never store `.pfx`/`.p12` certificates, HSM tokens, or passwords in the repository or GitHub commits, never commit private keys, and never substitute self-signed certificates for production signing.
2. Check current readiness first:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\sign_release.ps1" -CheckOnly
   ```
3. Once an approved OV/EV certificate (`<CERT_THUMBPRINT>`) is installed/HSM-backed alongside Windows SDK `signtool.exe`, sign and verify the desktop executable, MSI, and NSIS installers plus regenerate `SHA256SUMS.txt`:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\sign_release.ps1" -Thumbprint <CERT_THUMBPRINT>
   ```

---

## 3. Final Sign-Off Evidence Checklist

Preserved release artifacts (`v0.1.0-rc`, untouched):
- `release\v0.1.0-rc\FF Launcher_0.1.0_x64_en-US.msi` — `9,027,584` B — SHA-256: `30FBAA6A3B8BECC554ECDFEEEDEC8BEEE8E64DF4333ACE494CB511E8B48C2587` (`NotSigned`)
- `release\v0.1.0-rc\FF Launcher_0.1.0_x64-setup.exe` — `6,147,826` B — SHA-256: `12250329EB3E5625EC6F1EA1F6110D0DAA51856BDADA513B4B8515011700632A` (`NotSigned`)
- `target\release\ff-launcher-desktop.exe` — `29,904,125` B — SHA-256: `DDECD2596F34E25FFB174720CA771B36DD6F96F9D843C03B639E2D6C2FF84FD6` (`NotSigned`)

Operator evidence required before updating `PENDING` / `BLOCKED` statuses:

- [ ] **1a. Windows Narrator / NVDA Interactive Traversal (`PENDING`)**
  - Evidence needed: 9-view manual traversal confirmation (Skip link, sidebar navigation, dialogs/confirmations, alerts, progressbars, `Controls` arrow keys, drawer Escape return).
- [ ] **1b. 200% Windows Display Scaling Layout (`PENDING`)**
  - Evidence needed: Visual inspection confirmation at `200%` OS scale (`1280x800` & `1024x680`) + screenshots in `D:\Aakesh\Backups\dpi-200-evidence\` confirming zero text/button clipping or overlap across all 9 views.
- [x] **2. Elevated PerMachine MSI Install / Reinstall / Uninstall (`PASS`)**
  - Evidence verified (`IS_ADMINISTRATOR=True`): `PERMACHINE_MSI_ALL_CHECKS=PASS` (`MSI_INSTALL=PASS`, `MSI_LAUNCH=PASS`, `MSI_REINSTALL=PASS`, `MSI_UNINSTALL=PASS`, `start_menu=True`, `desktop_shortcut=True`, `shortcuts_removed=true`, `DB_PRESERVED=True` `1FE8F611...`) + logs `msi_install.log`, `msi_reinstall_repair.log`, `msi_uninstall.log` under `D:\Aakesh\Backups\msi-verification-logs\`. *(Cross-version upgrade & fresh empty-DB creation remain `PENDING` unless tested against a prior-version/clean-VM baseline.)*
- [ ] **3. Continuous 120-Minute Soak Test (`PENDING` — In Progress at Cycle 28 / `1565.6 s`)**
  - Evidence needed: Final `SOAK_COMPLETE` log line + full `.csv` from [soak-20261213-114111.csv](file:///D:/Aakesh/Backups/soak-logs/soak-20261213-114111.csv) confirming `>= 7200 s` uptime, all cycles `PASS`, stable `desktop_ws_mb`, `qemu_status=CLEAN_EXIT`, `crash_count=0`, and preserved `db_sha256`.
- [ ] **4. Authenticode Code Signing (`BLOCKED`)**
  - Status remains `NotSigned` / `BLOCKED` unless an approved OV/EV certificate + `signtool.exe` are provided to run `scripts/sign_release.ps1 -Thumbprint <SHA1>` (never self-signed; never claim production trust without a valid chain).

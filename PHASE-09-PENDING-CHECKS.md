# FF Launcher — Phase 09 Pending Checks & Verification Tracker

**Last Updated:** 2026-12-13  
**Release Classification:** **RELEASE CANDIDATE** (`v0.1.0-rc`, pre-release)

> Allowed Status Labels: `PASS`, `FAIL`, `PENDING`, `BLOCKED`, `DOCUMENTED LIMITATION`. Every `PASS` requires direct execution evidence. Full operator procedures, required permissions, failure diagnosis, retest steps, and result template live in [docs/FINAL-OPERATOR-SIGNOFF.md](./docs/FINAL-OPERATOR-SIGNOFF.md).

---

## 1. Phase 09 Check Matrix

| Check | Status | Priority | Evidence & Log Locations | Command Executed / Remaining Action |
|---|---|---|---|---|
| **Automated 9-View UIA & `1024x680` Layout Audit** | `PASS` | High | [audit_uia_views.ps1](./scripts/audit_uia_views.ps1) ran all 18 UIA sweeps on rebuilt desktop app (9 views default + 9 views `1024x680` per [uia-audit-latest.txt](file:///D:/Aakesh/Backups/uia-audit-latest.txt)): `0` unnamed controls, `0` clipped buttons (`UIA_AUDIT_TOTAL_FAILURES=0`; `FF Runtime` expanded to `196` nodes / `21` buttons) | Executed `audit_uia_views.ps1 -ExePath "D:\Aakesh\H-Launcher\target\release\ff-launcher-desktop.exe" -ReportPath "D:\Aakesh\Backups\uia-audit-latest.txt"` |
| **Narrator / NVDA Interactive Traversal** | `PENDING` | High | `Narrator.exe` verified present; live UIA tree verified across all 9 views (`UIA_AUDIT_TOTAL_FAILURES=0`) | **Remaining (Standard User):** Run manual Narrator/NVDA 9-view checklist in [FINAL-OPERATOR-SIGNOFF.md](./docs/FINAL-OPERATOR-SIGNOFF.md#L33-L48) (Runbook A) |
| **200% DPI Visual Scaling Layout** | `PENDING` | High | `App.tsx` `<header>` wraps (`min-h-14 flex-wrap gap-2 py-2`); `tauri.conf.json` `minWidth=1024,minHeight=680` audited cleanly across all 9 views (`clip=0`, `unnamed=0`) | **Remaining (Standard User):** Set Windows Display Scale to `200%`, inspect all 9 views visually at `1280x800` & `1024x680`, save screenshots to `D:\Aakesh\Backups\dpi-200-evidence\` (Runbook B) |
| **PerMachine MSI Config Inspection & Preflight** | `PASS` | High | [main.wxs](./target/release/wix/x64/main.wxs) verified (`InstallScope="perMachine"`, `UpgradeCode="e6ca68d5-24bb-58c8-97ef-dd70f049a9f6"`, `MajorUpgrade`, `ProgramFiles64Folder\FF Launcher`, WebView2 check); rebuilt `-CheckOnly` **PASS** (`9,048,064` B, SHA-256 `8478F47F...`) | Executed `verify_msi_permachine.ps1 -ExpectedSha256 "8478f47f89984168ec96f06ed9e3a37a29b9043d522e3854fada1527d54146d0" -CheckOnly` |
| **Elevated PerMachine MSI Install / Reinstall / Uninstall** | `PASS` *(Prior `30FBAA6A` Build)* / `PENDING` *(Rebuilt `8478F47F`)* | High | Operator executed elevated [verify_msi_permachine.ps1](./scripts/verify_msi_permachine.ps1) on prior RC (`30FBAA6A...`): `MSI_INSTALL=PASS` (`exit 0`, `C:\Program Files\FF Launcher\ff-launcher-desktop.exe`, `start_menu=True`, `desktop_shortcut=True`), `MSI_LAUNCH=PASS`, `MSI_REINSTALL=PASS` (`exit 0`), `MSI_UNINSTALL=PASS` (`exit 0`, `shortcuts_removed=true`), `DB_PRESERVED=True` (`1FE8F611...`), `PERMACHINE_MSI_ALL_CHECKS=PASS` (`D:\Aakesh\Backups\msi-verification-logs\`) | Re-run elevated MSI verification on rebuilt MSI (`8478f47f...`) |
| **Multi-Hour Extended Stability Soak (`>= 120` min)** | `PENDING` | High | Run [soak-20261213-114111.log](file:///D:/Aakesh/Backups/soak-logs/soak-20261213-114111.log) & `.csv` completed `35` consecutive cycles (`1966.8 s` = `32.8 min` elapsed), `0` failed cycles, `ws=29.37–31.86 MB`, `qemu=CLEAN_EXIT`, `crashes=0`, DB preserved before stopping early | Re-run full uninterrupted `>= 7200 s` (`120` min) soak on rebuilt binary until `SOAK_COMPLETE` |
| **NSIS Clean Silent Install / Launch / Uninstall + Remaining UI/Upgrade Checks** | `PASS` *(Silent Rebuilt)* / `PENDING` *(Interactive/Upgrade)* | High | Rebuilt `-setup.exe` (`0BD649DA...`) silent `/S` install to `D:\Aakesh\TempTest\NSIS_RC`, launch (`3882.9 ms`), `/S` uninstall (`exit 0`, `DIR_REMAINING=False`), DB preservation (`1FE8F611...`) **PASS** | Remaining: interactive non-silent NSIS wizard UI, manual shortcut double-click, prior-version upgrade check |
| **Authenticode Code Signing & Script Verification** | `BLOCKED` | Medium–High | Official `signtool.exe` installed (`D:\Aakesh\Tools\WinSDKBuildTools\bin\10.0.28000.0\x64\signtool.exe`, Microsoft signature `Valid`); [sign_release.ps1](./scripts/sign_release.ps1) `-CheckOnly` **PASS** (`HOST_CODE_SIGNING_CERTS=0`, rejects self-signed/expired/broken-chain certs); `signtool verify /pa` exits `1` on unsigned `.exe` (`NotSigned`) | **Blocker:** CA-issued OV/EV certificate unavailable (free SignPath ineligible under proprietary [LICENSE](./LICENSE)); see [PHASE-09-BLOCKED-ISSUES-RESOLUTION.md](./docs/PHASE-09-BLOCKED-ISSUES-RESOLUTION.md) |
| **External Android Runtime Provisioning & Multi-Profile Capabilities** | `PASS` | Medium | WHPX `ff-aosp-x86_64` verified; experimental `ff-aosp-arm64-tcg` profile & `qemu-system-aarch64.exe` (`QEMU 10.2.0`, `tcg`-only) detection implemented cleanly without spoofing WHPX | Provision clean AOSP `arm64-v8a` image only when legal source image is available |
| **Free Fire & Free Fire MAX Compatibility** | `BLOCKED` | High | `phase04_split_bundle` (`arm_block=true`) & `ff-apk-manager` pre-install guards block ARM64-only packages on `x86_64` WHPX (`ro.dalvik.vm.native.bridge=0`, zero GMS); no bypasses | **Blocked:** Authorized ARM64 execution & licensed GMS unavailable |
| **Final Code, Security & Cargo License Audit** | `PASS` | High | `cargo metadata` confirms proprietary [LICENSE](./LICENSE) across all 12 crates; `cargo fmt --check`, `cargo clippy` (`0` warnings), `cargo test --offline` (`50` unit passed), `phase01`/`phase04` E2E passed, `bun run typecheck`, `bun run build`, `bun run tauri:build` all exited `0` | Complete |

### Automated UIA Counts Across All 9 Views (`scripts/audit_uia_views.ps1`)
| View | Total UIA Nodes (`Default` / `1024x680`) | Buttons (Unnamed / Clipped) | Edits / Combos / Checks / Sliders (Unnamed) |
|---|---|---|---|
| `Dashboard` | `201` / `201` | `17` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `FF Store` | `120` / `120` | `21` (`0` / `0`) | `1` / `0` / `0` / `0` (`0`) |
| `My Games` | `51` / `51` | `16` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
| `Downloads` | `45` / `45` | `10` (`0` / `0`) | `1` / `0` / `0` / `0` (`0`) |
| `Controls` | `139` / `139` | `44` (`0` / `0`) | `18` / `9` / `2` / `2` (`0`) |
| `FF Runtime` | `196` / `196` | `21` (`0` / `0`) | `0` / `0` / `0` / `0` (`0`) |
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
   powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\verify_msi_permachine.ps1" -ExpectedSha256 "8478f47f89984168ec96f06ed9e3a37a29b9043d522e3854fada1527d54146d0" -CheckOnly
   ```
3. Right-click Windows Terminal / PowerShell -> **Run as administrator**, approve UAC, and run:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\verify_msi_permachine.ps1" -ExpectedSha256 "8478f47f89984168ec96f06ed9e3a37a29b9043d522e3854fada1527d54146d0"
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

Rebuilt local release artifacts (`v0.1.0-rc`, updated for Track 1 & 2 work):
- `release\v0.1.0-rc\FF Launcher_0.1.0_x64_en-US.msi` — `9,048,064` B — SHA-256: `8478F47F89984168EC96F06ED9E3A37A29B9043D522E3854FADA1527D54146D0` (`NotSigned`)
- `release\v0.1.0-rc\FF Launcher_0.1.0_x64-setup.exe` — `6,158,248` B — SHA-256: `0BD649DA91BFE15F29E895688025D6000FA495B6AC81781C76D8AC0F6253881F` (`NotSigned`)
- `target\release\ff-launcher-desktop.exe` — `30,005,094` B — SHA-256: `26FA0C79172D64B1833A072AF756697F7B7B8EAB065733C4BB57BD44EA8EB19D` (`NotSigned`)

Operator evidence required before updating `PENDING` / `BLOCKED` statuses:

- [ ] **1a. Windows Narrator / NVDA Interactive Traversal (`PENDING`)**
  - Evidence needed: 9-view manual traversal confirmation (Skip link, sidebar navigation, dialogs/confirmations, alerts, progressbars, `Controls` arrow keys, drawer Escape return).
- [ ] **1b. 200% Windows Display Scaling Layout (`PENDING`)**
  - Evidence needed: Visual inspection confirmation at `200%` OS scale (`1280x800` & `1024x680`) + screenshots in `D:\Aakesh\Backups\dpi-200-evidence\` confirming zero text/button clipping or overlap across all 9 views.
- [ ] **2. Elevated PerMachine MSI Install / Reinstall / Uninstall on Rebuilt MSI (`8478F47F...`) (`PENDING`)**
  - Prior RC (`30FBAA6A...`) passed (`PERMACHINE_MSI_ALL_CHECKS=PASS`, `D:\Aakesh\Backups\msi-verification-logs\`). Re-run `verify_msi_permachine.ps1 -ExpectedSha256 "8478f47f89984168ec96f06ed9e3a37a29b9043d522e3854fada1527d54146d0"` as Administrator for the rebuilt MSI.
- [ ] **3. Continuous 120-Minute Soak Test (`PENDING`)**
  - Prior run [soak-20261213-114111.csv](file:///D:/Aakesh/Backups/soak-logs/soak-20261213-114111.csv) stopped after Cycle 35 (`1966.8 s` = `32.8 min` elapsed, `0` crashes/errors). Run uninterrupted `soak_2hour.ps1 -DurationMinutes 120` until `SOAK_COMPLETE` at `>= 7200 s`.
- [ ] **4. Authenticode Code Signing (`BLOCKED`)**
  - Official `signtool.exe` is now installed (`D:\Aakesh\Tools\WinSDKBuildTools\bin\10.0.28000.0\x64\signtool.exe`); status remains `NotSigned` / `BLOCKED` until a legitimate CA-issued OV/EV certificate is provided to run `scripts/sign_release.ps1 -Thumbprint <SHA1>` (never self-signed).

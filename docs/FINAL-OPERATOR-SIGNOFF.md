# FF Launcher — Final Operator Sign-Off Runbook (`v0.1.0-rc`)

**Project Directory:** `D:\Aakesh\H-Launcher`  
**Release Candidate Tag:** `v0.1.0-rc`  
**Verified Baseline Commit:** `8e7e61e6bd33037726fe0bcf4b3cda499a112f7d`  
**Scope:** Desktop shell (`FF Launcher`), Windows 11 x64 (`NotSigned` pre-release)

> **Policy:** Do not mark any manual check `PASSED` until actual human execution evidence or logs are captured. Keep **Authenticode Production Signing** and **Free Fire / Free Fire MAX Compatibility** marked `BLOCKED` until their external prerequisites exist.

---

## 1. Pre-Test Safety Checks

Run this non-destructive check in normal PowerShell before starting manual testing to confirm release hashes, backups, free disk space, and port `5554` availability:

```powershell
$db = "$env:LOCALAPPDATA\FFLauncher\data\ff_launcher.sqlite"
Write-Host "DB_EXISTS=$(Test-Path $db)"
if (Test-Path $db) { Write-Host "DB_SHA256=$((Get-FileHash $db -Algorithm SHA256).Hash)" }
Write-Host "BACKUP_EXISTS=$(Test-Path 'D:\Aakesh\Backups\FFLauncher-pre-phase09-2026-12-12')"
Write-Host "DISK_D_FREE_GB=$([Math]::Round((Get-PSDrive D).Free/1GB, 2))"
Write-Host "PORT_5554_LISTENERS=$((Get-NetTCPConnection -LocalPort 5554 -ErrorAction SilentlyContinue).Count)"
Write-Host "ACTIVE_PROCS=$((Get-Process -Name 'ff-launcher-desktop','qemu-system-x86_64*','emulator*' -ErrorAction SilentlyContinue).Count)"
Get-FileHash `
  "D:\Aakesh\H-Launcher\release\v0.1.0-rc\FF Launcher_0.1.0_x64_en-US.msi", `
  "D:\Aakesh\H-Launcher\release\v0.1.0-rc\FF Launcher_0.1.0_x64-setup.exe", `
  "D:\Aakesh\H-Launcher\target\release\ff-launcher-desktop.exe" `
  -Algorithm SHA256 | Select-Object @{n='File';e={Split-Path $_.Path -Leaf}}, Hash
```

**Verified Pre-Test Baseline (`2026-12-13`):**
- User SQLite DB: `DB_EXISTS=True`, `4,096` B, SHA-256 `1FE8F6113488865C546D2FAA55B21482662CE4BE19D4F505EEEFA09BC3131489`
- Pre-Phase 09 Backup: `D:\Aakesh\Backups\FFLauncher-pre-phase09-2026-12-12` (`84` files)
- `D:\` Free Space: `150.57 GB` | `PORT_5554_LISTENERS=0` | `ACTIVE_PROCS=0`
- Preserved RC Release Hashes:
  - `FF Launcher_0.1.0_x64_en-US.msi`: `30FBAA6A3B8BECC554ECDFEEEDEC8BEEE8E64DF4333ACE494CB511E8B48C2587` (`NotSigned`)
  - `FF Launcher_0.1.0_x64-setup.exe`: `12250329EB3E5625EC6F1EA1F6110D0DAA51856BDADA513B4B8515011700632A` (`NotSigned`)
  - `ff-launcher-desktop.exe`: `DDECD2596F34E25FFB174720CA771B36DD6F96F9D843C03B639E2D6C2FF84FD6` (`NotSigned`)

---

## 2. Narrator / NVDA Accessibility Checklist

Start **Windows Narrator** (`Win + Ctrl + Enter`) or **NVDA** (optionally enable NVDA **Tools -> Speech Viewer** to capture spoken output). Launch `D:\Aakesh\H-Launcher\target\release\ff-launcher-desktop.exe`.

| # | Area | Exact Action | Expected Spoken / Keyboard Behavior | Record Result |
|---|---|---|---|---|
| 1 | **Skip Link** | Press `Tab` once immediately after window opens; press `Enter`. | Focus lands on `"Skip to main content"` link and moves focus into `<main id="main-content">`. | `PASSED / FAILED` |
| 2 | **9-View Sidebar & `aria-current="page"`** | `Tab` / `Shift+Tab` through `Dashboard`, `FF Store`, `My Games`, `Downloads`, `Controls`, `FF Runtime`, `Performance`, `Settings`, `Account`; activate each with `Enter`. | Every nav button reads its clear label; active view announces `"current page"` (`aria-current="page"`). | `PASSED / FAILED` |
| 3 | **Dashboard** | Move through Runtime action controls (`START`, `STOP`, `RESTART`, `Open Display`, `Fullscreen`) and summary cards. | All icon buttons announce clear accessible names (`"Start Android runtime"`, etc.); no unlabeled controls. | `PASSED / FAILED` |
| 4 | **FF Store & Downloads (Alerts & Progress)** | Search catalogue in `FF Store`; test inspecting an invalid APK path in `Downloads` and observe any active download bar. | Invalid path/failure announces via `role="alert"`; progress bar exposes `role="progressbar"` with current percentage/range; no status uses color alone. | `PASSED / FAILED` |
| 5 | **Two-Step Confirmation Controls (`Downloads` & `My Games`)** | Trigger an install (`Downloads` / `FF Store`) or uninstall (`My Games`) confirmation step via keyboard. | Confirmation buttons (`Confirm Install` / `Cancel` / `Uninstall`) receive focus cleanly and announce distinct, unambiguous labels. | `PASSED / FAILED` |
| 6 | **Controls Arrow-Key Pin Navigation** | Navigate to `Controls`, focus an interactive key-overlay pin button, and press Arrow keys (`Left`/`Right`/`Up`/`Down`). | Coordinates update on Arrow press without mouse drag; focus ring remains visible on the pin and selects its binding row. | `PASSED / FAILED` |
| 7 | **FF Runtime** | Tab across Runtime status cards, diagnostic probe button, and configuration presets. | Preset toggle announces pressed/selected state (`aria-pressed`); runtime telemetry readouts remain clear and honest. | `PASSED / FAILED` |
| 8 | **Save-Status Announcements (`Performance`, `Settings`, `Account`)** | On `Performance`, `Settings`, and `Account`, trigger Save (`Save Custom Profile`, `Save Settings`, `Save Guest Name`). | Confirmation/validation feedback announces automatically via `aria-live="polite"` or `role="alert"`. | `PASSED / FAILED` |
| 9 | **Mobile Drawer & `Escape` Focus Restoration** | Narrow viewport (`< 768 CSS px`, e.g., at `200%` DPI `1024x680`), activate `"Open navigation"`, verify `"Close navigation menu"` focus, then press `Escape`. | Drawer closes cleanly on `Escape` and focus returns directly to `"Open navigation"`. | `PASSED / FAILED` |

---

## 3. 200% Windows Display Scaling Checklist

Before testing: Open **Windows Settings -> System -> Display -> Scale** and set scaling manually to **`200%`** (recommended on a `1920x1080`+ monitor). Save screenshots (`Win + Shift + S`) into **`D:\Aakesh\Backups\dpi-200-evidence\`**.

Test every view at **both** `1280x800` physical (`640x400 CSS px`) and constrained minimum `1024x680` physical (`512x340 CSS px`):

| View | `1280x800` @ 200% Checks | `1024x680` @ 200% Checks | Screenshot Saved |
|---|---|---|---|
| **1. Dashboard** | Header pills wrap cleanly (`min-h-14 flex-wrap`), cards stack without clipping | `Open navigation` button visible; main vertical scroll reaches all cards & runtime buttons | `dashboard-200.png` |
| **2. FF Store** | Search input, category filter pills, and detail panel readable without overlap | No horizontal overflow on game cards, install buttons, or confirmation controls | `store-200.png` |
| **3. My Games** | Library cards align cleanly; Play/Stop/Uninstall buttons do not clip | Card badges wrap cleanly; zero overlapping labels or clipped text | `my-games-200.png` |
| **4. Downloads** | Download queue cards, pause/cancel/install buttons, and APK import drop/picker readable | Progress bars stay within card bounds; alert banners wrap without horizontal scrollbar | `downloads-200.png` |
| **5. Controls** | Keybinding grid (`flex-wrap`), sliders, and 16:9 canvas remain usable | All 18 inputs/combos and canvas pins fit cleanly with vertical scroll | `controls-200.png` |
| **6. FF Runtime** | Presets, ADB/QMP diagnostics, and VM controls wrap cleanly | Cards collapse to single column; no button labels truncated at right edge | `runtime-200.png` |
| **7. Performance** | Profile selector cards, live CPU/RAM cards, and Custom inputs align cleanly | Sliders/inputs/apply button reachable without clipped right borders | `performance-200.png` |
| **8. Settings** | Dropdown, checkboxes, paths, and Save button readable without overlap | Labels wrap cleanly; modals/alerts remain fully visible inside viewport | `settings-200.png` |
| **9. Account** | Guest profile form, note banner, and Save button clear at `200%` scale | Zero horizontal overflow; save confirmation banner stays inside viewport | `account-200.png` |

*(Also verify mobile drawer modal open/close at `1024x680 @ 200%` since `512 CSS px < 768 CSS px` renders the mobile drawer instead of the docked sidebar.)*

---

## 4. Elevated PerMachine MSI Verification Instructions

> **Safety Rule:** Run in an **Administrator PowerShell** prompt (recommended inside a clean disposable Windows 11 x64 test VM; if tested on your host PC, do not delete `%LOCALAPPDATA%\FFLauncher\data\ff_launcher.sqlite`).

### Pre-Check (Standard PowerShell, Non-Elevated)
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\verify_msi_permachine.ps1" -ExpectedSha256 "30fbaa6a3b8becc554ecdfeeedec8beee8e64df4333ace494cb511e8b48c2587" -CheckOnly
```

### Elevated Execution (Run as Administrator PowerShell)
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\verify_msi_permachine.ps1" -ExpectedSha256 "30fbaa6a3b8becc554ecdfeeedec8beee8e64df4333ace494cb511e8b48c2587"
```

**What this script executes and checks:**
1. Verifies exact MSI SHA-256 (`30fbaa6a...`) and Administrator elevation (`IS_ADMINISTRATOR=True`).
2. Captures baseline SHA-256 of `%LOCALAPPDATA%\FFLauncher\data\ff_launcher.sqlite`.
3. Runs fresh silent PerMachine install (`msiexec.exe /i ... /qn /l*v msi_install.log`) -> checks `C:\Program Files\FF Launcher\ff-launcher-desktop.exe`, All-Users Start Menu shortcut (`%ProgramData%\Microsoft\Windows\Start Menu\Programs\FF Launcher\FF Launcher.lnk`), and Desktop shortcut (`%PUBLIC%\Desktop\FF Launcher.lnk` / `%USERPROFILE%\Desktop\FF Launcher.lnk`).
4. Launches `C:\Program Files\FF Launcher\ff-launcher-desktop.exe`, waits 4 seconds to confirm live window/process startup & clean DB compatibility, then terminates cleanly before repair.
5. Runs MSI reinstall/repair (`msiexec.exe /fa ... /qn /l*v msi_reinstall_repair.log`).
6. Runs MSI uninstall (`msiexec.exe /x ... /qn /l*v msi_uninstall.log`) -> verifies `C:\Program Files\FF Launcher\ff-launcher-desktop.exe` and Start Menu shortcut are removed cleanly.
7. Confirms post-uninstall `%LOCALAPPDATA%\FFLauncher\data\ff_launcher.sqlite` SHA-256 matches `USER_DB_BEFORE`.

**Additional Manual Checks During Elevated Testing:**
- Visually double-click the installed **Start Menu** and **Desktop** shortcuts before uninstalling to verify normal interactive launch (`WebView2` runtime check succeeds cleanly).
- *Note on Major Upgrade Testing:* `FF Launcher_0.1.0_x64_en-US.msi` has `UpgradeCode="e6ca68d5-24bb-58c8-97ef-dd70f049a9f6"` and `<MajorUpgrade Schedule="afterInstallInitialize" AllowDowngrades="yes" />`. Testing an actual version-to-version **Upgrade** (e.g., `0.1.0 -> 0.2.0`) requires a higher-version MSI build; mark same-release upgrade as `NOT TESTED` unless a prior-version baseline MSI is installed first.

---

## 5. Full 120-Minute Soak Test Instructions

**Preconditions:**
- Confirm no competing emulator/launcher holds port `5554` (`PORT_5554_LISTENERS=0`, `ACTIVE_PROCS=0`).
- Connect host PC to AC power and temporarily disable unattended Windows sleep so the 120-minute run completes continuously.

**Operator Command:**
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\soak_2hour.ps1" -DurationMinutes 120
```

**How to share results for final analysis after completion:**
1. Locate the newest `.csv` and `.log` pair in `D:\Aakesh\Backups\soak-logs\` (`soak-YYYYMMDD-HHMMSS.csv` and `soak-YYYYMMDD-HHMMSS.log`).
2. Share the `.log` tail + full `.csv` (or upload/paste the file paths and contents) so we can analyze:
   - Total elapsed duration (`>= 7200` seconds) and total cycle count
   - `desktop_open_ms` and `desktop_ws_mb` min/max/trend for memory leaks
   - `host_free_ram_mb` and `disk_d_free_mb` stability
   - Consistent `db_sha256` (`1FE8F611...`) across every cycle
   - `stray_procs=NONE` on every cycle (confirming zero leaked QEMU/emulator processes)

---

## 6. Expected Success Output

- **Narrator / NVDA:** Clear spoken control names across all 9 views, Skip link works, `current page` announced, alerts & progressbars announced, pin nudging moves pins on Arrow keys, save banners announce, and `Escape` restores focus cleanly.
- **200% DPI:** Zero clipped header controls/buttons, zero horizontal scrollbars, crisp drawer navigation at `1024x680 @ 200%`, screenshots captured cleanly for all 9 views.
- **Elevated MSI:**
  - `MSI_INSTALL=PASS (exit=0, exe=C:\Program Files\FF Launcher\ff-launcher-desktop.exe, start_menu=True, desktop_shortcut=True)`
  - `MSI_LAUNCH=PASS` | `MSI_REINSTALL=PASS (exit=0)` | `MSI_UNINSTALL=PASS (exit=0, ..., shortcuts_removed=true)`
  - Matching `USER_DB_BEFORE` / `USER_DB_AFTER`, ending with **`PERMACHINE_MSI_ALL_CHECKS=PASS`** (`exit 0`).
- **120-Minute Soak:**
  - Every row in `soak-*.csv` records `status=PASS`, `stray_procs=NONE`, identical `db_sha256`, stable `desktop_ws_mb` (~`37–55 MB`), and final log line **`SOAK_COMPLETE cycles=<N> elapsed_sec=<>=7200> csv=...`** (`exit 0`).

---

## 7. Failure Indicators

- **Accessibility / 200% DPI Failure:** Any unlabeled control (`"button"` with no text), focus trapped inside or behind drawer, `Escape` failing to restore focus to `"Open navigation"`, overlapping cards, truncated buttons, or horizontal scrollbar appearing inside `<main>`.
- **MSI Verification Failure:** Script exits with code `2` (shell not elevated), non-zero `msiexec` exit code (`1603`, `1618`, `1619`), missing installed binary or Start Menu/Desktop shortcut, app crash during 4s launch check, leftover binary/shortcuts after `/x`, or unexpected SQLite DB deletion/corruption.
- **Soak Failure:** Any `SOAK_FAIL` line (`desktop failed to open window`, `desktop failed graceful exit`, `crate tests failed`, `phase07_performance_e2e failed`, or `stray processes remained` after 30s teardown poll), monotonic steady rise in `desktop_ws_mb` across cycles, or non-zero script exit code.

---

## 8. Evidence Folder Locations

| Evidence Type | Exact Path |
|---|---|
| **200% DPI Screenshots** | `D:\Aakesh\Backups\dpi-200-evidence\` |
| **Elevated MSI Logs** | `D:\Aakesh\Backups\msi-verification-logs\` (`msi_install.log`, `msi_reinstall_repair.log`, `msi_uninstall.log`) |
| **120-Minute Soak Logs & CSV** | `D:\Aakesh\Backups\soak-logs\` (`soak-YYYYMMDD-HHMMSS.csv`, `soak-YYYYMMDD-HHMMSS.log`) |
| **Automated UIA Audit Output** | `D:\Aakesh\Backups\uia-audit-latest.txt` |
| **Preserved DB & Runtime Backup** | `D:\Aakesh\Backups\FFLauncher-pre-phase09-2026-12-12\` |

---

## 9. Operator Sign-Off Result Template

Fill in the `Status`, `Evidence / Log File`, and `Notes` columns after running each manual check, then share back for final verification and status updates.

*Allowed statuses:* `PASSED`, `FAILED`, `NOT TESTED`, `BLOCKED`

| Gate / Check | Status | Evidence / Log File | Operator Notes |
|---|---|---|---|
| **1. Windows Narrator / NVDA Traversal (All 9 Views)** | `NOT TESTED` | *Narrator/NVDA notes or Speech Viewer excerpt* | |
| **2. 200% Windows Display Scaling (`1280x800` & `1024x680`)** | `NOT TESTED` | `D:\Aakesh\Backups\dpi-200-evidence\*.png` | |
| **3a. Elevated PerMachine MSI (`install / launch / repair / uninstall`)** | `NOT TESTED` | `D:\Aakesh\Backups\msi-verification-logs\` | |
| **3b. MSI Upgrade Over Existing Prior Version** | `NOT TESTED` | *N/A unless installing over older release* | |
| **4. Continuous 120-Minute Soak Test (`soak_2hour.ps1`)** | `NOT TESTED` | `D:\Aakesh\Backups\soak-logs\soak-*.csv` & `.log` | |
| **5. Production Authenticode Signing (`OV/EV + signtool.exe`)** | `BLOCKED` | *Blocked: no CA OV/EV cert or `signtool.exe` installed (`NotSigned`)* | Requires CA OV/EV certificate & Windows SDK Signing Tools |
| **6. Free Fire / Free Fire MAX & Google Play Integration** | `BLOCKED` | *Blocked: ARM64-only app vs pure `x86_64` AOSP 14 (`ro.dalvik.vm.native.bridge=0`), zero GMS* | Requires authorized ARM64 translation & licensed GMS |

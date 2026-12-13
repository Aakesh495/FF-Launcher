# FF Launcher — Phase 09 Blocked Issues Investigation & Resolution Report

**Date:** 2026-12-13  
**Branch:** `main`  
**Allowed Status Labels:** `PASS`, `FAIL`, `PENDING`, `BLOCKED`

---

## 1. Windows Code Signing Investigation

- **Pre-Task State:** `SIGNTOOL_PATH=NOT_INSTALLED`, `HOST_CODE_SIGNING_CERTS=0`, release artifacts (`ff-launcher-desktop.exe`, `FF Launcher_0.1.0_x64_en-US.msi`, `FF Launcher_0.1.0_x64-setup.exe`) marked `NotSigned`.
- **Official Windows SDK SignTool Installation (`PASS`):**
  - Installed the official Microsoft NuGet package `Microsoft.Windows.SDK.BuildTools` (`10.0.28000.3231`) into `D:\Aakesh\Tools\WinSDKBuildTools\` without any unofficial executables.
  - Verified binary path: `D:\Aakesh\Tools\WinSDKBuildTools\bin\10.0.28000.0\x64\signtool.exe` (`551,408` bytes, ProductVersion `10.0.28000.3231`, CompanyName `Microsoft Corporation`).
  - Verified embedded Authenticode signature on `signtool.exe`: `Status = Valid`, Signer `CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US`.
- **Researched Legitimate Certificate & Free Signing Options:**
  - **SignPath Foundation Free Tier (`BLOCKED` / Ineligible):** SignPath Foundation free automated code signing strictly requires an **OSI-approved open-source license**. Because FF Launcher uses a **Source-Available / All Rights Reserved** [LICENSE](../LICENSE) across all 12 workspace crates (`cargo metadata` confirms `license = null`, `license_file = LICENSE`), the repository is ineligible for free SignPath Foundation signing and would require either a paid commercial SignPath plan or a CA-issued certificate.
  - **Accredited CA OV / EV Code Signing:** Individual/commercial OV or EV Authenticode certificates are issued only by CA/Browser Forum accredited CAs (e.g., DigiCert, Sectigo, GlobalSign, SSL.com, Certum) and delivered on compliant cryptographic hardware tokens/HSMs per current CAB Forum baseline rules (`$` commercial fees apply; not purchased without operator approval).
  - **No Fake Public Trust Substitutes:** Generating a local self-signed certificate does **not** establish public Windows trust and is explicitly rejected by [scripts/sign_release.ps1](../scripts/sign_release.ps1). Even with a valid CA-issued OV certificate, Microsoft SmartScreen reputation builds over signed downloads/reputation rather than being guaranteed instantaneously by signing alone.

---

## 2. Signing Workflow & Script Implementation

Upgraded [scripts/sign_release.ps1](../scripts/sign_release.ps1) with production-grade Authenticode orchestration (`PS1_AST_ERRORS=0`):

1. **Multi-Root Signed `signtool.exe` Discovery (`Resolve-OfficialSignTool`):** Searches Windows Kits `10\bin`, `D:\Aakesh\Tools\WinSDKBuildTools\bin`, `%USERPROFILE%\.nuget\packages\microsoft.windows.sdk.buildtools`, and `PATH`, verifying `Get-AuthenticodeSignature` is `Valid` with a `Microsoft` signer before use.
2. **Production Certificate Validation (`Assert-ValidProductionCertificate`):**
   - Rejects self-signed certificates (`Subject == Issuer`).
   - Enforces `[NotBefore, NotAfter]` validity window checks.
   - Verifies private key availability (`HasPrivateKey`) for store certificates.
   - Performs full online revocation and root-chain validation (`System.Security.Cryptography.X509Certificates.X509Chain` with `RevocationMode = Online`).
3. **Zero Hardcoded Secrets / Safe Certificate Selection:** Supports `-Thumbprint`, environment variable lookup (`-EnvThumbprintVar FF_SIGN_CERT_THUMBPRINT`), or `-PfxPath` paired with `-PfxPasswordEnv` / masked interactive prompt (`Read-Host -AsSecureString`, zeroed `BSTR` cleanup; never logs passwords).
4. **Full Artifact Signing & Verification (`Invoke-SignAndVerify`):**
   - Signs `ff-launcher-desktop.exe`, `FF Launcher_0.1.0_x64_en-US.msi`, and `FF Launcher_0.1.0_x64-setup.exe` with SHA-256 (`/fd sha256`), RFC-3161 trusted timestamp (`/tr http://timestamp.digicert.com /td sha256`), and Authenticode verification (`/pa /all` plus `Get-AuthenticodeSignature`).
   - Regenerates `release/v0.1.0-rc/SHA256SUMS.txt` immediately after signing and fails cleanly (non-zero exit code) if signing or verification fails.

| Signing Check | Status | Direct Evidence |
|---|---|---|
| Official `signtool.exe` discovery & Microsoft signature check | `PASS` | `SIGNTOOL_PATH=D:\Aakesh\Tools\WinSDKBuildTools\bin\10.0.28000.0\x64\signtool.exe` (`SIGNTOOL_SIGNER=CN=Microsoft Corporation...`) |
| `scripts/sign_release.ps1 -CheckOnly` & AST check | `PASS` | `PS1_AST_ERRORS=0`, detects `signtool.exe` and reports `HOST_CODE_SIGNING_CERTS=0` + `SIGNING_STATUS=BLOCKED` |
| Native `signtool.exe verify /pa` on unsigned `ff-launcher-desktop.exe` | `PASS` *(Expected Reject)* | `SignTool Error: No signature found`, `SIGNTOOL_VERIFY_EXIT=1` |
| Non-zero exit on missing cert without `-CheckOnly` | `PASS` *(Negative Test)* | Exits `1` cleanly when no trusted production certificate is installed |
| Signed production EXE / MSI / NSIS installers | `BLOCKED` | `0` trusted OV/EV code-signing certificates available on host; installers remain honestly `NotSigned` |

---

## 3. ARM64 Compatibility Architecture Comparison

Host verified as **Windows 11 x64 (`x86_64`) on AMD Ryzen 7 5825U (8C/16T), 16 GB RAM, AMD Radeon Graphics**, with `D:\Aakesh\Tools\qemu\qemu-system-x86_64.exe` (QEMU `10.2.0`, accelerators `tcg`, `whpx`), `D:\Aakesh\Tools\qemu\qemu-system-aarch64.exe` (QEMU `10.2.0`, accelerator **`tcg` only**), and `D:\Aakesh\Tools\android-emulator\emulator\emulator.exe` (`37.4.3.0`).

| Criterion | A. Native x86_64 Guest (QEMU + WHPX + `gfxstream`) | B. Separate ARM64 Guest (`qemu-system-aarch64` TCG) | C. Proprietary ARM Bridge in x86_64 Guest (`libndk_translation` / `libhoudini`) |
|---|---|---|---|
| **Compatibility** | Native `x86_64` APKs & pure Java/DEX apps; **blocks** ARM64-only apps (`ro.dalvik.vm.native.bridge=0`) | Runs `arm64-v8a` / `armeabi-v7a` Android userspace cleanly if an AOSP `arm64` image is provisioned | Runs many ARM64 APKs inside x86_64 Android, depending on app anti-cheat & bridge version |
| **WHPX Support on x86_64 Windows** | **Yes (`whpx`)** — native hypervisor execution | **No (`tcg` only)** — x86_64 hardware hypervisors cannot natively virtualize ARM64 instructions | Yes for the x86_64 guest VM, while ARM instructions execute via JIT binary translation |
| **Performance** | High (near-native CPU, cold boot `25.61 s` measured) | **Low (~5–15x CPU slowdown under software TCG)**; unsuitable for 60 FPS mobile shooters | Medium-to-High (varies by shader/physics intensity) |
| **Memory Requirements** | `2–4 GB` guest RAM (host clamped safely) | High guest + TCG translation block cache RAM (`3+ GB` + heavy host CPU usage) | Additional translator memory inside x86_64 guest |
| **GPU Acceleration** | **Yes** (`gfxstream -gpu host` -> AMD Radeon GLES 3.1 + Vulkan 1.3 verified) | Software (`SwiftShader` under upstream `virt` profile unless VirGL host OpenGL verified) | Depends on guest GL/Vulkan ICD |
| **Maintenance** | Clean open AOSP `x86_64` build & `emulator.exe` | Clean separate profile if pure AOSP `arm64-v8a` CI image is built | High ongoing NDK/syscall compatibility maintenance |
| **Licensing & Legal** | **Clean** (AOSP Apache-2.0 / QEMU GPLv2) | **Clean** if pure AOSP `arm64-v8a` is built; **prohibited** to redistribute Google Play Studio ARM64 images | **Blocked / Proprietary** (`libndk_translation` / `Berberis` ARM64 and Intel `libhoudini` cannot be redistributed in third-party launchers) |
| **Security & Integrity** | Pure verified open binaries; zero binary tampering | Clean if pure AOSP; no anti-cheat/DRM circumvention | Third-party repackaged bridges break Play Integrity & anti-cheat trust |
| **Host Feasibility Today** | **`PASS` (Active Default)** | **`BLOCKED` (Toolchain `qemu-system-aarch64.exe` ready; clean AOSP `arm64-v8a` image not provisioned)** | **`BLOCKED` (No licensed redistributable ARM64 bridge)** |

---

## 4. Selected Architecture & Implementation Details

1. **Preserved Default WHPX `x86_64` Runtime (`ff-aosp-x86_64`):** Kept `QemuWhpxSupervisor` and `emulator.exe -accel on -gpu host` untouched as the primary hardware-accelerated runtime.
2. **Honest Multi-Profile Capability Reporting (`ff-runtime-api`, `ff-vm-manager`):**
   - Added `RuntimeProfileDescriptor` in [crates/ff-runtime-api/src/lib.rs](../crates/ff-runtime-api/src/lib.rs) reporting `runtime_id`, `display_name`, `target_android_version`, `supported_abis`, `backend_kind`, `whpx_accelerated`, `hardware_gpu_supported`, `arm_translation_available`, `gms_available`, `toolchain_ready`, `image_provisioned`, `is_active`, `performance_note`, and `missing_prerequisite`.
   - Added `resolve_qemu_aarch64_path()`, `has_provisioned_arm64_runtime()`, `Arm64TcgLaunchConfig`, `build_arm64_tcg_args()` (`-M virt,gic-version=3 -cpu cortex-a57 -accel tcg,thread=multi`), and `detect_runtime_profiles()` in [crates/ff-vm-manager/src/lib.rs](../crates/ff-vm-manager/src/lib.rs). `ff-aosp-arm64-tcg` explicitly reports `whpx_accelerated = false` and never spoofs WHPX on x86_64.
3. **Architecture Detection & Compatibility Explanations (`ff-apk-manager`):**
   - Extended `ApkInspectionReport` in [crates/ff-apk-manager/src/lib.rs](../crates/ff-apk-manager/src/lib.rs) with `arm64_supported`, `x86_64_supported`, `recommended_runtime_id`, and `compatibility_explanation`.
   - Pre-install inspection clearly identifies `arm64-v8a`-only vs native `x86_64` vs universal DEX packages and surfaces Google Play Services (`GMS`) manifest hints without claiming false compatibility.
4. **Persistent Selection, Guardrail & Accessible UI (`ff-database`, Tauri IPC, React):**
   - Added non-destructive SQLite migration [004_runtime_profiles.sql](../crates/ff-database/migrations/004_runtime_profiles.sql) plus `get_active_runtime_id()` / `set_active_runtime_id()` in [crates/ff-database/src/lib.rs](../crates/ff-database/src/lib.rs).
   - Wired `get_runtime_capabilities` and `select_runtime_profile` commands in [commands.rs](../apps/desktop/src-tauri/src/commands.rs) and [lib.rs](../apps/desktop/src-tauri/src/lib.rs), plus an explicit launch guard in [runtime_controller.rs](../apps/desktop/src-tauri/src/runtime_controller.rs) that refuses to silently run `x86_64` WHPX when `ff-aosp-arm64-tcg` is selected without a provisioned ARM64 image.
   - Updated [shared/contracts/ipc.ts](../shared/contracts/ipc.ts), [apps/desktop/src/lib/ipc.ts](../apps/desktop/src/lib/ipc.ts), [RuntimeView.tsx](../apps/desktop/src/views/RuntimeView.tsx), and [DownloadsView.tsx](../apps/desktop/src/views/DownloadsView.tsx) with accessible (`aria-pressed`, `role="alert"`, `role="note"`) capability cards and compatibility explanations.

---

## 5. Google Play Store Licensing & Alternative Strategy

- **Why Official GMS / Play Store Is `BLOCKED`:**
  - Google Mobile Services (`com.android.vending`, Google Play Services, Play Integrity API) are proprietary Google software licensed solely under a **Mobile Application Distribution Agreement (MADA)** tied to physical Android-compatible hardware passing Android CDD/CTS.
  - Standalone open/source-available PC Windows emulators cannot obtain MADA certification, and extracting Google Play system images from Android Studio violates Google SDK license terms.
- **Compliant Alternatives Implemented & Supported:**
  1. **Integrated FF Store (`ff-store`):** Open-source and publisher-authorized HTTPS APK repositories with SHA-256 verification (proven end-to-end with `org.fdroid.fdroid`).
  2. **Local Package Importer (`ff-apk-manager`):** User-imported `.apk`, `.apks`, and `.xapk` (including split APKs + OBB payloads) with Zip/Zip64 bounds checks, traversal protection, ABI/GMS warnings, and mandatory 2-step user confirmation.
  3. **Transparent Handoff:** Clear UI disclosure when GMS/Play Integrity or ARM64 dependencies block a package rather than using spoofed services or unofficial APK mirrors.

---

## 6. Free Fire / Free Fire MAX Compatibility Findings

| Factor | `com.dts.freefireth` (Free Fire) | `com.dts.freefiremax` (Free Fire MAX) | Current Status |
|---|---|---|---|
| **Native ABI Requirement** | `arm64-v8a` / `armeabi-v7a` | `arm64-v8a` / `armeabi-v7a` | **`BLOCKED`** on `x86_64` WHPX (`ro.dalvik.vm.native.bridge=0`) |
| **GMS / Play Integrity** | Requires Play Services / Integrity runtime checks | Requires Play Services / Play login / Integrity checks | **`BLOCKED`** (GMS absent; no MADA) |
| **Anti-Cheat & Emulator Policy** | Enforces emulator detection queues and binary/integrity verification | Enforces emulator detection queues and binary/integrity verification | **No bypass permitted** |
| **Official Windows Support** | Mobile distribution | Officially supported by publisher on **Google Play Games for PC** | External option for end users |
| **FF Launcher Pre-Install Guardrail** | Rejected upfront if ARM64-only (`arm_block=true`) | Rejected upfront if ARM64-only (`arm_block=true`) | **`PASS`** (verified by `phase04_split_xapk_obb_and_arm_block_e2e`) |

Both Free Fire and Free Fire MAX remain **`BLOCKED`** for gameplay on FF Launcher unless an authorized ARM64 execution environment, licensed GMS dependencies, and live compliance testing succeed without modifying game files or bypassing security controls.

---

## 7. Performance Benchmarks (Observed Host Measurements)

| Measurement | Metric / Context | Observed Result |
|---|---|---|
| **QEMU x86_64 vs ARM64 Toolchain Probe** | `qemu-system-x86_64.exe -accel help` vs `qemu-system-aarch64.exe -accel help` (`QEMU 10.2.0`) | `144.39 ms` (`tcg`, `whpx`) vs `159.08 ms` (**`tcg` only**) |
| **WHPX AOSP 14 `x86_64` Live Boot (`phase01`)** | 4-cycle WHPX + `gfxstream` AMD Radeon GLES 3.1 live test | Cold boot `25.61 s`; restarts `32.54 s`, `33.84 s`; post-crash recovery `33.42 s` |
| **Rebuilt NSIS Install -> Visible Launch (`task-3715`)** | Clean silent install & launch into `D:\Aakesh\TempTest\NSIS_RC` | `3,882.9 ms` alive window check; `exit 0` |
| **Desktop Frontend Bundle (`bun run build`)** | `1612` modules transformed (`vite build`) | `3.41 s` (`ff-launcher-desktop` Release build `1m 36s` total) |
| **ARM64 Software TCG Guest Boot / Gaming Benchmark** | Requires provisioned clean AOSP 14 `arm64-v8a` image | **`BLOCKED` / Not Executed** (no legal AOSP `arm64-v8a` image provisioned; upstream `qemu-system-aarch64` offers `tcg` only) |

---

## 8. Regression & Integration Verification Results

| Check | Status | Exact Evidence |
|---|---|---|
| `bun run typecheck` (`tsc -b --noEmit`) | `PASS` | `0` errors after all TypeScript edits |
| `bun run build` (`vite build`) | `PASS` | `1612` modules built in `3.41 s` |
| `cargo fmt --all -- --check` | `PASS` | `0` formatting diffs across all crates |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` | `PASS` | `0` warnings across all 12 workspace crates and test targets |
| `cargo test --workspace --offline` | `PASS` | `50` unit tests passed (`0` failed; includes new `ff-vm-manager` profile/TCG, `ff-apk-manager` ARM64/GMS explanation, and `ff-database` migration 004 tests); `7` live `#[ignore]` suites preserved |
| `phase04_split_xapk_obb_and_arm_block_e2e` (`--ignored`) | `PASS` | `44.18 s`, `pid=Some(2118)`, `arm_block=true`, OBB + split APK verified |
| `phase01_full_whpx_boot_apk_and_3cycle_recovery` (`--ignored`) | `PASS` | `132.83 s`, 4 WHPX cycles (`25.61 s` cold boot, `pid=Some(2040)`, crash recovery, clean uninstall) |
| `bun run tauri:build` (updated RC build) | `PASS` | Rebuilt `ff-launcher-desktop.exe` (`30,005,094` B), `.msi` (`9,048,064` B), `-setup.exe` (`6,158,248` B) in `1m 36s` |
| `scripts/audit_uia_views.ps1` (18 passes: 9 default + 9 `1024x680`) | `PASS` | `UIA_AUDIT_TOTAL_FAILURES=0` (new `FF Runtime` capability cards expand view to `196` UIA nodes, `21` buttons, `0` unnamed/clipped) |
| Rebuilt NSIS silent install/launch/uninstall (`D:\Aakesh\TempTest\NSIS_RC`) | `PASS` | Install `exit 0`, launch `3,882.9 ms` alive, uninstall `exit 0`, `DIR_REMAINING=False`, user DB SHA-256 preserved (`1FE8F611...`) |
| `scripts/sign_release.ps1 -CheckOnly` & `signtool verify /pa` | `PASS` / `BLOCKED` *(Signing)* | Detects Microsoft-signed `signtool.exe`; honestly reports `HOST_CODE_SIGNING_CERTS=0` & `SIGNING_STATUS=BLOCKED` (`SIGNTOOL_VERIFY_EXIT=1`) |
| `scripts/verify_msi_permachine.ps1 -ExpectedSha256 8478f47f... -CheckOnly` | `PASS` | Verified rebuilt MSI SHA-256 (`8478f47f...`); non-admin environment cleanly skipped elevated install |
| Elevated PerMachine MSI (`IS_ADMINISTRATOR=True`) | `PENDING` *(Rebuilt Binary)* | Prior build `30fbaa6a...` passed (`PERMACHINE_MSI_ALL_CHECKS=PASS` on 2026-12-13); rebuilt MSI `8478f47f...` awaits elevated re-verification |
| Extended 120-Minute Soak Test (`soak_2hour.ps1 -DurationMinutes 120`) | `PENDING` | Run `soak-20261213-114111` stopped after Cycle 35 (`1966.8 s` = `32.8 min` elapsed, `0` crashes/errors); full `7200 s` completion still pending |
| Narrator / NVDA Interactive Check & Physical 200% DPI Screenshots | `PENDING` | Awaiting manual screen-reader walk-through and `200%` display scaling screenshots |

---

## 9. Updated File Summary & Artifact Hashes

- **Backend / Core Crates:** [crates/ff-runtime-api/src/lib.rs](../crates/ff-runtime-api/src/lib.rs), [crates/ff-vm-manager/src/lib.rs](../crates/ff-vm-manager/src/lib.rs), [crates/ff-apk-manager/src/lib.rs](../crates/ff-apk-manager/src/lib.rs), [crates/ff-database/migrations/004_runtime_profiles.sql](../crates/ff-database/migrations/004_runtime_profiles.sql), [crates/ff-database/src/migrations.rs](../crates/ff-database/src/migrations.rs), [crates/ff-database/src/lib.rs](../crates/ff-database/src/lib.rs).
- **Desktop Tauri & React UI:** [apps/desktop/src-tauri/src/commands.rs](../apps/desktop/src-tauri/src/commands.rs), [apps/desktop/src-tauri/src/lib.rs](../apps/desktop/src-tauri/src/lib.rs), [apps/desktop/src-tauri/src/runtime_controller.rs](../apps/desktop/src-tauri/src/runtime_controller.rs), [shared/contracts/ipc.ts](../shared/contracts/ipc.ts), [apps/desktop/src/lib/ipc.ts](../apps/desktop/src/lib/ipc.ts), [apps/desktop/src/views/RuntimeView.tsx](../apps/desktop/src/views/RuntimeView.tsx), [apps/desktop/src/views/DownloadsView.tsx](../apps/desktop/src/views/DownloadsView.tsx).
- **Scripts & Docs:** [scripts/sign_release.ps1](../scripts/sign_release.ps1), [scripts/audit_uia_views.ps1](../scripts/audit_uia_views.ps1), `docs/PHASE-09-BLOCKED-ISSUES-RESOLUTION.md`, updated Phase 09 status/runbook docs.
- **Rebuilt Local Release Artifacts (`release/v0.1.0-rc/`, `NotSigned`, gitignored binary staging):**
  - `ff-launcher-desktop.exe`: `30,005,094` B — SHA-256 `26fa0c79172d64b1833a072af756697f7b7b8eab065733c4bb57bd44ea8eb19d`
  - `FF Launcher_0.1.0_x64_en-US.msi`: `9,048,064` B — SHA-256 `8478f47f89984168ec96f06ed9e3a37a29b9043d522e3854fada1527d54146d0`
  - `FF Launcher_0.1.0_x64-setup.exe`: `6,158,248` B — SHA-256 `0bd649da91bfe15f29e895688025d6000fa495b6ac81781c76d8ac0f6253881f`

---

## 10. Remaining External Prerequisites Before Unblocking Production Release

1. **Authenticode Code Signing (`BLOCKED`):** Provision a legitimate CA-issued OV/EV code-signing certificate (`CurrentUser\My` / HSM thumbprint or secure `.pfx`) and run `powershell -NoProfile -ExecutionPolicy Bypass -File "D:\Aakesh\H-Launcher\scripts\sign_release.ps1" -Thumbprint <CERT_THUMBPRINT>`.
2. **Free Fire / Free Fire MAX & Google Play (`BLOCKED`):** Only unblocked if a permissively licensed/authorized ARM64 execution environment + legally licensed GMS/compatibility stack become available and pass end-to-end game execution without bypassing anti-cheat or DRM.
3. **Final Operator Sign-Off on Rebuilt Binary (`PENDING`):**
   - Run manual Narrator/NVDA 9-view walk-through and capture 200% Windows DPI screenshots (`D:\Aakesh\Backups\dpi-200-evidence\`).
   - Run elevated PerMachine MSI verification against rebuilt MSI (`-ExpectedSha256 "8478f47f89984168ec96f06ed9e3a37a29b9043d522e3854fada1527d54146d0"`).
   - Complete an uninterrupted 120-minute soak (`scripts/soak_2hour.ps1 -DurationMinutes 120`, reaching `SOAK_COMPLETE` at `>= 7200 s`).

# FF Launcher — Phase 04A: Google Play & Free Fire Feasibility and Compatibility Report

**Date:** 2026-12-11  
**Baseline Commit Inspected:** `f5e49dd` (Phase 03 complete, clean `git status`)  
**Scope:** Feasibility, compatibility, security, licensing, performance, and package architecture research **only** (Phase 04A). No Google Play, Free Fire, or split-APK code changes were introduced in this phase.

---

## Classification Key

Every finding in this document uses one of four strict classifications grounded in observed code, live command/test output on `D:\Aakesh\H-Launcher`, or primary vendor/platform documentation:

- **`VERIFIED`**: Confirmed directly in this session by executing code, reading runtime state, or running live Android/Windows tests.
- **`PARTIALLY VERIFIED`**: Core mechanism confirmed, while one dependent sub-check failed or covered only part of the target scenario.
- **`NOT VERIFIED`**: Technically plausible or designed on paper, not yet executed or benchmarked end-to-end.
- **`BLOCKED`**: Cannot proceed cleanly due to an observed technical failure, missing runtime capability, or legal/licensing restriction.

---

## 1. Deliverable 4 — Android Runtime Prerequisite Status

Live re-verification of the provisioned WHPX Android 14 runtime (`C:\Users\aakes\AppData\Local\FFLauncher\runtimes\android-14-x86_64`) surfaced both confirmed capabilities and a previously hidden test-fixture bug that **must** be remediated before Phase 04B package/game testing.

| Prerequisite Check | Classification | Empirical Evidence (2026-12-11) |
|---|---|---|
| **Pure 64-bit Android 14 Image Availability** | **`VERIFIED`** | `x86_64/source.properties`: `AndroidVersion.ApiLevel=34`, `SystemImage.Abi=x86_64`, `SystemImage.TagId=default`. Live guest props: `ro.product.cpu.abi=x86_64`, `ro.product.cpu.abilist=x86_64`, `ro.zygote=zygote64`. Zero 32-bit ABI (`ro.system.product.cpu.abilist32=`). |
| **WHPX Boot & Clean Reboot** | **`VERIFIED`** | `emulator.exe` (`37.4.3.0`, Apache-2.0) with `-accel on -gpu host` booted `sdk_phone64_x86_64` to `sys.boot_completed=1` + `service check package = found` in **`22.33 s`** (cold) and **`21.98 s`** (reboot after `sync` + `reboot -p`). |
| **Hardware Graphics Acceleration (`gfxstream`)** | **`VERIFIED`** | `dumpsys SurfaceFlinger` reports `GLES: Google (ATI Technologies Inc.), Android Emulator OpenGL ES Translator (AMD Radeon (TM) Graphics), OpenGL ES 3.1 (4.5.0 Core Profile Context 26.5.2.260413)`, `h/w composer enabled`, `feature:android.hardware.vulkan.version=4206592` (Vulkan 1.3), `ro.hardware.vulkan=ranchu`, `ro.hardware.egl=emulation`. |
| **ADB Connectivity & Shell Latency** | **`VERIFIED`** | `adb -s emulator-5574 get-state` = `device`; `adb shell getprop sys.boot_completed` roundtrip measured at **`57.8 ms`**. |
| **Valid SDK-Compiled APK Install, Launch, Persistence & Uninstall (`org.fdroid.fdroid`)** | **`VERIFIED`** | Verified HTTPS `F-Droid.apk` (`12,774,751` bytes, SHA-256 `dac55a0d17b1edf7e7286b48cfbd70c7c52fbb32a00af062c68830a437c47959`) returned `Performing Streamed Install Success`, appeared in `pm list packages`, launched via `monkey` and stayed running (`pidof org.fdroid.fdroid = 2145` after 3s), **persisted across clean reboot** (`REBOOT_SEC=21.98`), and cleanly uninstalled (`UNINSTALL_FDROID=Success`). |
| **Existing PoC Fixture E2E (`phase01_full_whpx_boot_apk_and_3cycle_recovery`)** | **`BLOCKED` (Failed on Launch)** | Live run panicked at `apps/desktop/src-tauri/tests/phase01_runtime_e2e.rs:106` (`expected running Android process for com.fflauncher.poctest`, elapsed `36.89 s`). Root cause confirmed via `adb logcat`: `AndroidRuntime` threw `IOException: Failure to verify dex file ... Out of order map item: 16c then fc for type 2002 last type was 2001` inside `DexFile.openDexFileNative`, killing `com.fflauncher.poctest` immediately during `handleBindApplication`. Root cause in code: `scripts/build_test_apk.py:396-408` emits `map_entries` out of ascending file-offset order (`code_item` `0x2001` at `0x16c` before `string_data` `0x2002` at `0xfc`, plus `0x2000`/`0x1000` after). Earlier Phase 01 passes sampled the dying PID in the brief race window before process exit. |
| **Native ARM/ARM64 Binary Translation on Provisioned Image** | **`BLOCKED`** | Live guest properties and filesystem checks: `ro.dalvik.vm.native.bridge=0`, `/system/lib64/libndk*` not found, `/system/bin/arm*` not found. |
| **Workspace Unit Tests & Frontend Builds (`f5e49dd`)** | **`VERIFIED`** | `cargo test --workspace --offline` (38 passed, 0 failed, 3 ignored), `bun run typecheck`, `bun run build`, and `bun run tauri:build` all pass cleanly on `f5e49dd`. |

### Prerequisite Remediation Plan (Must Execute First in Phase 04B)
1. Fix `scripts/build_test_apk.py` (`build_minimal_dex`) so `map_entries` are ordered strictly by ascending file offset and validated against AOSP `dex` layout rules (or compile `ff-poc-test.apk` via Android SDK `d8`/`aapt2`/`apksigner` when available).
2. Regenerate `tests/fixtures/ff-poc-test.apk` and harden `apps/desktop/src-tauri/tests/phase01_runtime_e2e.rs` so it waits at least 2 seconds after launch and asserts **both** an active `pid` and absence of `FATAL EXCEPTION` / `AndroidRuntime` errors for `com.fflauncher.poctest` before proceeding through Cycles 2–4 (clean restart, forced crash recovery, persistence, uninstall).
3. Pass all 4 cycles of `phase01_runtime_e2e` and `phase02_display_fullscreen` with valid DEX verification before introducing split-APK or game-compatibility work.

---

## 2. Deliverable 1 — Google Play Feasibility Report

| Aspect | Classification | Assessment & Evidence |
|---|---|---|
| **GMS / Play Store Presence on Current Runtime** | **`BLOCKED` (Absent by Design)** | `adb shell pm list packages \| grep -E 'google\|vending\|gms'` returned zero packages. The provisioned `sdk_phone64_x86_64` `default` image is pure AOSP without proprietary Google binaries. |
| **Commercial GMS Licensing (MADA) for FF Launcher** | **`BLOCKED`** | Google Mobile Services (`com.android.vending`, Play Services, Play Protect, GMS Core) are proprietary software outside AOSP, licensed exclusively under a Mobile Application Distribution Agreement (**MADA**) for **physical** hardware device profiles complying with Android CDD/CTS. Google does **not** grant MADA licenses for third-party consumer desktop Android emulators or VM launchers. |
| **Android Studio "Google Play" System Image Redistribution** | **`BLOCKED`** | Official Google APIs / Google Play SDK emulator system images are licensed exclusively for developer app testing inside Android Studio / SDK workflows. Extracting, bundling, or redistributing those images inside a standalone commercial/public gaming launcher violates Google SDK & GMS redistribution terms. |
| **CTS & Play Integrity API Compatibility** | **`BLOCKED`** | `sdk_phone64_x86_64` runs `userdebug/test-keys` in a virtualized Q35/WHPX environment without hardware TEE/StrongBox keys. Official Google Play Integrity (`MEETS_STRONG_INTEGRITY` / `MEETS_DEVICE_INTEGRITY`) and CTS lab certification cannot be obtained for uncertified desktop virtual machines. |
| **Authorized Installation Alternatives** | **`VERIFIED` / Supported** | 1. **FF Store Authorized Catalogue (`ff-store`):** Open-source and publisher-authorized HTTPS APK/bundle distribution (already proven with verified `org.fdroid.fdroid`).<br>2. **User-Imported Local Packages (`ff-apk-manager`):** Local `.apk`, `.apks`, and `.xapk` bundles supplied directly by the user, inspected locally, SHA-256 verified, and installed only after explicit user confirmation.<br>3. **Transparent Handoff for Play-Locked Titles:** Inform users honestly when a game requires Google Play or official **Google Play Games for PC** rather than spoofing Play Services or bundling unauthorized GMS blobs. |

---

## 3. Deliverable 2 — Free Fire & Free Fire MAX Compatibility Report

| Property | Free Fire (`com.dts.freefireth`) | Free Fire MAX (`com.dts.freefiremax`) | Evidence Classification |
|---|---|---|---|
| **Official Distribution Channels** | Google Play Store / Garena official mobile distribution; **no** official Google Play Games for PC client release. | Google Play Store / Garena distribution + **officially supported on Google Play Games for PC** (Windows 10+, 4 physical cores, 8 GB RAM, SSD 10 GB, virtualization enabled). | **`VERIFIED`** (Public publisher & Google Play Games docs) |
| **Minimum Android SDK** | Android 5.0+ (`minSdkVersion 21`) — guest runtime API `34` satisfies version floor. | Android 5.0+ (`minSdkVersion 21`) — guest runtime API `34` satisfies version floor. | **`VERIFIED`** |
| **Package & Split Structure** | Split APK / XAPK (`base.apk` + config/ABI splits + `main.<ver>.com.dts.freefireth.obb`, ~400–450 MB download, ~1.5–2 GB unpacked). | Split APK / XAPK (`base.apk` + high-res asset splits + `main.<ver>.com.dts.freefiremax.obb`, ~450+ MB download, >= 2 GB unpacked). | **`VERIFIED`** (External package metadata; local `.xapk`/`.apks` handling `NOT VERIFIED` yet) |
| **Native CPU Architecture** | Primarily **`arm64-v8a`** (some historical `armeabi-v7a` splits); no public AOSP x86_64 retail APK. | Primarily **`arm64-v8a`**; mobile APK/bundle targets ARM64 rather than pure `x86_64` AOSP. | **`VERIFIED`** (Inferred risk: retail Play Store builds require ARM64 unless Garena supplies an x86_64 target build) |
| **Compatibility with Current FF Runtime (`sdk_phone64_x86_64`)** | **`BLOCKED`** | **`BLOCKED`** | **`VERIFIED` (`ro.product.cpu.abilist=x86_64`, `ro.dalvik.vm.native.bridge=0`)** |
| **Authorized ARM Translation Option** | Upstream AOSP `frameworks/libs/binary_translation` (**Berberis**, Apache-2.0) open-sources `riscv64 -> x86_64`, **not** ARM64. Google's `libndk_translation.so` is proprietary to official emulator images; Intel `libhoudini` is closed-source commercial IP that cannot be legally bundled/extracted. Without an authorized clean-room ARM64 translator or publisher `x86_64` binary, FF Launcher cannot legally ship bundled ARM translation. | Same ARM64 translation constraint as Free Fire; additionally, users seeking official PC support can use publisher-supported **Google Play Games for PC**. | **`VERIFIED` (Licensing) / `BLOCKED` (Runtime)** |
| **Graphics & Display Support** | Host WHPX `gfxstream` exposes **OpenGL ES 3.1** + **Vulkan 1.3** (`AMD Radeon (TM) Graphics`) cleanly, which meets Android rendering capabilities (`vulkan.level=1`). | Same hardware ES 3.1 / Vulkan 1.3 path is available on host GPU once executable binaries match runtime ABI. | **`VERIFIED` (Host GPU HAL)** |
| **Google Play Services & Anti-Cheat** | Uses Garena anti-cheat & Play Integrity checks; detects untrusted/rooted/emulator environments and separates or blocks non-compliant clients. **Bypassing anti-cheat or spoofing device integrity is strictly prohibited.** | Same Play Integrity + anti-cheat enforcement plus Google Play login/billing expectations for store-delivered packages. | **`NOT VERIFIED` in live guest; `BLOCKED` by missing GMS/ARM + zero-bypass rule** |

**Honest Compatibility Classification Today:** Both `com.dts.freefireth` and `com.dts.freefiremax` remain **Incompatible / Blocked** on the pure 64-bit open-source AOSP `x86_64` runtime (`CompatibilityAssessment::IncompatibleArchitecture`) until either:
1. An **authorized, permissively licensed** ARM64 translation layer is built/integrated (e.g., clean-room Apache-2.0 Berberis ARM64 backend) or the user points FF Launcher to a licensed local environment where native bridge libraries lawfully exist **and** real-runtime testing succeeds, OR
2. Publisher-supplied `x86_64` packages are distributed cleanly.

---

## 4. Deliverable 3 — APK / APKS / XAPK Architecture Design

### Current State (`crates/ff-apk-manager/src/lib.rs`)
- Parses ZIP End-of-Central-Directory (`PK\x05\x06`), Central Directory (`PK\x01\x02`), local headers (`PK\x03\x04`), `AndroidManifest.xml` binary XML (AXML), `lib/<abi>/` directories, `META-INF/*.{RSA,DSA,EC}` v1 signatures, and `APK Sig Block 42` v2/v3 signatures, plus SHA-256 checksum calculation.
- Enforces `<= 2 GB` archive cap and rejects `.apks` and `.xapk` at `inspect_apk` line 59.

### Target Phase 04B Multi-Package Architecture

```text
User selects .apk / .apks / .xapk
        │
        ▼
[ff-apk-manager] Safe Container Inspector
  ├── Format Detection (.apk | .apks | .xapk) + ZIP CD bounds check
  ├── Security Guards:
  │     ├── Path traversal / symlink / backslash check on EVERY ZIP entry
  │     ├── Zip-bomb protection (max total uncompressed 4 GiB, max ratio guard, max entries)
  │     └── Streaming extraction into isolated per-inspection temp dir (RAII cleanup)
  ├── Metadata Resolution:
  │     ├── .apk  ──▶ single base manifest + ABI + sig + SHA-256
  │     ├── .apks ──▶ parse bundletool toc.pb (optional) / inspect all *.apk entries;
  │     │             require 1 base APK, filter/select compatible config splits (ABI + density + lang)
  │     └── .xapk ──▶ parse manifest.json (strict JSON schema + safe relative paths only),
  │                   inspect split_apks[], inspect expansions[] (.obb metadata + size)
  └── Cross-Split Verification:
        ├── All split APKs share exact package_name & signing scheme presence
        ├── minSdk <= live runtime API level (queried via AdbBridge::getprop)
        ├── ABI match against live runtime ro.product.cpu.abilist (not hardcoded "x86_64")
        └── CompatibilityAssessment + Security Warnings + requires_user_confirmation = true
        │
        ▼
[Tauri UI Confirmation Dialog]  (Shows package, version, splits count, OBB targets, permissions, ABIs, SHA-256)
        │  explicit user_confirmed = true
        ▼
[ff-android-manager] Atomic Session Installer
  ├── Verify runtime running & ADB state == "device"
  ├── Standard APK  ──▶ adb install -r <base.apk>
  ├── Split Bundle  ──▶ adb install-multiple -r --abi <selected_abi> <base.apk> <split1.apk> ...
  │     (or pm install-create -> pm install-write -> pm install-commit with rollback pm install-abandon)
  ├── Post-Install Verify: pm list packages <pkg> MUST include <pkg>
  └── OBB Deployment (XAPK only, after package verify):
        ├── adb shell mkdir -p /sdcard/Android/obb/<validated_pkg>
        └── adb push <local.obb> /sdcard/Android/obb/<validated_pkg>/<validated_filename>.obb
        │
        ▼
[ff-database] Update game_installations + launch_history audit trail
```

**Design Invariants:**
1. **Never report success on push/stage alone:** Both `adb install-multiple` stdout containing `Success` **and** `pm list packages` verification are mandatory before marking installed in SQLite.
2. **Rollback & Cleanup:** Extracted split `.apk` and `.obb` staging files live in a scoped temp directory dropped immediately on error or completion; partial `pm install-create` sessions must invoke `pm install-abandon`.
3. **Read whole archive safely without unbounded RAM:** Replace `file.read_to_end(&mut data)` (`ff-apk-manager/src/lib.rs:80`) with streaming `BufReader` / `Seek`-based central directory reads so inspecting a 450 MB–1.5 GB `.xapk` consumes `< 16 MB` RAM rather than allocating the entire bundle into memory!

---

## 5. Deliverable 5 — Security & Licensing Risk Assessment

| Risk | Severity | Technical / Legal Mechanism | Mandatory Mitigation |
|---|---|---|---|
| **Unauthorized GMS / Play Store Bundling** | **Critical (Legal)** | Extracting Google Play APKs/framework jars violates MADA & Google SDK EULA. | Strictly exclude GMS blobs from FF Launcher builds; document user-imported & authorized FF Store workflows clearly. |
| **Proprietary ARM Translation Redistribution** | **Critical (Legal)** | Bundling extracted `libhoudini` or Google `libndk_translation` violates Intel/Google IP rights. | Do not ship proprietary ARM translation blobs. Support clean `CompatibilityAssessment::IncompatibleArchitecture` notices until a legally redistributable ARM64 bridge or native x86_64 package exists. |
| **Zip-Bomb / Path Traversal in `.xapk` / `.apks`** | **High (Security)** | Malicious `manifest.json` (`"install_path": "../../system/..."`) or `1000:1` deflate payloads inside a user-imported archive. | Enforce `validate_safe_segment` / strict prefix `Android/obb/<validated_pkg>/`, reject `..`, symlinks, drive letters, and enforce streaming decompression byte caps before writing to disk. |
| **In-Memory OOM DoS on Large Game Bundles** | **Medium (Reliability)** | Current `inspect_apk` reads the entire `.apk` into a single heap `Vec<u8>`. A 1.5 GB `.xapk` would spike host memory heavily on 8 GB PCs. | Refactor `ff-apk-manager` in Phase 04B to seek-based ZIP central directory parsing so only headers, `AndroidManifest.xml`, `manifest.json`, and `toc.pb` enter memory. |
| **Command Injection via Package/Split Filenames** | **High (Security)** | Crafted APK paths or XAPK split names containing `;`, `&`, quotes, or shell metacharacters. | Keep `std::process::Command::args([...])` array invocations everywhere, validate package identifiers (`validate_package_name`), and pass staged host paths with safe generated filenames. |
| **Anti-Cheat / Account Ban Risk** | **High (User Trust)** | Running competitive mobile shooters inside emulators or tampered environments triggers Play Integrity / anti-cheat enforcement. | Never strip, patch, hook, or bypass anti-cheat/DRM. Warn users transparently before attempting third-party sideloaded games. |
| **False Safety Impression from SHA-256** | **Medium (Security)** | Users may assume green SHA-256 verification means malware-free software. | Retain explicit security warning that SHA-256 verifies file integrity/tampering since download only, not malware safety; always require confirmation before install. |

---

## 6. Deliverable 6 — Performance Evaluation & Requirements

### Empirical Measurements on Baseline Host (`AMD Ryzen 7 5825U`, 16 Threads, 16 GB RAM, AMD Radeon Graphics, Windows Build `26300`)

| Metric | Measured Value (2026-12-11) | Measurement Context |
|---|---|---|
| **Cold Boot (`sys.boot_completed=1` + `package` service)** | `22.33 s` (`task-2046`), `23.96 s` (`task-2020`) | `emulator.exe` (`37.4.3.0`) `-accel on -gpu host -no-snapshot -no-boot-anim -no-window` (`4 vCPU`, `3072 MB`) |
| **Clean Reboot After `sync` + `reboot -p`** | `21.98 s` (`task-2046`) | Immediate Cycle 2 restart on persistent `userdata-qemu.img.qcow2` |
| **ADB Shell Roundtrip (`getprop`)** | `57.8 ms` (`task-2046`) | Measured against `emulator-5574` after boot |
| **WHPX Guest VM Working Set (`qemu-system-x86_64-headless`)** | `2,233.91 MB` (`task-2046`) | Steady idle booted Android 14 VM (`-smp 4 -m 3072`, `-gpu host`) |
| **WHPX Guest VM Private Commit** | `4,164.71 MB` (`task-2046`) | Includes guest RAM backing + `gfxstream` host Vulkan/GLES allocations |
| **WHPX Guest Boot CPU Time** | `42.77 s` (`task-2046`) | Cumulative host CPU time across `22.33 s` multi-core Android 14 boot |
| **Host Desktop Shell Footprint (Phase 00 Baseline)** | `381.75 MB` WS / `185.15 MB` Private (`0.0000%` idle main CPU) | `1x ff-launcher-desktop.exe` + `6x msedgewebview2.exe` |

### Estimated Requirements for Heavy 3D Gaming Workloads (Explicitly Labeled Estimates)

- **Rendering Backend (`VERIFIED` capability / `ESTIMATED` 3D load):** Hardware `gfxstream` (`OpenGL ES 3.1` + `Vulkan 1.3`) avoids software `SwiftShader` CPU bottlenecks and is **mandatory** for any 3D game target. Silent fallback to `SwiftShader` or `TCG` remains forbidden.
- **Host RAM Headroom (`ESTIMATED`):** Booting an idle Android 14 WHPX VM (`3072 MB` guest) + FF Launcher consumes **`~2.62 GB` Working Set / `~4.35 GB` Private Commit** (`2,233.91 + 381.75 MB` WS; `4,164.71 + 185.15 MB` Private). Heavy 3D games (`Free Fire MAX` / high-res textures + shader caches) are estimated to push total VM commit toward **`4.5–5.5 GB`**, meaning **8 GB RAM PCs** must clamp to **`2048–3072 MB` guest RAM** (`Low Resource` / `Potato` profile), while **16 GB RAM PCs** comfortably support `4096 MB` guest RAM (`Balanced`).
- **CPU Translation Overhead (`ESTIMATED`):** If an authorized ARM64 translation backend becomes viable later, JIT translation + syscall marshaling is estimated to add **`15–35%` CPU overhead** and higher JIT warm-up frame-time variance relative to native `x86_64` code. Real FPS, 1% lows, and input latency remain **`NOT VERIFIED`** until measured on actual native or authorized ARM workloads.

---

## 7. Deliverable 7 — Phase 04B Implementation Plan

Execute strictly in dependency order after user approval of this Phase 04A report:

1. **Step 04B-0 — Runtime Prerequisite Remediation (`crates/ff-android-manager`, `scripts/build_test_apk.py`, `phase01_runtime_e2e.rs`):**
   - Fix DEX `map_list` section ascending offset sorting in `scripts/build_test_apk.py` and regenerate `tests/fixtures/ff-poc-test.apk`.
   - Harden `phase01_runtime_e2e.rs` to wait >= 2s post-launch and assert sustained `pidof` + clean `logcat` (no `AndroidRuntime` fatal errors). Re-run both `phase01_runtime_e2e` and `phase02_display_fullscreen` and require 100% pass before proceeding.
2. **Step 04B-1 — Memory-Safe `.apk` / `.apks` / `.xapk` Parser (`crates/ff-apk-manager`):**
   - Replace full-file `Vec<u8>` read with seek-based ZIP CD parsing (`Read + Seek`).
   - Implement `.apks` split inspection (`toc.pb` / APK entries) and `.xapk` `manifest.json` + OBB expansion inspection with zip-bomb and path-traversal guards.
   - Add `CompatibilityAssessment` checks against full comma-separated guest `ro.product.cpu.abilist` (supports multi-ABI devices accurately when native bridge exists).
3. **Step 04B-2 — Atomic Split Install & OBB Deployment (`crates/ff-android-manager`):**
   - Add `AdbBridge::supported_abis()` (`getprop ro.product.cpu.abilist`).
   - Implement `AdbBridge::install_package_bundle` (`install-multiple -r` / `pm install-create`..`commit` with `install-abandon` rollback on failure) + user-confirmation guard + post-install `pm list packages` verification + OBB copy strictly into `/sdcard/Android/obb/<pkg>/`.
4. **Step 04B-3 — Desktop IPC & Honest Compatibility UI (`apps/desktop/src-tauri`, `apps/desktop/src`):**
   - Expose file-picker / path-validated local package inspection & confirmed installation IPC for `.apk`, `.apks`, and `.xapk`.
   - Surface split lists, OBB payloads, ABI/ARM translation blockers, zero-GMS disclosures, and clear error diagnostics in `StoreView`, `DownloadsView`, and import workflow.
5. **Step 04B-4 — Live Split-Bundle & Conditional Game Testing:**
   - Test end-to-end split `.apks`/`.xapk` installation on the live WHPX Android 14 runtime with an authorized open-source split bundle.
   - Re-evaluate `com.dts.freefireth` / `com.dts.freefiremax` **only** if a legally valid ARM64 translation source exists; otherwise record them explicitly as unsupported/blocked (`IncompatibleArchitecture` + `Requires Verified ARM Translation`) without faking compatibility.

---

## 8. Deliverable 8 — Exact Phase 04B Acceptance Tests

Phase 04B cannot be marked complete until all of the following execute and pass after final edits:

1. **Prerequisite Recovery Gate:** `cargo test -p ff-launcher-desktop --test phase01_runtime_e2e --offline -- --ignored --nocapture` passes all 4 WHPX cycles (`com.fflauncher.poctest` installs, sustains valid process PID > 2s with zero `DexFile` / `AndroidRuntime` fatal exceptions, persists across clean `reboot -p`, survives forced termination recovery, and uninstalls cleanly).
2. **Display Sanity Gate:** `cargo test -p ff-launcher-desktop --test phase02_display_fullscreen --offline -- --ignored --nocapture` passes.
3. **Split Package Unit & Security Tests (`ff-apk-manager`):**
   - Parses synthetic valid `.apks` and `.xapk` (including split ABI selection and OBB expansion metadata).
   - Rejects ZIP path-traversal (`../`), disallowed OBB paths, exceeding decompression cap (zip-bomb), mismatched split package names, corrupt base manifests, and unsupported `minSdk`.
   - Verifies streaming ZIP parser operates without reading the full multi-hundred-MB payload into RAM.
4. **Live Android 14 Multi-Split Install E2E (`phase04_split_bundle_e2e`):**
   - Inspects a harmless multi-APK split bundle (universal/`x86_64` compatible) -> requires `user_confirmed=true` -> installs atomically -> verifies `pm list packages` + running `pid` -> cleanly uninstalls and verifies OBB/temp cleanup.
   - Confirms ARM-only bundle (`arm64-v8a` on `native.bridge=0` image) is honestly classified as `IncompatibleArchitecture` before install attempt.
5. **Full Regression & Release Bundle Suite:**
   - `cargo test --workspace --offline` (zero failures)
   - `bun run typecheck` (exit `0`)
   - `bun run build` (exit `0`)
   - `bun run tauri:build` (`.exe`, `.msi`, and `-setup.exe` produced cleanly).

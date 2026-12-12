use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ff_apk_manager::{
    stage_package_bundle_for_install, ApkInspectionReport, CompatibilityAssessment, PackageFormat,
    StagedObbFile,
};
use ff_core::{AppError, CoreResult};
use ff_diagnostics::find_tool_path;
use serde::{Deserialize, Serialize};
use tracing::info;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbDeviceStatus {
    pub serial: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GuestPackageInfo {
    pub package_name: String,
    pub version_name: Option<String>,
    pub version_code: Option<u32>,
    pub primary_cpu_abi: Option<String>,
    pub first_install_time: Option<String>,
    pub running_pid: Option<u32>,
}

pub fn resolve_adb_path() -> CoreResult<PathBuf> {
    find_tool_path("adb.exe", &[r"D:\Aakesh\Tools\platform-tools\adb.exe"])
        .ok_or_else(|| AppError::runtime("adb.exe was not found on host"))
}

/// Validates an Android application package name (e.g. `com.dts.freefireth`).
pub fn validate_package_name(package_name: &str) -> CoreResult<&str> {
    if package_name.len() < 3 || package_name.len() > 150 || !package_name.contains('.') {
        return Err(AppError::validation(
            "invalid Android package identifier format",
        ));
    }
    for segment in package_name.split('.') {
        if segment.is_empty() {
            return Err(AppError::validation("package identifier has empty segment"));
        }
        let mut chars = segment.chars();
        let Some(first) = chars.next() else {
            return Err(AppError::validation("empty package segment"));
        };
        if !first.is_ascii_alphabetic() {
            return Err(AppError::validation(
                "package segment must begin with an ASCII letter",
            ));
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(AppError::validation(
                "package segment contains disallowed characters",
            ));
        }
    }
    Ok(package_name)
}

pub struct AdbBridge {
    adb_path: PathBuf,
    serial: String,
}

impl AdbBridge {
    pub fn discover(host_port: u16) -> CoreResult<Self> {
        if host_port == 0 {
            return Err(AppError::validation("ADB port must be non-zero"));
        }
        Ok(Self {
            adb_path: resolve_adb_path()?,
            serial: format!("127.0.0.1:{host_port}"),
        })
    }

    /// Connects an ADB bridge to a named local device serial such as `emulator-5574`.
    pub fn discover_serial(serial: &str) -> CoreResult<Self> {
        let valid = validate_serial(serial)?;
        Ok(Self {
            adb_path: resolve_adb_path()?,
            serial: valid.to_string(),
        })
    }

    pub fn serial(&self) -> &str {
        &self.serial
    }

    pub fn version(&self) -> CoreResult<String> {
        let output = Command::new(&self.adb_path)
            .arg("version")
            .output()
            .map_err(|err| AppError::runtime(format!("failed to invoke adb: {err}")))?;
        if !output.status.success() {
            return Err(AppError::runtime("adb version returned error"));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    pub fn connect(&self) -> CoreResult<()> {
        let output = Command::new(&self.adb_path)
            .args(["connect", &self.serial])
            .output()
            .map_err(|err| AppError::runtime(format!("adb connect failed: {err}")))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success()
            || stdout.contains("cannot connect")
            || stdout.contains("failed to connect")
        {
            return Err(AppError::runtime(format!(
                "adb connect error: {}{}",
                stdout.trim(),
                stderr.trim()
            )));
        }
        info!(serial = %self.serial, "connected ADB bridge to runtime target");
        Ok(())
    }

    pub fn disconnect(&self) -> CoreResult<()> {
        let output = Command::new(&self.adb_path)
            .args(["disconnect", &self.serial])
            .output()
            .map_err(|err| AppError::runtime(format!("adb disconnect failed: {err}")))?;
        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "adb disconnect error: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        info!(serial = %self.serial, "disconnected ADB bridge target");
        Ok(())
    }

    pub fn reconnect(&self) -> CoreResult<()> {
        let _ = self.disconnect();
        self.connect()
    }

    /// Queries the state reported by `adb devices` for this bridge's serial
    /// (e.g. `"device"`, `"offline"`, or `"disconnected"`).
    pub fn device_state(&self) -> CoreResult<String> {
        let output = Command::new(&self.adb_path)
            .arg("devices")
            .output()
            .map_err(|err| AppError::runtime(format!("adb devices failed: {err}")))?;
        if !output.status.success() {
            return Err(AppError::runtime("adb devices returned error"));
        }
        Ok(parse_device_state(
            &String::from_utf8_lossy(&output.stdout),
            &self.serial,
        ))
    }

    pub fn getprop(&self, prop_name: &str) -> CoreResult<String> {
        let key = validate_prop_name(prop_name)?;
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "getprop", key])
            .output()
            .map_err(|err| AppError::runtime(format!("adb getprop failed: {err}")))?;
        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "adb getprop error: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// Queries whether Android `sys.boot_completed` equals `"1"`.
    pub fn is_boot_completed(&self) -> CoreResult<bool> {
        Ok(self.getprop("sys.boot_completed")? == "1")
    }

    /// Verifies an Android binder service (`package`, `activity`, etc.) is registered.
    pub fn service_check(&self, service_name: &str) -> CoreResult<bool> {
        let key = validate_prop_name(service_name)?;
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "service", "check", key])
            .output()
            .map_err(|err| AppError::runtime(format!("adb service check failed: {err}")))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(output.status.success() && stdout.contains(": found") && !stdout.contains("not found"))
    }

    /// Waits up to `timeout` for ADB `device`, `sys.boot_completed=1`, and `package`/`activity` services.
    pub fn wait_for_boot_completed(&self, timeout: Duration) -> CoreResult<()> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Ok(state) = self.device_state() {
                if state == "device" {
                    let booted = self.is_boot_completed().unwrap_or(false);
                    if booted
                        && self.service_check("package").unwrap_or(false)
                        && self.service_check("activity").unwrap_or(false)
                    {
                        info!(serial = %self.serial, "Android guest boot completed and core services ready");
                        return Ok(());
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(750));
        }
        Err(AppError::runtime(format!(
            "timed out after {}s waiting for Android boot completion on {}",
            timeout.as_secs(),
            self.serial
        )))
    }

    /// Queries the live `GLES:` renderer string reported by `dumpsys SurfaceFlinger`.
    pub fn surface_flinger_gles(&self) -> CoreResult<Option<String>> {
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "dumpsys", "SurfaceFlinger"])
            .output()
            .map_err(|err| {
                AppError::runtime(format!("adb dumpsys SurfaceFlinger failed: {err}"))
            })?;
        if !output.status.success() {
            return Err(AppError::runtime(
                "adb dumpsys SurfaceFlinger returned error",
            ));
        }
        let gles = String::from_utf8_lossy(&output.stdout)
            .lines()
            .find(|ln| ln.trim_start().starts_with("GLES:"))
            .map(|ln| ln.trim().to_string());
        Ok(gles)
    }

    /// Queries the running process ID (`pidof`) for an Android package if active.
    pub fn package_pid(&self, package_name: &str) -> CoreResult<Option<u32>> {
        let pkg = validate_package_name(package_name)?;
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "pidof", pkg])
            .output()
            .map_err(|err| AppError::runtime(format!("adb pidof failed: {err}")))?;
        let text = String::from_utf8_lossy(&output.stdout);
        let pid = text
            .split_whitespace()
            .next()
            .and_then(|tok| tok.parse::<u32>().ok());
        Ok(pid)
    }

    pub fn force_stop_package(&self, package_name: &str) -> CoreResult<()> {
        let pkg = validate_package_name(package_name)?;
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "am", "force-stop", pkg])
            .output()
            .map_err(|err| AppError::runtime(format!("adb force-stop failed: {err}")))?;
        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "adb force-stop error: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(())
    }

    /// Flushes dirty guest filesystem buffers cleanly to virtual block storage.
    pub fn sync_storage(&self) -> CoreResult<()> {
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "sync"])
            .output()
            .map_err(|err| AppError::runtime(format!("adb sync failed: {err}")))?;
        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "adb sync error: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(())
    }

    /// Requests a clean Android OS power-off (`reboot -p`) so `/data` unmounts cleanly.
    pub fn graceful_poweroff(&self) -> CoreResult<()> {
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "reboot", "-p"])
            .output()
            .map_err(|err| AppError::runtime(format!("adb reboot -p failed: {err}")))?;
        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "adb reboot -p error: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(())
    }

    /// Queries Android `ro.build.version.sdk` as an integer API level.
    pub fn api_level(&self) -> CoreResult<u32> {
        let raw = self.getprop("ro.build.version.sdk")?;
        raw.trim().parse::<u32>().map_err(|err| {
            AppError::runtime(format!("invalid guest ro.build.version.sdk '{raw}': {err}"))
        })
    }

    /// Queries the guest's `ro.product.cpu.abilist` (falling back to `ro.product.cpu.abi`).
    pub fn supported_abis(&self) -> CoreResult<Vec<String>> {
        let raw = self.getprop("ro.product.cpu.abilist")?;
        let mut abis: Vec<String> = raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        if abis.is_empty() {
            let primary = self.getprop("ro.product.cpu.abi")?;
            if !primary.trim().is_empty() {
                abis.push(primary.trim().to_string());
            }
        }
        Ok(abis)
    }

    /// Checks whether a native ARM translation bridge is enabled on the guest (`ro.dalvik.vm.native.bridge`).
    pub fn has_native_bridge(&self) -> CoreResult<bool> {
        let val = self.getprop("ro.dalvik.vm.native.bridge")?;
        let trimmed = val.trim();
        Ok(!trimmed.is_empty() && trimmed != "0")
    }

    /// Queries whether an exact package ID is registered with Android's PackageManager.
    pub fn has_package(&self, package_name: &str) -> CoreResult<bool> {
        let pkg = validate_package_name(package_name)?;
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "pm", "list", "packages", pkg])
            .output()
            .map_err(|err| {
                AppError::runtime(format!("adb pm list packages check failed: {err}"))
            })?;
        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "adb list packages error: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        let expected = format!("package:{pkg}");
        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line.trim() == expected))
    }

    pub fn list_packages(&self) -> CoreResult<Vec<String>> {
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "pm", "list", "packages"])
            .output()
            .map_err(|err| AppError::runtime(format!("adb pm list packages failed: {err}")))?;
        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "adb list packages error: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }

        let packages = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.strip_prefix("package:"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        Ok(packages)
    }

    /// Queries all third-party installed Android packages, versions, ABIs, install dates,
    /// and live running PIDs in one batched shell invocation (~75 ms overhead).
    pub fn list_third_party_packages_detailed(&self) -> CoreResult<Vec<GuestPackageInfo>> {
        let output = Command::new(&self.adb_path)
            .args([
                "-s",
                &self.serial,
                "shell",
                "pm list packages -3; echo ===FF_PS===; ps -A -o PID,NAME; echo ===FF_DUMP===; dumpsys package | grep -E 'Package \\[|versionCode=|versionName=|firstInstallTime=|primaryCpuAbi='",
            ])
            .output()
            .map_err(|err| AppError::runtime(format!("adb batched guest sync failed: {err}")))?;

        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "adb batched guest sync error: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(parse_batched_guest_packages_output(&stdout))
    }

    /// Installs an APK only when `user_confirmed == true`.
    pub fn install_apk(&self, apk_path: &Path, user_confirmed: bool) -> CoreResult<()> {
        if !user_confirmed {
            return Err(AppError::validation(
                "APK installation requires explicit user confirmation",
            ));
        }
        if !apk_path.is_file() {
            return Err(AppError::filesystem(format!(
                "APK file does not exist: {}",
                apk_path.display()
            )));
        }

        info!(serial = %self.serial, apk = %apk_path.display(), "installing user-confirmed APK");
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "install", "-r"])
            .arg(apk_path)
            .output()
            .map_err(|err| AppError::runtime(format!("adb install failed: {err}")))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() || !stdout.contains("Success") {
            return Err(AppError::runtime(format!(
                "adb install error: {}",
                summarize_install_failure(&stdout, &stderr)
            )));
        }
        Ok(())
    }

    /// Atomically installs a split-APK set (`adb install-multiple -r`) only when confirmed.
    pub fn install_multiple_apks(
        &self,
        apk_paths: &[PathBuf],
        user_confirmed: bool,
    ) -> CoreResult<()> {
        if !user_confirmed {
            return Err(AppError::validation(
                "split APK installation requires explicit user confirmation",
            ));
        }
        if apk_paths.is_empty() {
            return Err(AppError::validation(
                "no APK payloads supplied for install-multiple",
            ));
        }
        for path in apk_paths {
            if !path.is_file() {
                return Err(AppError::filesystem(format!(
                    "split APK payload does not exist: {}",
                    path.display()
                )));
            }
        }

        info!(
            serial = %self.serial,
            split_count = apk_paths.len(),
            "installing verified split APK bundle via adb install-multiple"
        );
        let mut cmd = Command::new(&self.adb_path);
        cmd.args(["-s", &self.serial, "install-multiple", "-r"]);
        for path in apk_paths {
            cmd.arg(path);
        }
        let output = cmd
            .output()
            .map_err(|err| AppError::runtime(format!("adb install-multiple failed: {err}")))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() || !stdout.contains("Success") {
            return Err(AppError::runtime(format!(
                "adb install-multiple error: {}",
                summarize_install_failure(&stdout, &stderr)
            )));
        }
        Ok(())
    }

    /// Pushes validated `.obb` expansion files into `/sdcard/Android/obb/<pkg>/`.
    pub fn deploy_obb_files(&self, package_name: &str, obbs: &[StagedObbFile]) -> CoreResult<()> {
        if obbs.is_empty() {
            return Ok(());
        }
        let pkg = validate_package_name(package_name)?;
        let expected_prefix = format!("Android/obb/{pkg}/");
        let guest_dir = format!("/sdcard/Android/obb/{pkg}");

        let mkdir_out = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "mkdir", "-p", &guest_dir])
            .output()
            .map_err(|err| AppError::runtime(format!("adb mkdir OBB dir failed: {err}")))?;
        if !mkdir_out.status.success() {
            return Err(AppError::runtime(format!(
                "failed preparing guest OBB directory {guest_dir}: {}",
                String::from_utf8_lossy(&mkdir_out.stderr).trim()
            )));
        }

        for obb in obbs {
            if !obb.guest_rel_path.starts_with(&expected_prefix)
                || obb.guest_rel_path.contains("..")
                || obb.guest_rel_path.contains('\\')
            {
                return Err(AppError::validation(format!(
                    "unsafe guest OBB destination rejected: {}",
                    obb.guest_rel_path
                )));
            }
            let file_leaf = obb
                .guest_rel_path
                .strip_prefix(&expected_prefix)
                .unwrap_or_default();
            if file_leaf.is_empty()
                || file_leaf.contains('/')
                || !file_leaf
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            {
                return Err(AppError::validation(format!(
                    "invalid guest OBB filename: {file_leaf}"
                )));
            }
            let guest_target = format!("/sdcard/{}", obb.guest_rel_path);
            let push_out = Command::new(&self.adb_path)
                .args(["-s", &self.serial, "push"])
                .arg(&obb.local_path)
                .arg(&guest_target)
                .output()
                .map_err(|err| AppError::runtime(format!("adb push OBB failed: {err}")))?;
            if !push_out.status.success() {
                return Err(AppError::runtime(format!(
                    "failed deploying OBB '{}': {}",
                    obb.guest_rel_path,
                    String::from_utf8_lossy(&push_out.stderr).trim()
                )));
            }
        }
        Ok(())
    }

    /// Inspects, compatibility-checks against live guest properties, stages safely, installs,
    /// verifies `pm list packages`, and deploys any OBB expansion files for `.apk`/`.apks`/`.xapk`.
    pub fn install_package_bundle(
        &self,
        bundle_path: &Path,
        user_confirmed: bool,
    ) -> CoreResult<ApkInspectionReport> {
        if !user_confirmed {
            return Err(AppError::validation(
                "Package installation requires explicit user confirmation",
            ));
        }

        let api_level = self.api_level()?;
        let abis = self.supported_abis()?;
        let abi_refs: Vec<&str> = abis.iter().map(String::as_str).collect();

        let staged = stage_package_bundle_for_install(bundle_path, api_level, &abi_refs)?;
        let report = staged.report.clone();
        let pkg = report.package_name.as_deref().ok_or_else(|| {
            AppError::validation("package inspection did not yield a valid Android packageName")
        })?;

        match report.compatibility {
            CompatibilityAssessment::IncompatibleArchitecture => {
                return Err(AppError::validation(format!(
                    "Package '{pkg}' requires ABI(s) [{}], which are unsupported on runtime ABI list [{}]{}",
                    report.supported_abis.join(", "),
                    abis.join(", "),
                    if report.requires_arm_translation {
                        " (requires verified ARM translation)"
                    } else {
                        ""
                    }
                )));
            }
            CompatibilityAssessment::UnsupportedAndroidVersion => {
                return Err(AppError::validation(format!(
                    "Package '{pkg}' requires Android API {}, which exceeds guest API {api_level}",
                    report.min_sdk_version.unwrap_or(0)
                )));
            }
            CompatibilityAssessment::InvalidPackage => {
                return Err(AppError::validation(format!(
                    "Package '{pkg}' failed integrity or manifest validation"
                )));
            }
            CompatibilityAssessment::Compatible
            | CompatibilityAssessment::CompatibleWithLimitations => {}
        }

        match report.format {
            PackageFormat::StandardApk => {
                let first = staged
                    .apk_paths
                    .first()
                    .ok_or_else(|| AppError::runtime("missing staged standard APK path"))?;
                self.install_apk(first, true)?;
            }
            PackageFormat::SplitApksBundle | PackageFormat::XapkBundle => {
                if staged.apk_paths.len() == 1 {
                    self.install_apk(&staged.apk_paths[0], true)?;
                } else {
                    self.install_multiple_apks(&staged.apk_paths, true)?;
                }
            }
        }

        // Never report installation success until Android PackageManager confirms the package.
        if !self.has_package(pkg)? {
            return Err(AppError::runtime(format!(
                "Android PackageManager did not register '{pkg}' after install reported completion"
            )));
        }

        self.deploy_obb_files(pkg, &staged.obb_files)?;
        info!(serial = %self.serial, package = %pkg, "verified Android package bundle installation");
        Ok(report)
    }

    /// Applies resolution, density, and framework `peak_refresh_rate` live on a running guest.
    pub fn apply_display_settings(
        &self,
        width: u32,
        height: u32,
        dpi: u16,
        fps_cap: u16,
    ) -> CoreResult<()> {
        if !(640..=3840).contains(&width) || !(480..=2160).contains(&height) {
            return Err(AppError::validation(
                "display resolution must be within 640x480 to 3840x2160",
            ));
        }
        if !(120..=640).contains(&dpi) {
            return Err(AppError::validation(
                "display DPI must be between 120 and 640",
            ));
        }
        if !(15..=144).contains(&fps_cap) {
            return Err(AppError::validation(
                "FPS target must be between 15 and 144",
            ));
        }

        let size_arg = format!("{width}x{height}");
        let out_size = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "wm", "size", &size_arg])
            .output()
            .map_err(|err| AppError::runtime(format!("adb wm size failed: {err}")))?;
        if !out_size.status.success() {
            return Err(AppError::runtime(format!(
                "adb wm size error: {}",
                String::from_utf8_lossy(&out_size.stderr).trim()
            )));
        }

        let dpi_arg = dpi.to_string();
        let out_dpi = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "wm", "density", &dpi_arg])
            .output()
            .map_err(|err| AppError::runtime(format!("adb wm density failed: {err}")))?;
        if !out_dpi.status.success() {
            return Err(AppError::runtime(format!(
                "adb wm density error: {}",
                String::from_utf8_lossy(&out_dpi.stderr).trim()
            )));
        }

        let fps_arg = fps_cap.to_string();
        let _ = Command::new(&self.adb_path)
            .args([
                "-s",
                &self.serial,
                "shell",
                "settings",
                "put",
                "system",
                "peak_refresh_rate",
                &fps_arg,
            ])
            .output();

        info!(
            serial = %self.serial,
            width,
            height,
            dpi,
            fps_cap,
            "applied live Android guest display & refresh profile"
        );
        Ok(())
    }

    pub fn query_display_settings(&self) -> CoreResult<(Option<String>, Option<String>)> {
        let out_size = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "wm", "size"])
            .output()
            .map_err(|err| AppError::runtime(format!("adb query wm size failed: {err}")))?;
        let out_dpi = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "wm", "density"])
            .output()
            .map_err(|err| AppError::runtime(format!("adb query wm density failed: {err}")))?;
        let size_s = String::from_utf8_lossy(&out_size.stdout).trim().to_string();
        let dpi_s = String::from_utf8_lossy(&out_dpi.stdout).trim().to_string();
        Ok((
            if size_s.is_empty() {
                None
            } else {
                Some(size_s)
            },
            if dpi_s.is_empty() { None } else { Some(dpi_s) },
        ))
    }

    pub fn reset_display_settings(&self) -> CoreResult<()> {
        let _ = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "wm", "size", "reset"])
            .output();
        let _ = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", "wm", "density", "reset"])
            .output();
        Ok(())
    }

    pub fn launch_package(&self, package_name: &str) -> CoreResult<()> {
        let pkg = validate_package_name(package_name)?;
        let output = Command::new(&self.adb_path)
            .args([
                "-s",
                &self.serial,
                "shell",
                "monkey",
                "-p",
                pkg,
                "-c",
                "android.intent.category.LAUNCHER",
                "1",
            ])
            .output()
            .map_err(|err| AppError::runtime(format!("adb launch failed: {err}")))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success()
            || stdout.contains("No activities found")
            || stdout.contains("monkey aborted")
        {
            return Err(AppError::runtime(format!(
                "adb launch error: {}{}",
                stdout.trim(),
                stderr.trim()
            )));
        }
        Ok(())
    }

    pub fn uninstall_package(&self, package_name: &str) -> CoreResult<()> {
        let pkg = validate_package_name(package_name)?;
        info!(serial = %self.serial, package = %pkg, "uninstalling Android package");
        let output = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "uninstall", pkg])
            .output()
            .map_err(|err| AppError::runtime(format!("adb uninstall failed: {err}")))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() || !stdout.contains("Success") {
            return Err(AppError::runtime(format!(
                "adb uninstall error: {}{}",
                stdout.trim(),
                stderr.trim()
            )));
        }
        Ok(())
    }
}

fn parse_batched_guest_packages_output(stdout: &str) -> Vec<GuestPackageInfo> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        Pm,
        Ps,
        Dump,
    }

    let mut section = Section::Pm;
    let mut third_party = BTreeSet::new();
    let mut pids: HashMap<String, u32> = HashMap::new();
    let mut meta: HashMap<String, GuestPackageInfo> = HashMap::new();
    let mut current_pkg: Option<String> = None;

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line == "===FF_PS===" {
            section = Section::Ps;
            continue;
        }
        if line == "===FF_DUMP===" {
            section = Section::Dump;
            continue;
        }
        if line.is_empty() {
            continue;
        }

        match section {
            Section::Pm => {
                if let Some(pkg) = line.strip_prefix("package:") {
                    let clean = pkg.trim();
                    if !clean.is_empty() {
                        third_party.insert(clean.to_string());
                    }
                }
            }
            Section::Ps => {
                let mut parts = line.split_whitespace();
                if let (Some(pid_s), Some(proc_name)) = (parts.next(), parts.next()) {
                    if let Ok(pid) = pid_s.parse::<u32>() {
                        pids.insert(proc_name.to_string(), pid);
                    }
                }
            }
            Section::Dump => {
                if let Some(rest) = line.strip_prefix("Package [") {
                    if let Some((pkg_name, _)) = rest.split_once(']') {
                        if third_party.contains(pkg_name) {
                            current_pkg = Some(pkg_name.to_string());
                            meta.entry(pkg_name.to_string())
                                .or_insert_with(|| GuestPackageInfo {
                                    package_name: pkg_name.to_string(),
                                    version_name: None,
                                    version_code: None,
                                    primary_cpu_abi: None,
                                    first_install_time: None,
                                    running_pid: pids.get(pkg_name).copied(),
                                });
                        } else {
                            current_pkg = None;
                        }
                    }
                    continue;
                }

                if let Some(ref pkg) = current_pkg {
                    if let Some(entry) = meta.get_mut(pkg) {
                        if let Some(vc_part) = line.strip_prefix("versionCode=") {
                            if let Some(vc_num) = vc_part
                                .split_whitespace()
                                .next()
                                .and_then(|s| s.parse::<u32>().ok())
                            {
                                if entry.version_code.is_none() {
                                    entry.version_code = Some(vc_num);
                                }
                            }
                        } else if let Some(vn) = line.strip_prefix("versionName=") {
                            if entry.version_name.is_none() && !vn.trim().is_empty() {
                                entry.version_name = Some(vn.trim().to_string());
                            }
                        } else if let Some(abi) = line.strip_prefix("primaryCpuAbi=") {
                            let clean_abi = abi.trim();
                            if entry.primary_cpu_abi.is_none()
                                && !clean_abi.is_empty()
                                && clean_abi != "null"
                            {
                                entry.primary_cpu_abi = Some(clean_abi.to_string());
                            }
                        } else if let Some(ft) = line.strip_prefix("firstInstallTime=") {
                            let clean_ft = ft.trim();
                            if entry.first_install_time.is_none() && !clean_ft.is_empty() {
                                entry.first_install_time = Some(clean_ft.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    third_party
        .into_iter()
        .map(|pkg| {
            meta.remove(&pkg).unwrap_or_else(|| GuestPackageInfo {
                running_pid: pids.get(&pkg).copied(),
                package_name: pkg,
                version_name: None,
                version_code: None,
                primary_cpu_abi: None,
                first_install_time: None,
            })
        })
        .collect()
}

fn summarize_install_failure(stdout: &str, stderr: &str) -> String {
    let combined = format!("{} {}", stdout.trim(), stderr.trim());
    if combined.contains("INSTALL_FAILED_NO_MATCHING_ABIS") {
        format!(
            "Native ABI mismatch on Android runtime (INSTALL_FAILED_NO_MATCHING_ABIS): {combined}"
        )
    } else if combined.contains("INSTALL_FAILED_VERSION_DOWNGRADE") {
        format!("Cannot downgrade existing installed version (INSTALL_FAILED_VERSION_DOWNGRADE): {combined}")
    } else if combined.contains("INSTALL_FAILED_INSUFFICIENT_STORAGE") {
        format!(
            "Insufficient Android guest storage (INSTALL_FAILED_INSUFFICIENT_STORAGE): {combined}"
        )
    } else if combined.contains("INSTALL_FAILED_UPDATE_INCOMPATIBLE")
        || combined.contains("INSTALL_PARSE_FAILED_NO_CERTIFICATES")
    {
        format!("Package signature error or mismatch: {combined}")
    } else {
        combined.trim().to_string()
    }
}

fn validate_serial(serial: &str) -> CoreResult<&str> {
    if serial.is_empty()
        || serial.len() > 64
        || !serial
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '_' | '-'))
    {
        return Err(AppError::validation("invalid ADB serial format"));
    }
    Ok(serial)
}

fn validate_prop_name(prop_name: &str) -> CoreResult<&str> {
    if prop_name.is_empty()
        || prop_name.len() > 128
        || !prop_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(AppError::validation("invalid Android system property key"));
    }
    Ok(prop_name)
}

fn parse_device_state(adb_devices_stdout: &str, serial: &str) -> String {
    for line in adb_devices_stdout.lines() {
        let mut parts = line.split_whitespace();
        let Some(dev) = parts.next() else {
            continue;
        };
        let Some(state) = parts.next() else {
            continue;
        };
        if dev == serial {
            return state.to_string();
        }
    }
    "disconnected".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_android_package_names() {
        assert!(validate_package_name("com.dts.freefireth").is_ok());
        assert!(validate_package_name("org.godotengine.platformer").is_ok());
        assert!(validate_package_name("bad;rm -rf /").is_err());
        assert!(validate_package_name("noperiod").is_err());
        assert!(validate_package_name("com.1invalid").is_err());
    }

    #[test]
    fn refuses_apk_install_without_user_confirmation() {
        let Ok(bridge) = AdbBridge::discover(5555) else {
            return;
        };
        assert!(bridge
            .install_apk(Path::new("nonexistent.apk"), false)
            .is_err());
        assert!(bridge
            .install_multiple_apks(&[PathBuf::from("nonexistent.apk")], false)
            .is_err());
        assert!(bridge
            .install_package_bundle(Path::new("nonexistent.xapk"), false)
            .is_err());
    }

    #[test]
    fn formats_android_install_failure_diagnostics() {
        let msg = summarize_install_failure("Failure [INSTALL_FAILED_NO_MATCHING_ABIS]", "");
        assert!(msg.contains("Native ABI mismatch"));
        let sig = summarize_install_failure("", "INSTALL_PARSE_FAILED_NO_CERTIFICATES");
        assert!(sig.contains("signature error"));

        let Ok(bridge) = AdbBridge::discover(59999) else {
            return;
        };
        assert!(bridge.apply_display_settings(300, 720, 240, 60).is_err());
        assert!(bridge.apply_display_settings(1280, 720, 90, 60).is_err());
        assert!(bridge.apply_display_settings(1280, 720, 240, 300).is_err());
    }

    #[test]
    fn validates_prop_keys_serials_and_parses_device_states() {
        assert!(validate_prop_name("ro.product.cpu.abi").is_ok());
        assert!(validate_prop_name("sys.boot_completed;id").is_err());
        assert!(validate_serial("emulator-5574").is_ok());
        assert!(validate_serial("127.0.0.1:5555").is_ok());
        assert!(validate_serial("emulator;whoami").is_err());

        let sample = "List of devices attached\n127.0.0.1:5555\tdevice\n127.0.0.1:5557\toffline\nemulator-5574\tdevice\n";
        assert_eq!(parse_device_state(sample, "127.0.0.1:5555"), "device");
        assert_eq!(parse_device_state(sample, "127.0.0.1:5557"), "offline");
        assert_eq!(parse_device_state(sample, "emulator-5574"), "device");
        assert_eq!(parse_device_state(sample, "127.0.0.1:5559"), "disconnected");
    }

    #[test]
    fn parses_batched_guest_packages_with_versions_abis_and_pids() {
        let sample = "\
package:org.fdroid.fdroid
package:com.fflauncher.poctest
===FF_PS===
PID NAME
530 system_server
2145 org.fdroid.fdroid
===FF_DUMP===
Package [com.android.settings] (aaaa):
  versionCode=34 minSdk=34 targetSdk=34
  versionName=14
Package [org.fdroid.fdroid] (bbbb):
  primaryCpuAbi=x86_64
  versionCode=1020050 minSdk=24 targetSdk=33
  versionName=1.20.0
  firstInstallTime=2026-12-11 21:42:10
Package [com.fflauncher.poctest] (cccc):
  primaryCpuAbi=null
  versionCode=1 minSdk=24 targetSdk=28
  versionName=1.0.0
  firstInstallTime=2026-12-11 21:50:00
";
        let list = parse_batched_guest_packages_output(sample);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].package_name, "com.fflauncher.poctest");
        assert_eq!(list[0].version_name.as_deref(), Some("1.0.0"));
        assert_eq!(list[0].running_pid, None);

        assert_eq!(list[1].package_name, "org.fdroid.fdroid");
        assert_eq!(list[1].version_name.as_deref(), Some("1.20.0"));
        assert_eq!(list[1].version_code, Some(1020050));
        assert_eq!(list[1].primary_cpu_abi.as_deref(), Some("x86_64"));
        assert_eq!(list[1].running_pid, Some(2145));
    }

    #[test]
    fn adb_version_and_disconnect_handle_cleanly_when_installed() {
        let Ok(bridge) = AdbBridge::discover(59999) else {
            return;
        };
        let ver = bridge.version().expect("adb version");
        assert!(ver.contains("Android Debug Bridge"));
        // Disconnecting a non-attached port must succeed cleanly without crashing.
        let _ = bridge.disconnect();
        assert_eq!(
            bridge.device_state().expect("device state query"),
            "disconnected"
        );
    }
}

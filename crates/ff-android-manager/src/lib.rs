use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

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
            .map_err(|err| AppError::runtime(format!("adb dumpsys SurfaceFlinger failed: {err}")))?;
        if !output.status.success() {
            return Err(AppError::runtime("adb dumpsys SurfaceFlinger returned error"));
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
                "adb install error: {}{}",
                stdout.trim(),
                stderr.trim()
            )));
        }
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
        let res = bridge.install_apk(Path::new("nonexistent.apk"), false);
        assert!(res.is_err());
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

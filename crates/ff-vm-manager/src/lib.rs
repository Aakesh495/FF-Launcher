use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ff_core::validation::validate_safe_segment;
use ff_core::{AppError, CoreResult};
use ff_diagnostics::find_tool_path;
use ff_runtime_api::{GraphicsBackend, RuntimeBackend, RuntimeLifecycleState, RuntimeOverview};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QemuLaunchConfig {
    pub instance_id: String,
    pub vcpu_count: u8,
    pub memory_mb: u32,
    pub graphics_backend: GraphicsBackend,
    pub disk_path: Option<PathBuf>,
    pub iso_path: Option<PathBuf>,
    pub qmp_port: u16,
    pub adb_host_port: u16,
    pub headless: bool,
    pub enable_audio: bool,
}

impl QemuLaunchConfig {
    pub fn validate(&self) -> CoreResult<()> {
        validate_safe_segment(&self.instance_id)?;
        if self.vcpu_count == 0 || self.vcpu_count > 32 {
            return Err(AppError::validation("vcpu_count must be between 1 and 32"));
        }
        if self.memory_mb < 128 {
            return Err(AppError::validation("memory_mb must be at least 128 MB"));
        }
        if self.qmp_port == 0 || self.adb_host_port == 0 {
            return Err(AppError::validation("ports must be non-zero"));
        }
        if let Some(disk) = &self.disk_path {
            if !disk.exists() {
                return Err(AppError::filesystem(format!(
                    "disk image does not exist: {}",
                    disk.display()
                )));
            }
        }
        if let Some(iso) = &self.iso_path {
            if !iso.exists() {
                return Err(AppError::filesystem(format!(
                    "boot ISO does not exist: {}",
                    iso.display()
                )));
            }
        }
        Ok(())
    }
}

/// Builds a validated, shell-free QEMU argument array for Windows x64 WHPX virtualization.
pub fn build_qemu_args(cfg: &QemuLaunchConfig) -> CoreResult<Vec<String>> {
    cfg.validate()?;

    let mut args = vec![
        "-name".to_string(),
        format!("ff-runtime-{}", cfg.instance_id),
        "-machine".to_string(),
        "q35,accel=whpx,kernel-irqchip=off".to_string(),
        "-cpu".to_string(),
        "qemu64".to_string(),
        "-smp".to_string(),
        cfg.vcpu_count.to_string(),
        "-m".to_string(),
        cfg.memory_mb.to_string(),
        "-device".to_string(),
        "virtio-keyboard-pci".to_string(),
        "-device".to_string(),
        "virtio-tablet-pci".to_string(),
        "-netdev".to_string(),
        format!(
            "user,id=net0,hostfwd=tcp:127.0.0.1:{}-:5555",
            cfg.adb_host_port
        ),
        "-device".to_string(),
        "virtio-net-pci,netdev=net0".to_string(),
        "-qmp".to_string(),
        format!("tcp:127.0.0.1:{},server=on,wait=off", cfg.qmp_port),
    ];

    if cfg.headless {
        args.extend([
            "-display".to_string(),
            "none".to_string(),
            "-vga".to_string(),
            "none".to_string(),
        ]);
    } else {
        let display_backend = match cfg.graphics_backend {
            GraphicsBackend::SwiftShaderFallback => "sdl",
            GraphicsBackend::Auto
            | GraphicsBackend::Vulkan
            | GraphicsBackend::Direct3D11Angle => "sdl,gl=on",
        };
        let vga_device = match cfg.graphics_backend {
            GraphicsBackend::SwiftShaderFallback => "virtio-vga",
            GraphicsBackend::Auto
            | GraphicsBackend::Vulkan
            | GraphicsBackend::Direct3D11Angle => "virtio-vga-gl",
        };
        args.extend([
            "-display".to_string(),
            display_backend.to_string(),
            "-device".to_string(),
            vga_device.to_string(),
        ]);
    }

    if cfg.enable_audio {
        args.extend([
            "-audiodev".to_string(),
            "dsound,id=snd0".to_string(),
            "-device".to_string(),
            "intel-hda".to_string(),
            "-device".to_string(),
            "hda-duplex,audiodev=snd0".to_string(),
        ]);
    }

    if let Some(disk) = &cfg.disk_path {
        args.extend([
            "-drive".to_string(),
            format!("if=virtio,file={},format=qcow2", disk.display()),
        ]);
    }

    if let Some(iso) = &cfg.iso_path {
        args.extend([
            "-cdrom".to_string(),
            iso.display().to_string(),
            "-boot".to_string(),
            "d".to_string(),
        ]);
    }

    Ok(args)
}

pub fn allocate_ephemeral_port() -> CoreResult<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|err| AppError::runtime(format!("failed to bind ephemeral port: {err}")))?;
    let port = listener
        .local_addr()
        .map_err(|err| AppError::runtime(format!("failed to read local port: {err}")))?
        .port();
    Ok(port)
}

pub fn resolve_qemu_system_path() -> CoreResult<PathBuf> {
    find_tool_path(
        "qemu-system-x86_64.exe",
        &[
            r"D:\Aakesh\Tools\qemu\qemu-system-x86_64.exe",
            r"C:\Program Files\qemu\qemu-system-x86_64.exe",
        ],
    )
    .ok_or_else(|| AppError::runtime("qemu-system-x86_64.exe was not found on host"))
}

pub fn resolve_qemu_img_path() -> CoreResult<PathBuf> {
    find_tool_path(
        "qemu-img.exe",
        &[
            r"D:\Aakesh\Tools\qemu\qemu-img.exe",
            r"C:\Program Files\qemu\qemu-img.exe",
        ],
    )
    .ok_or_else(|| AppError::runtime("qemu-img.exe was not found on host"))
}

pub struct QemuImgManager {
    exe_path: PathBuf,
}

impl QemuImgManager {
    pub fn discover() -> CoreResult<Self> {
        Ok(Self {
            exe_path: resolve_qemu_img_path()?,
        })
    }

    pub fn create_qcow2(&self, target: &Path, size_mb: u32) -> CoreResult<()> {
        if size_mb < 64 {
            return Err(AppError::validation("qcow2 image must be at least 64 MB"));
        }
        let output = Command::new(&self.exe_path)
            .args(["create", "-f", "qcow2"])
            .arg(target)
            .arg(format!("{size_mb}M"))
            .output()
            .map_err(|err| AppError::runtime(format!("failed to execute qemu-img: {err}")))?;

        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "qemu-img create failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(())
    }

    pub fn create_snapshot(&self, target: &Path, snapshot_name: &str) -> CoreResult<()> {
        validate_safe_segment(snapshot_name)?;
        let output = Command::new(&self.exe_path)
            .args(["snapshot", "-c", snapshot_name])
            .arg(target)
            .output()
            .map_err(|err| AppError::runtime(format!("failed to execute qemu-img snapshot: {err}")))?;

        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "qemu-img snapshot failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(())
    }

    pub fn inspect_json(&self, target: &Path) -> CoreResult<serde_json::Value> {
        let output = Command::new(&self.exe_path)
            .args(["info", "--output=json"])
            .arg(target)
            .output()
            .map_err(|err| AppError::runtime(format!("failed to execute qemu-img info: {err}")))?;

        if !output.status.success() {
            return Err(AppError::runtime(format!(
                "qemu-img info failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }

        serde_json::from_slice(&output.stdout)
            .map_err(|err| AppError::runtime(format!("invalid qemu-img JSON output: {err}")))
    }
}

pub struct QmpClient {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl QmpClient {
    pub fn connect_with_retry(port: u16, timeout: Duration) -> CoreResult<Self> {
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        let deadline = Instant::now() + timeout;

        let stream = loop {
            match TcpStream::connect_timeout(&addr, Duration::from_millis(250)) {
                Ok(s) => break s,
                Err(err) => {
                    if Instant::now() >= deadline {
                        return Err(AppError::runtime(format!(
                            "timed out connecting to QMP at {addr}: {err}"
                        )));
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        };

        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .map_err(|err| AppError::runtime(format!("QMP timeout setup failed: {err}")))?;
        let writer = stream
            .try_clone()
            .map_err(|err| AppError::runtime(format!("QMP stream clone failed: {err}")))?;
        let mut client = Self {
            reader: BufReader::new(stream),
            writer,
        };

        // Read QMP greeting banner
        let _greeting = client.read_json_line()?;
        // Enter capabilities mode
        let _ = client.execute("qmp_capabilities")?;
        Ok(client)
    }

    pub fn execute(&mut self, command: &str) -> CoreResult<serde_json::Value> {
        let payload = serde_json::json!({ "execute": command });
        writeln!(self.writer, "{payload}")
            .map_err(|err| AppError::runtime(format!("QMP write error: {err}")))?;
        self.writer
            .flush()
            .map_err(|err| AppError::runtime(format!("QMP flush error: {err}")))?;

        loop {
            let msg = self.read_json_line()?;
            if msg.get("event").is_some() {
                continue;
            }
            if let Some(err) = msg.get("error") {
                return Err(AppError::runtime(format!("QMP error: {err}")));
            }
            return Ok(msg);
        }
    }

    pub fn query_status(&mut self) -> CoreResult<String> {
        let resp = self.execute("query-status")?;
        let status = resp
            .pointer("/return/status")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        Ok(status)
    }

    pub fn quit(&mut self) -> CoreResult<()> {
        let _ = self.execute("quit")?;
        Ok(())
    }

    fn read_json_line(&mut self) -> CoreResult<serde_json::Value> {
        let mut line = String::new();
        let bytes = self
            .reader
            .read_line(&mut line)
            .map_err(|err| AppError::runtime(format!("QMP read error: {err}")))?;
        if bytes == 0 {
            return Err(AppError::runtime("QMP connection closed unexpectedly"));
        }
        serde_json::from_str(&line)
            .map_err(|err| AppError::runtime(format!("invalid QMP JSON response: {err}")))
    }
}

struct RunningVm {
    child: Child,
    config: QemuLaunchConfig,
}

pub struct QemuWhpxSupervisor {
    active: Mutex<Option<RunningVm>>,
    image_installed: bool,
}

impl Default for QemuWhpxSupervisor {
    fn default() -> Self {
        Self::new(false)
    }
}

impl Drop for QemuWhpxSupervisor {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

impl QemuWhpxSupervisor {
    pub fn new(image_installed: bool) -> Self {
        Self {
            active: Mutex::new(None),
            image_installed,
        }
    }

    pub fn start(&self, cfg: QemuLaunchConfig) -> CoreResult<()> {
        let mut guard = self
            .active
            .lock()
            .map_err(|_| AppError::runtime("VM supervisor lock poisoned"))?;
        if guard.is_some() {
            return Err(AppError::runtime("a runtime VM instance is already running"));
        }

        let qemu_exe = resolve_qemu_system_path()?;
        let args = build_qemu_args(&cfg)?;

        info!(
            instance_id = %cfg.instance_id,
            qmp_port = cfg.qmp_port,
            "starting QEMU WHPX runtime process"
        );

        let child = Command::new(qemu_exe)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| AppError::runtime(format!("failed to spawn QEMU: {err}")))?;

        *guard = Some(RunningVm { child, config: cfg });
        Ok(())
    }

    pub fn query_qmp_status(&self) -> CoreResult<String> {
        let port = {
            let mut guard = self
                .active
                .lock()
                .map_err(|_| AppError::runtime("VM supervisor lock poisoned"))?;
            let vm = guard
                .as_mut()
                .ok_or_else(|| AppError::runtime("no active VM instance"))?;
            if let Ok(Some(exit)) = vm.child.try_wait() {
                *guard = None;
                return Err(AppError::runtime(format!(
                    "QEMU exited prematurely with status {exit}"
                )));
            }
            vm.config.qmp_port
        };

        let mut qmp = QmpClient::connect_with_retry(port, Duration::from_secs(5))?;
        qmp.query_status()
    }

    pub fn stop(&self) -> CoreResult<()> {
        let mut guard = self
            .active
            .lock()
            .map_err(|_| AppError::runtime("VM supervisor lock poisoned"))?;
        let Some(mut vm) = guard.take() else {
            return Ok(());
        };

        if let Ok(mut qmp) = QmpClient::connect_with_retry(vm.config.qmp_port, Duration::from_secs(2))
        {
            if let Err(err) = qmp.quit() {
                warn!("QMP quit failed, falling back to terminate: {err}");
            }
        }

        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match vm.child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                _ => {
                    let _ = vm.child.kill();
                    let _ = vm.child.wait();
                    break;
                }
            }
        }

        info!(instance_id = %vm.config.instance_id, "QEMU WHPX runtime stopped");
        Ok(())
    }

    pub fn lifecycle_state(&self) -> RuntimeLifecycleState {
        let mut guard = match self.active.lock() {
            Ok(g) => g,
            Err(_) => return RuntimeLifecycleState::Error,
        };

        if let Some(vm) = guard.as_mut() {
            match vm.child.try_wait() {
                Ok(None) => RuntimeLifecycleState::Running,
                Ok(Some(_)) => {
                    *guard = None;
                    if self.image_installed {
                        RuntimeLifecycleState::Stopped
                    } else {
                        RuntimeLifecycleState::Uninitialized
                    }
                }
                Err(_) => RuntimeLifecycleState::Error,
            }
        } else if self.image_installed {
            RuntimeLifecycleState::Stopped
        } else {
            RuntimeLifecycleState::Uninitialized
        }
    }
}

impl RuntimeBackend for QemuWhpxSupervisor {
    fn overview(&self) -> CoreResult<RuntimeOverview> {
        let qemu_ready = resolve_qemu_system_path().is_ok();
        let state = self.lifecycle_state();
        let summary = match (qemu_ready, self.image_installed) {
            (true, true) => "QEMU WHPX supervisor and AOSP image ready.".to_string(),
            (true, false) => "QEMU 10.2 WHPX supervisor verified; AOSP system image provisioning pending.".to_string(),
            (false, _) => "QEMU binary not found on host.".to_string(),
        };

        Ok(RuntimeOverview {
            runtime_id: "ff-aosp-x86_64".to_string(),
            runtime_name: "FF Android Runtime".to_string(),
            runtime_version: "0.2.0-poc".to_string(),
            target_android_version: "Android 14 (AOSP x86_64 target)".to_string(),
            target_abi: "x86_64".to_string(),
            backend_kind: "qemu-whpx".to_string(),
            graphics_backend: GraphicsBackend::Auto,
            lifecycle_state: state,
            image_installed: self.image_installed,
            summary,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn builds_safe_whpx_args_and_rejects_bad_config() {
        let bad = QemuLaunchConfig {
            instance_id: "../escape".to_string(),
            vcpu_count: 2,
            memory_mb: 1024,
            graphics_backend: GraphicsBackend::Auto,
            disk_path: None,
            iso_path: None,
            qmp_port: 4444,
            adb_host_port: 5555,
            headless: true,
            enable_audio: false,
        };
        assert!(build_qemu_args(&bad).is_err());

        let good = QemuLaunchConfig {
            instance_id: "default-x86_64".to_string(),
            ..bad
        };
        let args = build_qemu_args(&good).expect("valid args");
        assert!(args.iter().any(|a| a.contains("accel=whpx")));
        assert!(args.iter().any(|a| a.contains("hostfwd=tcp:127.0.0.1:5555-:5555")));
    }

    #[test]
    fn qemu_img_creates_and_snapshots_qcow2() {
        let Ok(mgr) = QemuImgManager::discover() else {
            return;
        };

        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ff_qemu_img_{nonce}"));
        fs::create_dir_all(&dir).unwrap();
        let disk = dir.join("userdata.qcow2");

        mgr.create_qcow2(&disk, 64).expect("create qcow2");
        mgr.create_snapshot(&disk, "clean_boot")
            .expect("create snapshot");
        let info = mgr.inspect_json(&disk).expect("inspect qcow2 json");
        assert_eq!(info["format"].as_str(), Some("qcow2"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn qemu_whpx_boots_qmp_monitor_and_shuts_down_cleanly() {
        if resolve_qemu_system_path().is_err() {
            return;
        }
        let qmp_port = allocate_ephemeral_port().expect("qmp port");
        let adb_port = allocate_ephemeral_port().expect("adb port");
        let supervisor = QemuWhpxSupervisor::new(false);

        supervisor
            .start(QemuLaunchConfig {
                instance_id: "whpx-smoke".to_string(),
                vcpu_count: 1,
                memory_mb: 128,
                graphics_backend: GraphicsBackend::SwiftShaderFallback,
                disk_path: None,
                iso_path: None,
                qmp_port,
                adb_host_port: adb_port,
                headless: true,
                enable_audio: false,
            })
            .expect("QEMU WHPX start");

        let status = supervisor
            .query_qmp_status()
            .expect("QMP query-status should respond");
        assert!(!status.is_empty());

        supervisor.stop().expect("QEMU clean shutdown");
        assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Uninitialized);
    }
}

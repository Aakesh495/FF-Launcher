mod display_window;

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ff_core::validation::validate_safe_segment;
use ff_core::{AppError, CoreResult};
use ff_diagnostics::{find_tool_path, query_free_disk_mb};
use ff_runtime_api::{
    GraphicsBackend, RuntimeBackend, RuntimeLifecycleState, RuntimeOverview,
    RuntimeProfileDescriptor,
};
use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};

use crate::display_window::{
    find_display_hwnd, focus_display_window, set_fullscreen, DisplayWindowSavedState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VmDriveFormat {
    Qcow2,
    Raw,
}

impl VmDriveFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Qcow2 => "qcow2",
            Self::Raw => "raw",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VmDriveSpec {
    pub path: PathBuf,
    pub format: VmDriveFormat,
    pub readonly: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeManifest {
    pub runtime_id: String,
    pub version: String,
    pub android_api_level: u32,
    pub abi: String,
    pub backend_kind: String,
    pub image_sha256: String,
}

impl RuntimeManifest {
    pub fn load_and_validate(path: &Path) -> CoreResult<Self> {
        let content = std::fs::read_to_string(path).map_err(|err| {
            AppError::filesystem(format!(
                "failed to read runtime manifest {}: {err}",
                path.display()
            ))
        })?;
        let manifest: Self = serde_json::from_str(&content)
            .map_err(|err| AppError::validation(format!("invalid runtime manifest JSON: {err}")))?;
        if manifest.runtime_id.trim().is_empty() {
            return Err(AppError::validation("runtimeId cannot be empty"));
        }
        if manifest.android_api_level < 29 {
            return Err(AppError::validation("androidApiLevel must be >= 29"));
        }
        if manifest.abi != "x86_64" {
            return Err(AppError::validation("runtime ABI must be x86_64"));
        }
        if manifest.backend_kind != "qemu-whpx" {
            return Err(AppError::validation("backendKind must be qemu-whpx"));
        }
        if manifest.image_sha256.len() != 64
            || !manifest
                .image_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err(AppError::validation(
                "imageSha256 must be 64 lowercase hexadecimal characters",
            ));
        }
        Ok(manifest)
    }
}

/// Checks whether a local pure-64-bit AOSP bundle or PoC runtime image is provisioned.
pub fn has_provisioned_x86_64_runtime(runtimes_dir: &Path) -> bool {
    let aosp14_dir = runtimes_dir.join("android-14-x86_64").join("x86_64");
    let custom_dir = runtimes_dir.join("ff-aosp-x86_64");
    let poc_dir = runtimes_dir.join("poc");
    (aosp14_dir.join("kernel-ranchu").is_file() && aosp14_dir.join("system.img").is_file())
        || custom_dir.join("runtime-manifest.json").is_file()
        || poc_dir.join("android-x86_64-9.0-r2.iso").is_file()
        || poc_dir.join("kernel").is_file()
}

/// Checks whether a local pure ARM64 AOSP system bundle is provisioned for QEMU TCG evaluation.
pub fn has_provisioned_arm64_runtime(runtimes_dir: &Path) -> bool {
    let aosp14_arm64_dir = runtimes_dir.join("android-14-arm64").join("arm64-v8a");
    let custom_dir = runtimes_dir.join("ff-aosp-arm64");
    ((aosp14_arm64_dir.join("kernel-ranchu").is_file()
        || aosp14_arm64_dir.join("kernel").is_file())
        && aosp14_arm64_dir.join("system.img").is_file())
        || custom_dir.join("runtime-manifest.json").is_file()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QemuLaunchConfig {
    pub instance_id: String,
    pub vcpu_count: u8,
    pub memory_mb: u32,
    pub graphics_backend: GraphicsBackend,
    pub disk_path: Option<PathBuf>,
    pub iso_path: Option<PathBuf>,
    #[serde(default)]
    pub kernel_path: Option<PathBuf>,
    #[serde(default)]
    pub initrd_path: Option<PathBuf>,
    #[serde(default)]
    pub kernel_append: Option<String>,
    #[serde(default)]
    pub serial_port: Option<u16>,
    #[serde(default)]
    pub extra_drives: Vec<VmDriveSpec>,
    pub qmp_port: u16,
    pub adb_host_port: u16,
    pub headless: bool,
    pub enable_audio: bool,
}

impl Default for QemuLaunchConfig {
    fn default() -> Self {
        Self {
            instance_id: "default-x86_64".to_string(),
            vcpu_count: 4,
            memory_mb: 2048,
            graphics_backend: GraphicsBackend::Auto,
            disk_path: None,
            iso_path: None,
            kernel_path: None,
            initrd_path: None,
            kernel_append: None,
            serial_port: None,
            extra_drives: Vec::new(),
            qmp_port: 4444,
            adb_host_port: 5555,
            headless: true,
            enable_audio: false,
        }
    }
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
        if self.serial_port == Some(0) {
            return Err(AppError::validation(
                "serial_port must be non-zero when set",
            ));
        }
        if let Some(kernel) = &self.kernel_path {
            validate_non_empty_binary(kernel, "kernel image")?;
        }
        if let Some(initrd) = &self.initrd_path {
            validate_non_empty_binary(initrd, "initrd/ramdisk image")?;
        }
        if let Some(append) = &self.kernel_append {
            if append.contains('\0') || append.contains('\n') || append.contains('\r') {
                return Err(AppError::validation(
                    "kernel_append contains disallowed control characters",
                ));
            }
        }
        if let Some(disk) = &self.disk_path {
            validate_qcow2_image(disk)?;
        }
        for drive in &self.extra_drives {
            match drive.format {
                VmDriveFormat::Qcow2 => validate_qcow2_image(&drive.path)?,
                VmDriveFormat::Raw => validate_non_empty_binary(&drive.path, "raw block image")?,
            }
        }
        if let Some(iso) = &self.iso_path {
            validate_iso_image(iso)?;
        }
        Ok(())
    }
}

fn validate_non_empty_binary(path: &Path, label: &str) -> CoreResult<()> {
    if !path.is_file() {
        return Err(AppError::filesystem(format!(
            "{label} does not exist: {}",
            path.display()
        )));
    }
    let len = std::fs::metadata(path)
        .map_err(|err| AppError::filesystem(format!("failed to stat {label}: {err}")))?
        .len();
    if len < 512 {
        return Err(AppError::validation(format!(
            "corrupt or truncated {label} ({len} bytes): {}",
            path.display()
        )));
    }
    Ok(())
}

fn validate_qcow2_image(disk: &Path) -> CoreResult<()> {
    if !disk.is_file() {
        return Err(AppError::filesystem(format!(
            "disk image does not exist: {}",
            disk.display()
        )));
    }
    let mut file = File::open(disk)
        .map_err(|err| AppError::filesystem(format!("failed to open disk image: {err}")))?;
    let len = file
        .metadata()
        .map_err(|err| AppError::filesystem(format!("failed to stat disk image: {err}")))?
        .len();
    if len < 512 {
        return Err(AppError::validation(format!(
            "corrupt or truncated qcow2 disk image ({} bytes): {}",
            len,
            disk.display()
        )));
    }
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)
        .map_err(|err| AppError::filesystem(format!("failed to read disk image header: {err}")))?;
    if &magic != b"QFI\xfb" {
        return Err(AppError::validation(format!(
            "invalid qcow2 header in disk image: {}",
            disk.display()
        )));
    }
    Ok(())
}

fn validate_iso_image(iso: &Path) -> CoreResult<()> {
    if !iso.is_file() {
        return Err(AppError::filesystem(format!(
            "boot ISO does not exist: {}",
            iso.display()
        )));
    }
    let mut file = File::open(iso)
        .map_err(|err| AppError::filesystem(format!("failed to open boot ISO: {err}")))?;
    let len = file
        .metadata()
        .map_err(|err| AppError::filesystem(format!("failed to stat boot ISO: {err}")))?
        .len();
    if len < 36_864 {
        return Err(AppError::validation(format!(
            "corrupt or truncated ISO image ({} bytes): {}",
            len,
            iso.display()
        )));
    }
    let mut sector = vec![0u8; 32_776];
    file.read_exact(&mut sector)
        .map_err(|err| AppError::filesystem(format!("failed to read ISO descriptor: {err}")))?;
    if &sector[0x8001..0x8006] != b"CD001" {
        return Err(AppError::validation(format!(
            "invalid ISO 9660 primary volume descriptor: {}",
            iso.display()
        )));
    }
    Ok(())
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
        "qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt".to_string(),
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

    if let Some(serial_port) = cfg.serial_port {
        args.extend([
            "-serial".to_string(),
            format!("tcp:127.0.0.1:{serial_port},server=on,wait=off"),
        ]);
    }

    if let Some(kernel) = &cfg.kernel_path {
        args.extend(["-kernel".to_string(), kernel.display().to_string()]);
    }
    if let Some(initrd) = &cfg.initrd_path {
        args.extend(["-initrd".to_string(), initrd.display().to_string()]);
    }
    if let Some(append) = &cfg.kernel_append {
        args.extend(["-append".to_string(), append.clone()]);
    }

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
            GraphicsBackend::Auto | GraphicsBackend::Vulkan | GraphicsBackend::Direct3D11Angle => {
                "sdl,gl=on"
            }
        };
        let vga_device = match cfg.graphics_backend {
            GraphicsBackend::SwiftShaderFallback => "virtio-vga",
            GraphicsBackend::Auto | GraphicsBackend::Vulkan | GraphicsBackend::Direct3D11Angle => {
                "virtio-vga-gl"
            }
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

    for drive in &cfg.extra_drives {
        let readonly_opt = if drive.readonly { ",readonly=on" } else { "" };
        args.extend([
            "-drive".to_string(),
            format!(
                "if=virtio,file={},format={}{}",
                drive.path.display(),
                drive.format.as_str(),
                readonly_opt
            ),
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

pub fn resolve_emulator_path() -> CoreResult<PathBuf> {
    find_tool_path(
        "emulator.exe",
        &[r"D:\Aakesh\Tools\android-emulator\emulator\emulator.exe"],
    )
    .ok_or_else(|| AppError::runtime("AOSP emulator.exe was not found on host"))
}

/// Configuration for booting a pure 64-bit AOSP runtime via the WHPX + `gfxstream`
/// QEMU backend (`emulator.exe -accel on -gpu host`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GfxstreamLaunchConfig {
    pub avd_name: String,
    pub runtime_root: PathBuf,
    pub sysdir: PathBuf,
    pub avd_home: PathBuf,
    pub vcpu_count: u8,
    pub memory_mb: u32,
    pub width: u32,
    pub height: u32,
    pub dpi: u16,
    pub graphics_backend: GraphicsBackend,
    pub console_port: u16,
    pub qmp_port: u16,
    pub headless: bool,
    pub enable_audio: bool,
}

impl GfxstreamLaunchConfig {
    /// Constructs a validated default configuration pointing to `<runtimes_dir>/android-14-x86_64`.
    pub fn for_android14(runtimes_dir: &Path, qmp_port: u16) -> Self {
        let runtime_root = runtimes_dir.join("android-14-x86_64");
        Self {
            avd_name: "ff_a14_x86_64".to_string(),
            sysdir: runtime_root.join("x86_64"),
            avd_home: runtime_root.join("avd"),
            runtime_root,
            vcpu_count: 4,
            memory_mb: 3072,
            width: 1280,
            height: 720,
            dpi: 240,
            graphics_backend: GraphicsBackend::Auto,
            console_port: 5574,
            qmp_port,
            headless: true,
            enable_audio: false,
        }
    }

    pub fn adb_serial(&self) -> String {
        format!("emulator-{}", self.console_port)
    }

    pub fn validate(&self) -> CoreResult<()> {
        validate_safe_segment(&self.avd_name)?;
        if self.vcpu_count == 0 || self.vcpu_count > 32 {
            return Err(AppError::validation("vcpu_count must be between 1 and 32"));
        }
        if self.memory_mb < 512 {
            return Err(AppError::validation("memory_mb must be at least 512 MB"));
        }
        if self.width < 320 || self.height < 320 || self.dpi < 120 {
            return Err(AppError::validation(
                "display resolution or DPI below minimum threshold",
            ));
        }
        if self.console_port < 5554
            || self.console_port > 5584
            || !self.console_port.is_multiple_of(2)
        {
            return Err(AppError::validation(
                "console_port must be an even port in 5554..=5584",
            ));
        }
        if self.qmp_port == 0 {
            return Err(AppError::validation("qmp_port must be non-zero"));
        }
        for required in ["kernel-ranchu", "ramdisk.img", "system.img", "vendor.img"] {
            validate_non_empty_binary(&self.sysdir.join(required), required)?;
        }
        Ok(())
    }
}

/// Ensures the FF Launcher self-contained AVD descriptor (`<avd_home>/<avd_name>.ini` and
/// `.avd/config.ini`) exists without wiping an existing persistent `userdata-qemu.img`.
pub fn ensure_aosp_avd_config(cfg: &GfxstreamLaunchConfig) -> CoreResult<PathBuf> {
    cfg.validate()?;
    let avd_dir = cfg.avd_home.join(format!("{}.avd", cfg.avd_name));
    let avd_ini = cfg.avd_home.join(format!("{}.ini", cfg.avd_name));
    std::fs::create_dir_all(&avd_dir).map_err(|err| {
        AppError::filesystem(format!(
            "failed creating AVD dir {}: {err}",
            avd_dir.display()
        ))
    })?;

    let ini_content = format!(
        "avd.ini.encoding=UTF-8\npath={}\npath.rel=avd\\{}.avd\ntarget=android-34\n",
        avd_dir.display(),
        cfg.avd_name
    );
    std::fs::write(&avd_ini, ini_content)
        .map_err(|err| AppError::filesystem(format!("failed writing AVD ini: {err}")))?;

    let gpu_mode = map_gfxstream_gpu_mode(cfg.graphics_backend);
    let sysdir_str = cfg.sysdir.display().to_string();
    let config_content = format!(
        "AvdId={avd}\n\
         abi.type=x86_64\n\
         avd.ini.displayname=FF AOSP 14 x86_64\n\
         disk.dataPartition.size=2048M\n\
         fastboot.forceColdBoot=yes\n\
         hw.arc=false\n\
         hw.battery=yes\n\
         hw.camera.back=none\n\
         hw.camera.front=none\n\
         hw.cpu.arch=x86_64\n\
         hw.cpu.ncore={vcpus}\n\
         hw.dPad=no\n\
         hw.device.name=ff_virt_phone\n\
         hw.gpu.enabled=yes\n\
         hw.gpu.mode={gpu_mode}\n\
         hw.initialOrientation=landscape\n\
         hw.keyboard=yes\n\
         hw.lcd.density={dpi}\n\
         hw.lcd.height={height}\n\
         hw.lcd.width={width}\n\
         hw.mainKeys=no\n\
         hw.ramSize={ram}\n\
         hw.sdCard=no\n\
         image.sysdir.1={sysdir}\\\n\
         runtime.network.latency=none\n\
         runtime.network.speed=full\n\
         showDeviceFrame=no\n\
         vm.heapSize=256\n",
        avd = cfg.avd_name,
        vcpus = cfg.vcpu_count,
        dpi = cfg.dpi,
        height = cfg.height,
        width = cfg.width,
        ram = cfg.memory_mb,
        sysdir = sysdir_str.trim_end_matches(['\\', '/']),
    );
    let config_path = avd_dir.join("config.ini");
    std::fs::write(&config_path, config_content)
        .map_err(|err| AppError::filesystem(format!("failed writing AVD config.ini: {err}")))?;
    Ok(config_path)
}

fn map_gfxstream_gpu_mode(backend: GraphicsBackend) -> &'static str {
    match backend {
        // Explicit `host` uses physical GPU Vulkan/GLES via gfxstream; avoid `-gpu auto`
        // because on AMD Radeon Windows systems it silently falls back to SwiftShader.
        GraphicsBackend::Auto | GraphicsBackend::Vulkan | GraphicsBackend::Direct3D11Angle => {
            "host"
        }
        GraphicsBackend::SwiftShaderFallback => "swiftshader",
    }
}

/// Builds shell-free WHPX + gfxstream emulator arguments (never uses software TCG).
pub fn build_emulator_args(cfg: &GfxstreamLaunchConfig) -> CoreResult<Vec<String>> {
    cfg.validate()?;
    let gpu_mode = map_gfxstream_gpu_mode(cfg.graphics_backend);
    let mut args = vec![
        "-avd".to_string(),
        cfg.avd_name.clone(),
        "-port".to_string(),
        cfg.console_port.to_string(),
        "-accel".to_string(),
        "on".to_string(),
        "-gpu".to_string(),
        gpu_mode.to_string(),
        "-no-metrics".to_string(),
        "-no-snapshot".to_string(),
        "-no-boot-anim".to_string(),
    ];
    if cfg.headless {
        args.push("-no-window".to_string());
    }
    if !cfg.enable_audio {
        args.push("-no-audio".to_string());
    }
    args.extend([
        "-qemu".to_string(),
        "-qmp".to_string(),
        format!("tcp:127.0.0.1:{},server=on,wait=off", cfg.qmp_port),
    ]);
    Ok(args)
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

/// Resolves an upstream `qemu-system-aarch64.exe` binary on host first (supporting standard
/// QEMU `-M virt -accel tcg -qmp` arguments), falling back to bundled emulator binaries if absent.
pub fn resolve_qemu_aarch64_path() -> CoreResult<PathBuf> {
    find_tool_path(
        "qemu-system-aarch64.exe",
        &[
            r"D:\Aakesh\Tools\qemu\qemu-system-aarch64.exe",
            r"C:\Program Files\qemu\qemu-system-aarch64.exe",
            r"D:\Aakesh\Tools\android-emulator\emulator\qemu\windows-x86_64\qemu-system-aarch64-headless.exe",
            r"D:\Aakesh\Tools\android-emulator\emulator\qemu\windows-x86_64\qemu-system-aarch64.exe",
        ],
    )
    .ok_or_else(|| AppError::runtime("qemu-system-aarch64.exe was not found on host"))
}

/// Experimental ARM64 (`arm64-v8a`) QEMU TCG launch configuration for x86_64 Windows hosts.
/// WHPX cannot execute ARM64 guest instructions on an x86_64 CPU, so this profile always uses
/// multi-threaded TCG software CPU emulation (`-accel tcg,thread=multi`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arm64TcgLaunchConfig {
    pub instance_id: String,
    pub sysdir: PathBuf,
    pub vcpu_count: u8,
    pub memory_mb: u32,
    pub qmp_port: u16,
    pub adb_host_port: u16,
    pub headless: bool,
}

impl Arm64TcgLaunchConfig {
    pub fn for_android14_arm64(runtimes_dir: &Path, qmp_port: u16) -> Self {
        Self {
            instance_id: "default-arm64-tcg".to_string(),
            sysdir: runtimes_dir.join("android-14-arm64").join("arm64-v8a"),
            vcpu_count: 4,
            memory_mb: 3072,
            qmp_port,
            adb_host_port: 5577,
            headless: true,
        }
    }

    pub fn validate(&self) -> CoreResult<()> {
        validate_safe_segment(&self.instance_id)?;
        if self.vcpu_count == 0 || self.vcpu_count > 16 {
            return Err(AppError::validation(
                "arm64 TCG vcpu_count must be between 1 and 16",
            ));
        }
        if self.memory_mb < 1024 {
            return Err(AppError::validation(
                "arm64 TCG memory_mb must be at least 1024 MB",
            ));
        }
        if self.qmp_port == 0 || self.adb_host_port == 0 {
            return Err(AppError::validation("ports must be non-zero"));
        }
        let has_kernel =
            self.sysdir.join("kernel-ranchu").is_file() || self.sysdir.join("kernel").is_file();
        if !has_kernel {
            return Err(AppError::runtime(format!(
                "missing ARM64 Android kernel image in {}",
                self.sysdir.display()
            )));
        }
        for required in ["ramdisk.img", "system.img", "vendor.img"] {
            validate_non_empty_binary(&self.sysdir.join(required), required)?;
        }
        Ok(())
    }
}

/// Builds shell-free arguments for `qemu-system-aarch64` under multi-threaded TCG emulation.
pub fn build_arm64_tcg_args(cfg: &Arm64TcgLaunchConfig) -> CoreResult<Vec<String>> {
    cfg.validate()?;
    let kernel_path = if cfg.sysdir.join("kernel-ranchu").is_file() {
        cfg.sysdir.join("kernel-ranchu")
    } else {
        cfg.sysdir.join("kernel")
    };
    let mut args = vec![
        "-name".to_string(),
        format!("ff-arm64-{}", cfg.instance_id),
        "-M".to_string(),
        "virt,gic-version=3".to_string(),
        "-cpu".to_string(),
        "cortex-a57".to_string(),
        "-accel".to_string(),
        "tcg,thread=multi".to_string(),
        "-smp".to_string(),
        cfg.vcpu_count.to_string(),
        "-m".to_string(),
        format!("{}M", cfg.memory_mb),
        "-kernel".to_string(),
        kernel_path.display().to_string(),
        "-initrd".to_string(),
        cfg.sysdir.join("ramdisk.img").display().to_string(),
        "-drive".to_string(),
        format!(
            "file={},if=virtio,format=raw,readonly=on",
            cfg.sysdir.join("system.img").display()
        ),
        "-drive".to_string(),
        format!(
            "file={},if=virtio,format=raw,readonly=on",
            cfg.sysdir.join("vendor.img").display()
        ),
        "-netdev".to_string(),
        format!(
            "user,id=net0,hostfwd=tcp:127.0.0.1:{}-:5555",
            cfg.adb_host_port
        ),
        "-device".to_string(),
        "virtio-net-pci,netdev=net0".to_string(),
        "-qmp".to_string(),
        format!("tcp:127.0.0.1:{},server=on,wait=off", cfg.qmp_port),
        "-no-reboot".to_string(),
    ];
    if cfg.headless {
        args.push("-nographic".to_string());
    }
    Ok(args)
}

/// Enumerates all supported FF Launcher runtime profiles and their honest host capability state.
pub fn detect_runtime_profiles(
    runtimes_dir: &Path,
    active_runtime_id: &str,
) -> Vec<RuntimeProfileDescriptor> {
    let x86_toolchain_ready = resolve_emulator_path().is_ok() || resolve_qemu_system_path().is_ok();
    let x86_image_ready = has_provisioned_x86_64_runtime(runtimes_dir);
    let arm64_toolchain_ready = resolve_qemu_aarch64_path().is_ok();
    let arm64_image_ready = has_provisioned_arm64_runtime(runtimes_dir);

    let normalized_active = if active_runtime_id == "ff-aosp-arm64-tcg" {
        "ff-aosp-arm64-tcg"
    } else {
        "ff-aosp-x86_64"
    };

    let x86_prereq = if !x86_toolchain_ready {
        Some("Install AOSP Emulator or QEMU x86_64 binaries before launching.".to_string())
    } else if !x86_image_ready {
        Some(format!(
            "Provision AOSP 14 x86_64 image files under {}.",
            runtimes_dir
                .join("android-14-x86_64")
                .join("x86_64")
                .display()
        ))
    } else {
        None
    };

    let arm64_prereq = if !arm64_toolchain_ready {
        Some("qemu-system-aarch64.exe was not found on this host.".to_string())
    } else if !arm64_image_ready {
        Some(format!(
            "AOSP 14 ARM64 system image is not provisioned under {} (official Google ARM64 Play images cannot be redistributed without MADA licensing; requires clean AOSP arm64-v8a build).",
            runtimes_dir.join("android-14-arm64").join("arm64-v8a").display()
        ))
    } else {
        None
    };

    vec![
        RuntimeProfileDescriptor {
            runtime_id: "ff-aosp-x86_64".to_string(),
            display_name: "FF AOSP 14 x86_64 (WHPX + gfxstream)".to_string(),
            target_android_version: "Android 14 (API 34)".to_string(),
            supported_abis: vec!["x86_64".to_string()],
            backend_kind: "qemu-whpx-gfxstream".to_string(),
            whpx_accelerated: true,
            hardware_gpu_supported: true,
            arm_translation_available: false,
            gms_available: false,
            toolchain_ready: x86_toolchain_ready,
            image_provisioned: x86_image_ready,
            is_active: normalized_active == "ff-aosp-x86_64",
            performance_note: "Primary high-performance runtime using Windows Hypervisor Platform (WHPX) and host GPU Vulkan/ANGLE gfxstream. Pure 64-bit x86_64 Android 14 with no unverified binary translation.".to_string(),
            missing_prerequisite: x86_prereq,
        },
        RuntimeProfileDescriptor {
            runtime_id: "ff-aosp-arm64-tcg".to_string(),
            display_name: "FF AOSP 14 ARM64 (QEMU TCG Emulation — Experimental)".to_string(),
            target_android_version: "Android 14 (API 34)".to_string(),
            supported_abis: vec!["arm64-v8a".to_string(), "armeabi-v7a".to_string()],
            backend_kind: "qemu-aarch64-tcg".to_string(),
            whpx_accelerated: false,
            hardware_gpu_supported: false,
            arm_translation_available: false,
            gms_available: false,
            toolchain_ready: arm64_toolchain_ready,
            image_provisioned: arm64_image_ready,
            is_active: normalized_active == "ff-aosp-arm64-tcg",
            performance_note: "Software TCG instruction emulation on x86_64 Windows hosts (~5-15x slower than x86_64 WHPX; high CPU overhead, no WHPX hardware acceleration). Intended only for compatibility verification, not real-time 60 FPS Free Fire play.".to_string(),
            missing_prerequisite: arm64_prereq,
        },
    ]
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
        self.create_qcow2_checked(target, size_mb, 16)
    }

    /// Reuses an existing valid writable `qcow2` userdata disk across restarts, or creates
    /// a new one when absent (`Ok(true)` if newly created, `Ok(false)` if preserved).
    pub fn ensure_persistent_userdata_qcow2(
        &self,
        target: &Path,
        size_mb: u32,
    ) -> CoreResult<bool> {
        if target.exists() {
            validate_qcow2_image(target)?;
            return Ok(false);
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                AppError::filesystem(format!(
                    "failed creating runtime disk dir {}: {err}",
                    parent.display()
                ))
            })?;
        }
        self.create_qcow2(target, size_mb)?;
        Ok(true)
    }

    pub fn create_qcow2_checked(
        &self,
        target: &Path,
        size_mb: u32,
        reserve_free_mb: u64,
    ) -> CoreResult<()> {
        if size_mb < 64 {
            return Err(AppError::validation("qcow2 image must be at least 64 MB"));
        }
        let avail_mb = query_free_disk_mb(target);
        validate_storage_headroom(avail_mb, reserve_free_mb)?;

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
            .map_err(|err| {
                AppError::runtime(format!("failed to execute qemu-img snapshot: {err}"))
            })?;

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

pub fn validate_storage_headroom(available_mb: Option<u64>, required_mb: u64) -> CoreResult<()> {
    if let Some(avail) = available_mb {
        if avail < required_mb {
            return Err(AppError::filesystem(format!(
                "insufficient disk space: {avail} MB available, {required_mb} MB required"
            )));
        }
    }
    Ok(())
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
        let _ = stream.set_nodelay(true);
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
        self.send_json_payload(&payload)
    }

    pub fn execute_with_args(
        &mut self,
        command: &str,
        arguments: serde_json::Value,
    ) -> CoreResult<serde_json::Value> {
        let payload = serde_json::json!({
            "execute": command,
            "arguments": arguments
        });
        self.send_json_payload(&payload)
    }

    fn send_json_payload(&mut self, payload: &serde_json::Value) -> CoreResult<serde_json::Value> {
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

    pub fn send_input_events(&mut self, events: &[QmpInputEvent]) -> CoreResult<u64> {
        if events.is_empty() {
            return Ok(0);
        }
        let qmp_events = encode_qmp_input_events(events)?;
        let t0 = Instant::now();
        let _ = self.execute_with_args(
            "input-send-event",
            serde_json::json!({ "events": qmp_events }),
        )?;
        Ok(t0.elapsed().as_micros() as u64)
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QmpInputEvent {
    Key { qcode: String, down: bool },
    AbsMove { norm_x: f64, norm_y: f64 },
    MouseButton { button: String, down: bool },
    RelMove { dx: i32, dy: i32 },
    Tap { norm_x: f64, norm_y: f64 },
}

pub fn validate_qcode(raw: &str) -> CoreResult<&str> {
    let trimmed = raw.trim();
    let valid = matches!(
        trimmed,
        "a" | "b"
            | "c"
            | "d"
            | "e"
            | "f"
            | "g"
            | "h"
            | "i"
            | "j"
            | "k"
            | "l"
            | "m"
            | "n"
            | "o"
            | "p"
            | "q"
            | "r"
            | "s"
            | "t"
            | "u"
            | "v"
            | "w"
            | "x"
            | "y"
            | "z"
            | "0"
            | "1"
            | "2"
            | "3"
            | "4"
            | "5"
            | "6"
            | "7"
            | "8"
            | "9"
            | "spc"
            | "ret"
            | "esc"
            | "tab"
            | "shift"
            | "shift_r"
            | "ctrl"
            | "ctrl_r"
            | "alt"
            | "alt_r"
            | "up"
            | "down"
            | "left"
            | "right"
            | "home"
            | "back"
            | "backspace"
            | "delete"
            | "f1"
            | "f2"
            | "f3"
            | "f4"
            | "f5"
            | "f6"
            | "f7"
            | "f8"
            | "f9"
            | "f10"
            | "f11"
            | "f12"
            | "minus"
            | "equal"
            | "comma"
            | "dot"
            | "slash"
    );
    if !valid {
        return Err(AppError::validation(format!(
            "unsupported QMP keyboard code '{raw}'"
        )));
    }
    Ok(trimmed)
}

fn validate_mouse_button(raw: &str) -> CoreResult<&str> {
    let trimmed = raw.trim();
    if matches!(trimmed, "left" | "right" | "middle") {
        Ok(trimmed)
    } else {
        Err(AppError::validation(format!(
            "unsupported mouse button '{raw}'"
        )))
    }
}

fn norm_to_qmp_abs(val: f64) -> CoreResult<u32> {
    if !val.is_finite() || !(0.0..=1.0).contains(&val) {
        return Err(AppError::validation(format!(
            "normalized pointer coordinate {val} must be within 0.0..=1.0"
        )));
    }
    Ok((val * 32767.0).round() as u32)
}

fn encode_qmp_input_events(events: &[QmpInputEvent]) -> CoreResult<Vec<serde_json::Value>> {
    let mut out = Vec::with_capacity(events.len() * 2);
    for ev in events {
        match ev {
            QmpInputEvent::Key { qcode, down } => {
                let code = validate_qcode(qcode)?;
                out.push(serde_json::json!({
                    "type": "key",
                    "data": { "down": down, "key": { "type": "qcode", "data": code } }
                }));
            }
            QmpInputEvent::AbsMove { norm_x, norm_y } => {
                let ax = norm_to_qmp_abs(*norm_x)?;
                let ay = norm_to_qmp_abs(*norm_y)?;
                out.push(
                    serde_json::json!({ "type": "abs", "data": { "axis": "x", "value": ax } }),
                );
                out.push(
                    serde_json::json!({ "type": "abs", "data": { "axis": "y", "value": ay } }),
                );
            }
            QmpInputEvent::MouseButton { button, down } => {
                let btn = validate_mouse_button(button)?;
                out.push(serde_json::json!({
                    "type": "btn",
                    "data": { "down": down, "button": btn }
                }));
            }
            QmpInputEvent::RelMove { dx, dy } => {
                let clamped_x = (*dx).clamp(-4096, 4096);
                let clamped_y = (*dy).clamp(-4096, 4096);
                out.push(serde_json::json!({ "type": "rel", "data": { "axis": "x", "value": clamped_x } }));
                out.push(serde_json::json!({ "type": "rel", "data": { "axis": "y", "value": clamped_y } }));
            }
            QmpInputEvent::Tap { norm_x, norm_y } => {
                let ax = norm_to_qmp_abs(*norm_x)?;
                let ay = norm_to_qmp_abs(*norm_y)?;
                out.push(
                    serde_json::json!({ "type": "abs", "data": { "axis": "x", "value": ax } }),
                );
                out.push(
                    serde_json::json!({ "type": "abs", "data": { "axis": "y", "value": ay } }),
                );
                out.push(serde_json::json!({ "type": "btn", "data": { "down": true, "button": "left" } }));
                out.push(serde_json::json!({ "type": "btn", "data": { "down": false, "button": "left" } }));
            }
        }
    }
    Ok(out)
}

struct RunningVm {
    child: Child,
    instance_id: String,
    qmp_port: u16,
    adb_serial: String,
    graceful_stop_timeout: Duration,
}

pub struct QemuWhpxSupervisor {
    active: Mutex<Option<RunningVm>>,
    qmp_conn: Mutex<Option<QmpClient>>,
    last_error: Mutex<Option<String>>,
    display_state: Mutex<Option<DisplayWindowSavedState>>,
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
            qmp_conn: Mutex::new(None),
            last_error: Mutex::new(None),
            display_state: Mutex::new(None),
            image_installed,
        }
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|g| g.clone())
    }

    pub fn clear_last_error(&self) {
        if let Ok(mut guard) = self.last_error.lock() {
            *guard = None;
        }
    }

    pub fn active_adb_serial(&self) -> Option<String> {
        self.active
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|vm| vm.adb_serial.clone()))
    }

    pub fn active_pid(&self) -> Option<u32> {
        self.active
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|vm| vm.child.id()))
    }

    pub fn has_display_window(&self) -> bool {
        self.active_pid().and_then(find_display_hwnd).is_some()
    }

    pub fn is_display_fullscreen(&self) -> bool {
        self.display_state
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.is_fullscreen))
            .unwrap_or(false)
    }

    pub fn focus_display_window(&self) -> CoreResult<()> {
        let pid = self
            .active_pid()
            .ok_or_else(|| AppError::runtime("no active VM instance"))?;
        focus_display_window(pid)?;
        Ok(())
    }

    pub fn set_display_fullscreen(&self, enable: bool) -> CoreResult<bool> {
        let pid = self
            .active_pid()
            .ok_or_else(|| AppError::runtime("no active VM instance"))?;
        let mut disp_guard = self
            .display_state
            .lock()
            .map_err(|_| AppError::runtime("display window lock poisoned"))?;
        set_fullscreen(&mut disp_guard, pid, enable)
    }

    fn check_not_running_or_reclaim(guard: &mut Option<RunningVm>) -> CoreResult<()> {
        if let Some(vm) = guard.as_mut() {
            match vm.child.try_wait() {
                Ok(None) => {
                    return Err(AppError::runtime(
                        "a runtime VM instance is already running",
                    ));
                }
                Ok(Some(status)) => {
                    if let Some(exited_vm) = guard.take() {
                        let stderr_tail = drain_child_stderr(exited_vm.child);
                        warn!(
                            instance_id = %exited_vm.instance_id,
                            status = %status,
                            stderr = %stderr_tail,
                            "reclaiming crashed VM child before restart"
                        );
                    }
                }
                Err(err) => {
                    warn!("failed polling stale VM state before start: {err}");
                    *guard = None;
                }
            }
        }
        Ok(())
    }

    pub fn start(&self, cfg: QemuLaunchConfig) -> CoreResult<()> {
        let mut guard = self
            .active
            .lock()
            .map_err(|_| AppError::runtime("VM supervisor lock poisoned"))?;
        Self::check_not_running_or_reclaim(&mut guard)?;

        let qemu_exe = resolve_qemu_system_path()?;
        let args = build_qemu_args(&cfg)?;

        info!(
            instance_id = %cfg.instance_id,
            qmp_port = cfg.qmp_port,
            adb_host_port = cfg.adb_host_port,
            "starting QEMU WHPX runtime process"
        );

        let child = Command::new(qemu_exe)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| AppError::runtime(format!("failed to spawn QEMU: {err}")))?;

        if let Ok(mut err_guard) = self.last_error.lock() {
            *err_guard = None;
        }
        let adb_serial = format!("127.0.0.1:{}", cfg.adb_host_port);
        *guard = Some(RunningVm {
            child,
            instance_id: cfg.instance_id,
            qmp_port: cfg.qmp_port,
            adb_serial,
            graceful_stop_timeout: Duration::from_secs(3),
        });
        Ok(())
    }

    /// Launches the pure 64-bit AOSP image using WHPX + `gfxstream` host GPU acceleration.
    pub fn start_gfxstream(&self, cfg: GfxstreamLaunchConfig) -> CoreResult<()> {
        let mut guard = self
            .active
            .lock()
            .map_err(|_| AppError::runtime("VM supervisor lock poisoned"))?;
        Self::check_not_running_or_reclaim(&mut guard)?;

        let emu_exe = resolve_emulator_path()?;
        ensure_aosp_avd_config(&cfg)?;
        let args = build_emulator_args(&cfg)?;
        let adb_serial = cfg.adb_serial();

        info!(
            avd = %cfg.avd_name,
            qmp_port = cfg.qmp_port,
            adb_serial = %adb_serial,
            gpu_mode = %map_gfxstream_gpu_mode(cfg.graphics_backend),
            "starting WHPX + gfxstream AOSP runtime process"
        );

        let child = Command::new(emu_exe)
            .args(&args)
            .env("ANDROID_AVD_HOME", &cfg.avd_home)
            .env("ANDROID_EMULATOR_HOME", &cfg.runtime_root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| AppError::runtime(format!("failed to spawn AOSP emulator: {err}")))?;

        if let Ok(mut err_guard) = self.last_error.lock() {
            *err_guard = None;
        }
        *guard = Some(RunningVm {
            child,
            instance_id: cfg.avd_name,
            qmp_port: cfg.qmp_port,
            adb_serial,
            graceful_stop_timeout: Duration::from_secs(12),
        });
        Ok(())
    }

    pub fn restart(&self, cfg: QemuLaunchConfig) -> CoreResult<()> {
        info!(instance_id = %cfg.instance_id, "restarting QEMU WHPX runtime instance");
        self.stop()?;
        self.start(cfg)
    }

    pub fn restart_gfxstream(&self, cfg: GfxstreamLaunchConfig) -> CoreResult<()> {
        info!(avd = %cfg.avd_name, "restarting WHPX + gfxstream runtime instance");
        self.stop()?;
        self.start_gfxstream(cfg)
    }

    /// Forcefully terminates the active VM process tree (`taskkill /F /T` on Windows)
    /// to test or recover from an abrupt VM crash without QMP `quit`.
    pub fn terminate_active_child_for_recovery(&self) -> CoreResult<()> {
        if let Ok(mut qmp_guard) = self.qmp_conn.lock() {
            *qmp_guard = None;
        }
        let mut guard = self
            .active
            .lock()
            .map_err(|_| AppError::runtime("VM supervisor lock poisoned"))?;
        let Some(vm) = guard.as_mut() else {
            return Err(AppError::runtime("no active VM instance to terminate"));
        };
        let pid = vm.child.id();
        #[cfg(windows)]
        {
            let _ = Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .output();
        }
        let _ = vm.child.kill();
        let _ = vm.child.wait();
        Ok(())
    }

    pub fn query_qmp_status(&self) -> CoreResult<String> {
        if let Ok(mut qmp_guard) = self.qmp_conn.lock() {
            *qmp_guard = None;
        }
        let port = self.active_qmp_port()?;
        self.with_persistent_qmp(port, |qmp| qmp.query_status())
    }

    /// Dispatches low-latency keyboard/mouse/tap events over the persistent TCP_NODELAY QMP socket.
    /// Returns elapsed dispatch duration in microseconds.
    pub fn send_input_events(&self, events: &[QmpInputEvent]) -> CoreResult<u64> {
        let port = self.active_qmp_port()?;
        self.with_persistent_qmp(port, |qmp| qmp.send_input_events(events))
    }

    fn active_qmp_port(&self) -> CoreResult<u16> {
        let mut guard = self
            .active
            .lock()
            .map_err(|_| AppError::runtime("VM supervisor lock poisoned"))?;
        let vm = guard
            .as_mut()
            .ok_or_else(|| AppError::runtime("no active VM instance"))?;
        if let Ok(Some(exit)) = vm.child.try_wait() {
            if let Some(exited_vm) = guard.take() {
                let stderr_tail = drain_child_stderr(exited_vm.child);
                let msg = if stderr_tail.is_empty() {
                    format!("VM exited prematurely with status {exit}")
                } else {
                    format!("VM exited prematurely with status {exit}: {stderr_tail}")
                };
                error!(instance_id = %exited_vm.instance_id, "{msg}");
                if let Ok(mut err_guard) = self.last_error.lock() {
                    *err_guard = Some(msg.clone());
                }
                return Err(AppError::runtime(msg));
            }
            return Err(AppError::runtime(format!(
                "VM exited prematurely with status {exit}"
            )));
        }
        Ok(vm.qmp_port)
    }

    fn with_persistent_qmp<T>(
        &self,
        port: u16,
        mut op: impl FnMut(&mut QmpClient) -> CoreResult<T>,
    ) -> CoreResult<T> {
        let mut qmp_guard = self
            .qmp_conn
            .lock()
            .map_err(|_| AppError::runtime("QMP connection mutex poisoned"))?;

        if let Some(client) = qmp_guard.as_mut() {
            match op(client) {
                Ok(val) => return Ok(val),
                Err(_) => {
                    *qmp_guard = None;
                }
            }
        }

        let mut fresh = QmpClient::connect_with_retry(port, Duration::from_secs(8))?;
        let res = op(&mut fresh);
        if res.is_ok() {
            *qmp_guard = Some(fresh);
        }
        res
    }

    pub fn stop(&self) -> CoreResult<()> {
        if let Ok(mut qmp_guard) = self.qmp_conn.lock() {
            *qmp_guard = None;
        }
        if let Ok(mut err_guard) = self.last_error.lock() {
            *err_guard = None;
        }
        if let Ok(mut disp_guard) = self.display_state.lock() {
            *disp_guard = None;
        }
        let mut guard = self
            .active
            .lock()
            .map_err(|_| AppError::runtime("VM supervisor lock poisoned"))?;
        let Some(mut vm) = guard.take() else {
            return Ok(());
        };

        if vm.adb_serial.starts_with("emulator-") {
            if let Some(adb_exe) =
                find_tool_path("adb.exe", &[r"D:\Aakesh\Tools\platform-tools\adb.exe"])
            {
                let _ = Command::new(&adb_exe)
                    .args(["-s", &vm.adb_serial, "shell", "sync"])
                    .output();
                let _ = Command::new(&adb_exe)
                    .args(["-s", &vm.adb_serial, "shell", "reboot", "-p"])
                    .output();
                let poweroff_deadline = Instant::now() + Duration::from_secs(6);
                while Instant::now() < poweroff_deadline {
                    if let Ok(Some(_)) = vm.child.try_wait() {
                        info!(instance_id = %vm.instance_id, "WHPX runtime powered off cleanly via guest shutdown");
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_millis(150));
                }
            }
        }

        if let Ok(mut qmp) = QmpClient::connect_with_retry(vm.qmp_port, Duration::from_secs(2)) {
            if let Err(err) = qmp.quit() {
                warn!("QMP quit failed, falling back to terminate: {err}");
            }
        }

        let deadline = Instant::now() + vm.graceful_stop_timeout;
        loop {
            match vm.child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                _ => {
                    #[cfg(windows)]
                    {
                        let pid = vm.child.id();
                        let _ = Command::new("taskkill")
                            .args(["/F", "/T", "/PID", &pid.to_string()])
                            .output();
                    }
                    let _ = vm.child.kill();
                    let _ = vm.child.wait();
                    break;
                }
            }
        }

        info!(instance_id = %vm.instance_id, "WHPX runtime stopped");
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
                Ok(Some(status)) => {
                    if let Some(exited_vm) = guard.take() {
                        let stderr_tail = drain_child_stderr(exited_vm.child);
                        let msg = format!("VM exited unexpectedly ({status}): {stderr_tail}");
                        warn!(instance_id = %exited_vm.instance_id, "{msg}");
                        if let Ok(mut err_guard) = self.last_error.lock() {
                            *err_guard = Some(msg);
                        }
                    }
                    RuntimeLifecycleState::Error
                }
                Err(_) => RuntimeLifecycleState::Error,
            }
        } else if self.last_error.lock().map(|g| g.is_some()).unwrap_or(false) {
            RuntimeLifecycleState::Error
        } else if self.image_installed {
            RuntimeLifecycleState::Stopped
        } else {
            RuntimeLifecycleState::Uninitialized
        }
    }
}

fn drain_child_stderr(mut child: Child) -> String {
    let Some(mut stderr) = child.stderr.take() else {
        return String::new();
    };
    let mut buf = String::new();
    let _ = stderr.read_to_string(&mut buf);
    buf.trim().chars().take(500).collect()
}

impl RuntimeBackend for QemuWhpxSupervisor {
    fn overview(&self) -> CoreResult<RuntimeOverview> {
        let qemu_ready = resolve_qemu_system_path().is_ok();
        let state = self.lifecycle_state();
        let summary = match (qemu_ready, self.image_installed) {
            (true, true) => "WHPX QEMU + AOSP gfxstream hardware runtime ready.".to_string(),
            (true, false) => {
                "QEMU 10.2 WHPX supervisor verified; AOSP system image provisioning pending."
                    .to_string()
            }
            (false, _) => "QEMU binary not found on host.".to_string(),
        };

        Ok(RuntimeOverview {
            runtime_id: "ff-aosp-x86_64".to_string(),
            runtime_name: "FF Android Runtime".to_string(),
            runtime_version: "0.3.0-whpx-gfxstream".to_string(),
            target_android_version: "Android 14 (AOSP x86_64 pure 64-bit)".to_string(),
            target_abi: "x86_64".to_string(),
            backend_kind: "qemu-whpx-gfxstream".to_string(),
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
            qmp_port: 4444,
            adb_host_port: 5555,
            headless: true,
            enable_audio: false,
            ..QemuLaunchConfig::default()
        };
        assert!(build_qemu_args(&bad).is_err());

        let good = QemuLaunchConfig {
            instance_id: "default-x86_64".to_string(),
            ..bad
        };
        let args = build_qemu_args(&good).expect("valid args");
        assert!(args.iter().any(|a| a.contains("accel=whpx")));
        assert!(!args.iter().any(|a| a.contains("accel=tcg")));
        assert!(args
            .iter()
            .any(|a| a == "qemu64,+ssse3,+sse4.1,+sse4.2,+popcnt"));
        assert!(args
            .iter()
            .any(|a| a.contains("hostfwd=tcp:127.0.0.1:5555-:5555")));
    }

    #[test]
    fn validates_runtime_manifest_and_persistent_userdata() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ff_manifest_{nonce}"));
        fs::create_dir_all(&dir).unwrap();

        let manifest_path = dir.join("runtime-manifest.json");
        fs::write(
            &manifest_path,
            r#"{
              "runtimeId": "ff-aosp-x86_64",
              "version": "0.4.0",
              "androidApiLevel": 34,
              "abi": "x86_64",
              "backendKind": "qemu-whpx",
              "imageSha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            }"#,
        )
        .unwrap();
        let manifest = RuntimeManifest::load_and_validate(&manifest_path).expect("valid manifest");
        assert_eq!(manifest.android_api_level, 34);
        assert_eq!(manifest.abi, "x86_64");

        if let Ok(mgr) = QemuImgManager::discover() {
            let ud = dir.join("nested").join("userdata.qcow2");
            assert!(mgr
                .ensure_persistent_userdata_qcow2(&ud, 64)
                .expect("create new"));
            assert!(!mgr
                .ensure_persistent_userdata_qcow2(&ud, 64)
                .expect("reuse existing"));
        }

        let _ = fs::remove_dir_all(&dir);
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

        // Verify insufficient storage guard both directly and via checked image creation.
        assert!(validate_storage_headroom(Some(500), 1024).is_err());
        let oversized = dir.join("too_big.qcow2");
        assert!(mgr
            .create_qcow2_checked(&oversized, 64, u64::MAX / 2)
            .is_err());
        assert!(!oversized.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_corrupt_or_invalid_runtime_images() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ff_bad_imgs_{nonce}"));
        fs::create_dir_all(&dir).unwrap();

        let bad_qcow = dir.join("corrupt.qcow2");
        fs::write(&bad_qcow, vec![0u8; 1024]).unwrap();

        let bad_iso = dir.join("corrupt.iso");
        fs::write(&bad_iso, vec![0u8; 40_000]).unwrap();

        let base = QemuLaunchConfig {
            instance_id: "img-test".to_string(),
            vcpu_count: 1,
            memory_mb: 128,
            graphics_backend: GraphicsBackend::SwiftShaderFallback,
            disk_path: Some(bad_qcow.clone()),
            qmp_port: 4444,
            adb_host_port: 5555,
            headless: true,
            enable_audio: false,
            ..QemuLaunchConfig::default()
        };
        assert!(base.validate().is_err());

        let iso_cfg = QemuLaunchConfig {
            disk_path: None,
            iso_path: Some(bad_iso),
            ..base
        };
        assert!(iso_cfg.validate().is_err());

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
                qmp_port,
                adb_host_port: adb_port,
                headless: true,
                enable_audio: false,
                ..QemuLaunchConfig::default()
            })
            .expect("QEMU WHPX start");

        let status = supervisor
            .query_qmp_status()
            .expect("QMP query-status should respond");
        assert!(!status.is_empty());

        supervisor.stop().expect("QEMU clean shutdown");
        assert_eq!(
            supervisor.lifecycle_state(),
            RuntimeLifecycleState::Uninitialized
        );
    }

    #[test]
    fn qemu_whpx_supports_repeated_restart_and_recovers_after_crash() {
        if resolve_qemu_system_path().is_err() {
            return;
        }
        let supervisor = QemuWhpxSupervisor::new(true);
        let mk_cfg = || QemuLaunchConfig {
            instance_id: "whpx-recovery".to_string(),
            vcpu_count: 1,
            memory_mb: 128,
            graphics_backend: GraphicsBackend::SwiftShaderFallback,
            qmp_port: allocate_ephemeral_port().expect("qmp port"),
            adb_host_port: allocate_ephemeral_port().expect("adb port"),
            headless: true,
            enable_audio: false,
            ..QemuLaunchConfig::default()
        };

        // Cycle 1: start & verify QMP
        supervisor.start(mk_cfg()).expect("cycle 1 start");
        assert!(!supervisor
            .query_qmp_status()
            .expect("cycle 1 qmp")
            .is_empty());

        // Cycle 2: clean restart
        supervisor.restart(mk_cfg()).expect("cycle 2 restart");
        assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Running);
        assert!(!supervisor
            .query_qmp_status()
            .expect("cycle 2 qmp")
            .is_empty());

        // Simulate abrupt child termination & verify premature exit detection + recovery
        supervisor
            .terminate_active_child_for_recovery()
            .expect("force kill active child");
        assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Error);
        assert!(supervisor.last_error().is_some());

        // Recovery start should clear error state and run cleanly again
        supervisor.start(mk_cfg()).expect("recovery start");
        assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Running);
        assert!(supervisor.last_error().is_none());
        assert!(!supervisor
            .query_qmp_status()
            .expect("recovery qmp")
            .is_empty());

        supervisor.stop().expect("final stop");
        assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Stopped);
    }

    #[test]
    fn builds_safe_gfxstream_whpx_args_and_prevents_silent_tcg() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ff_gfx_{nonce}"));
        let sysdir = root.join("x86_64");
        fs::create_dir_all(&sysdir).unwrap();
        for f in ["kernel-ranchu", "ramdisk.img", "system.img", "vendor.img"] {
            fs::write(sysdir.join(f), vec![1u8; 1024]).unwrap();
        }

        let mut cfg = GfxstreamLaunchConfig::for_android14(&root, 4455);
        cfg.runtime_root = root.clone();
        cfg.sysdir = sysdir;
        cfg.avd_home = root.join("avd");
        cfg.graphics_backend = GraphicsBackend::Auto;

        let ini = ensure_aosp_avd_config(&cfg).expect("avd config writes");
        assert!(ini.is_file());

        let args = build_emulator_args(&cfg).expect("gfxstream args build");
        assert!(args.windows(2).any(|w| w == ["-accel", "on"]));
        assert!(!args.windows(2).any(|w| w == ["-accel", "off"]));
        assert!(args.windows(2).any(|w| w == ["-gpu", "host"]));
        assert!(args.iter().any(|a| a.contains("127.0.0.1:4455")));

        cfg.graphics_backend = GraphicsBackend::SwiftShaderFallback;
        let sw_args = build_emulator_args(&cfg).expect("swiftshader args build");
        assert!(sw_args.windows(2).any(|w| w == ["-gpu", "swiftshader"]));

        cfg.console_port = 5555; // odd port must be rejected
        assert!(cfg.validate().is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn encodes_and_validates_qmp_input_events_over_tcp() {
        assert!(validate_qcode("w").is_ok());
        assert!(validate_qcode("spc").is_ok());
        assert!(validate_qcode("w;reboot").is_err());

        let encoded = encode_qmp_input_events(&[
            QmpInputEvent::Key {
                qcode: "w".to_string(),
                down: true,
            },
            QmpInputEvent::Tap {
                norm_x: 0.5,
                norm_y: 0.5,
            },
        ])
        .expect("input encoding succeeds");
        assert_eq!(encoded.len(), 5);
        assert_eq!(
            encoded[1].pointer("/data/value").and_then(|v| v.as_u64()),
            Some(16384)
        );

        assert!(encode_qmp_input_events(&[QmpInputEvent::Tap {
            norm_x: 1.2,
            norm_y: 0.5,
        }])
        .is_err());

        // End-to-end persistent QMP TCP roundtrip against local listener
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock QMP");
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            writeln!(writer, "{{\"QMP\": {{\"version\": {{\"qemu\": {{\"major\": 9}}}}, \"capabilities\": []}}}}").unwrap();
            let mut line = String::new();
            for _ in 0..3 {
                line.clear();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                writeln!(writer, "{{\"return\": {{}}}}").unwrap();
            }
        });

        let mut client =
            QmpClient::connect_with_retry(port, Duration::from_secs(2)).expect("connect mock QMP");
        let us1 = client
            .send_input_events(&[QmpInputEvent::Tap {
                norm_x: 0.25,
                norm_y: 0.75,
            }])
            .expect("tap 1 succeeds");
        let us2 = client
            .send_input_events(&[QmpInputEvent::Key {
                qcode: "spc".to_string(),
                down: false,
            }])
            .expect("key 2 succeeds");
        assert!(us1 < 1_000_000 && us2 < 1_000_000);
        drop(client);
        handle.join().unwrap();
    }

    #[test]
    fn detects_x86_64_and_arm64_runtime_profiles_with_honest_flags() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ff_profiles_{nonce}"));
        let x86_dir = root.join("android-14-x86_64").join("x86_64");
        fs::create_dir_all(&x86_dir).unwrap();
        fs::write(x86_dir.join("kernel-ranchu"), vec![1u8; 64]).unwrap();
        fs::write(x86_dir.join("system.img"), vec![1u8; 64]).unwrap();

        let profiles = detect_runtime_profiles(&root, "ff-aosp-x86_64");
        assert_eq!(profiles.len(), 2);

        let x86 = &profiles[0];
        assert_eq!(x86.runtime_id, "ff-aosp-x86_64");
        assert!(x86.whpx_accelerated);
        assert!(!x86.arm_translation_available);
        assert!(x86.image_provisioned);
        assert!(x86.is_active);

        let arm64 = &profiles[1];
        assert_eq!(arm64.runtime_id, "ff-aosp-arm64-tcg");
        assert!(!arm64.whpx_accelerated);
        assert!(!arm64.hardware_gpu_supported);
        assert!(!arm64.image_provisioned);
        assert!(!arm64.is_active);
        assert!(arm64.missing_prerequisite.is_some());

        // Arm64TcgLaunchConfig validates missing sysdir and builds explicit TCG args once images exist
        let missing_cfg = Arm64TcgLaunchConfig::for_android14_arm64(&root, 4466);
        assert!(build_arm64_tcg_args(&missing_cfg).is_err());

        let arm_sys = root.join("android-14-arm64").join("arm64-v8a");
        fs::create_dir_all(&arm_sys).unwrap();
        for f in ["kernel-ranchu", "ramdisk.img", "system.img", "vendor.img"] {
            fs::write(arm_sys.join(f), vec![1u8; 1024]).unwrap();
        }
        let args = build_arm64_tcg_args(&missing_cfg).expect("arm64 tcg args build");
        assert!(args.windows(2).any(|w| w == ["-accel", "tcg,thread=multi"]));
        assert!(!args.windows(2).any(|w| w == ["-accel", "whpx"]));
        assert!(args.windows(2).any(|w| w == ["-cpu", "cortex-a57"]));

        let updated_profiles = detect_runtime_profiles(&root, "ff-aosp-arm64-tcg");
        assert!(updated_profiles[1].image_provisioned);
        assert!(updated_profiles[1].is_active);
        assert!(!updated_profiles[0].is_active);

        let _ = fs::remove_dir_all(&root);
    }
}

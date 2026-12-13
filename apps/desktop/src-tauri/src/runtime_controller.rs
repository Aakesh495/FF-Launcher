use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ff_android_manager::AdbBridge;
use ff_core::{AppError, AppPaths, CoreResult};
use ff_database::Database;
use ff_diagnostics::{collect_host_diagnostics, VirtualizationSupport};
use ff_performance::assess_hardware_with_override;
use ff_runtime_api::{RuntimeBackend, RuntimeLifecycleState};
use ff_vm_manager::{
    allocate_ephemeral_port, has_provisioned_x86_64_runtime, resolve_emulator_path,
    GfxstreamLaunchConfig, QemuWhpxSupervisor,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tracing::{error, info, warn};

pub const RUNTIME_STATUS_EVENT: &str = "runtime://status";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeBootStage {
    Idle,
    ValidatingPrerequisites,
    StartingQemu,
    ConnectingQmp,
    WaitingAndroidBoot,
    ConnectingAdb,
    VerifyingDeviceState,
    OpeningDisplay,
    Ready,
    Stopping,
    Restarting,
    Recovering,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeSessionStatus {
    pub lifecycle_state: RuntimeLifecycleState,
    pub boot_stage: RuntimeBootStage,
    pub boot_progress: u8,
    pub status_message: String,
    pub qmp_status: Option<String>,
    pub adb_serial: Option<String>,
    pub adb_state: String,
    pub android_version: Option<String>,
    pub android_abi: Option<String>,
    pub zygote_mode: Option<String>,
    pub renderer_backend: Option<String>,
    pub whpx_active: bool,
    pub display_open: bool,
    pub display_fullscreen: bool,
    pub host_pid: Option<u32>,
    pub vcpu_count: Option<u8>,
    pub memory_mb: Option<u32>,
    pub session_started_at: Option<String>,
    pub boot_duration_ms: Option<u64>,
    pub last_error: Option<String>,
}

impl RuntimeSessionStatus {
    pub fn initial(has_image: bool) -> Self {
        Self {
            lifecycle_state: if has_image {
                RuntimeLifecycleState::Stopped
            } else {
                RuntimeLifecycleState::Uninitialized
            },
            boot_stage: RuntimeBootStage::Idle,
            boot_progress: 0,
            status_message: if has_image {
                "Pure 64-bit AOSP 14 runtime ready to start.".to_string()
            } else {
                "Pure 64-bit AOSP 14 runtime image not found on disk.".to_string()
            },
            qmp_status: None,
            adb_serial: None,
            adb_state: "disconnected".to_string(),
            android_version: None,
            android_abi: None,
            zygote_mode: None,
            renderer_backend: None,
            whpx_active: false,
            display_open: false,
            display_fullscreen: false,
            host_pid: None,
            vcpu_count: None,
            memory_mb: None,
            session_started_at: None,
            boot_duration_ms: None,
            last_error: None,
        }
    }
}

pub struct RuntimeCoordinator {
    session: Mutex<RuntimeSessionStatus>,
    busy: AtomicBool,
    stop_requested: AtomicBool,
}

impl RuntimeCoordinator {
    pub fn new(has_image: bool) -> Self {
        Self {
            session: Mutex::new(RuntimeSessionStatus::initial(has_image)),
            busy: AtomicBool::new(false),
            stop_requested: AtomicBool::new(false),
        }
    }

    pub fn snapshot(&self, runtime: &QemuWhpxSupervisor) -> RuntimeSessionStatus {
        let mut snap = self
            .session
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| RuntimeSessionStatus::initial(false));

        let live_state = runtime.lifecycle_state();
        if !self.busy.load(Ordering::Relaxed) {
            if live_state == RuntimeLifecycleState::Error {
                snap.lifecycle_state = RuntimeLifecycleState::Error;
                snap.boot_stage = RuntimeBootStage::Error;
                if let Some(err) = runtime.last_error() {
                    snap.last_error = Some(err.clone());
                    snap.status_message = err;
                }
                snap.display_open = false;
                snap.display_fullscreen = false;
                snap.host_pid = None;
                snap.adb_state = "disconnected".to_string();
            } else if live_state == RuntimeLifecycleState::Running {
                snap.display_open = runtime.has_display_window();
                snap.display_fullscreen = runtime.is_display_fullscreen();
                snap.host_pid = runtime.active_pid();
            } else if snap.lifecycle_state == RuntimeLifecycleState::Running {
                snap.lifecycle_state = live_state;
                snap.boot_stage = RuntimeBootStage::Idle;
                snap.display_open = false;
                snap.display_fullscreen = false;
                snap.host_pid = None;
                snap.adb_state = "disconnected".to_string();
            }
        }
        snap
    }

    fn update_and_emit(
        &self,
        app: Option<&AppHandle>,
        mutator: impl FnOnce(&mut RuntimeSessionStatus),
    ) -> RuntimeSessionStatus {
        let snap = if let Ok(mut guard) = self.session.lock() {
            mutator(&mut guard);
            guard.clone()
        } else {
            RuntimeSessionStatus::initial(false)
        };
        if let Some(handle) = app {
            let _ = handle.emit(RUNTIME_STATUS_EVENT, &snap);
        }
        snap
    }

    pub fn start_async(
        self: &Arc<Self>,
        app: AppHandle,
        paths: AppPaths,
        db: Arc<Database>,
        runtime: Arc<QemuWhpxSupervisor>,
        headless: bool,
    ) -> CoreResult<RuntimeSessionStatus> {
        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(AppError::runtime(
                "a runtime lifecycle operation is already in progress",
            ));
        }
        if runtime.lifecycle_state() == RuntimeLifecycleState::Running {
            self.busy.store(false, Ordering::SeqCst);
            return Err(AppError::runtime("Android runtime is already running"));
        }

        self.stop_requested.store(false, Ordering::SeqCst);
        let initial = self.update_and_emit(Some(&app), |s| {
            s.lifecycle_state = RuntimeLifecycleState::Starting;
            s.boot_stage = RuntimeBootStage::ValidatingPrerequisites;
            s.boot_progress = 10;
            s.status_message = "Validating WHPX, QEMU runtime binaries, and storage...".to_string();
            s.last_error = None;
            s.boot_duration_ms = None;
            s.adb_state = "disconnected".to_string();
            s.qmp_status = None;
            s.display_open = false;
            s.display_fullscreen = false;
        });

        let coordinator = Arc::clone(self);
        tauri::async_runtime::spawn_blocking(move || {
            let res = coordinator.execute_start_pipeline(&app, &paths, &db, &runtime, headless);
            if let Err(err) = res {
                let msg = err.to_string();
                error!(error = %msg, "Android runtime start sequence failed");
                let _ = runtime.stop();
                let _ = db.record_diagnostic_event("runtime", "error", &msg, None);
                coordinator.update_and_emit(Some(&app), |s| {
                    s.lifecycle_state = RuntimeLifecycleState::Error;
                    s.boot_stage = RuntimeBootStage::Error;
                    s.boot_progress = 0;
                    s.status_message = msg.clone();
                    s.last_error = Some(msg);
                    s.display_open = false;
                    s.display_fullscreen = false;
                    s.host_pid = None;
                    s.qmp_status = None;
                    s.adb_state = "disconnected".to_string();
                });
            }
            coordinator.busy.store(false, Ordering::SeqCst);
        });

        Ok(initial)
    }

    pub fn stop_async(
        self: &Arc<Self>,
        app: AppHandle,
        db: Arc<Database>,
        runtime: Arc<QemuWhpxSupervisor>,
    ) -> CoreResult<RuntimeSessionStatus> {
        self.stop_requested.store(true, Ordering::SeqCst);
        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(AppError::runtime(
                "stop requested; waiting for active runtime operation to yield",
            ));
        }

        let stopping = self.update_and_emit(Some(&app), |s| {
            s.lifecycle_state = RuntimeLifecycleState::Stopping;
            s.boot_stage = RuntimeBootStage::Stopping;
            s.status_message =
                "Flushing Android /data storage and stopping WHPX runtime...".to_string();
        });

        let coordinator = Arc::clone(self);
        tauri::async_runtime::spawn_blocking(move || {
            let stop_res = runtime.stop();
            match stop_res {
                Ok(()) => {
                    let _ = db.record_diagnostic_event(
                        "runtime",
                        "info",
                        "Stopped Android runtime cleanly",
                        None,
                    );
                    let has_img = has_provisioned_runtime_dir_check(&runtime);
                    coordinator.update_and_emit(Some(&app), |s| {
                        *s = RuntimeSessionStatus::initial(has_img);
                        s.status_message = "Android runtime stopped cleanly.".to_string();
                    });
                }
                Err(err) => {
                    let msg = err.to_string();
                    let _ = db.record_diagnostic_event("runtime", "error", &msg, None);
                    coordinator.update_and_emit(Some(&app), |s| {
                        s.lifecycle_state = RuntimeLifecycleState::Error;
                        s.boot_stage = RuntimeBootStage::Error;
                        s.status_message = msg.clone();
                        s.last_error = Some(msg);
                    });
                }
            }
            coordinator.stop_requested.store(false, Ordering::SeqCst);
            coordinator.busy.store(false, Ordering::SeqCst);
        });

        Ok(stopping)
    }

    pub fn restart_async(
        self: &Arc<Self>,
        app: AppHandle,
        paths: AppPaths,
        db: Arc<Database>,
        runtime: Arc<QemuWhpxSupervisor>,
        headless: bool,
    ) -> CoreResult<RuntimeSessionStatus> {
        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(AppError::runtime(
                "a runtime lifecycle operation is already in progress",
            ));
        }

        self.stop_requested.store(false, Ordering::SeqCst);
        let snap = self.update_and_emit(Some(&app), |s| {
            s.lifecycle_state = RuntimeLifecycleState::Stopping;
            s.boot_stage = RuntimeBootStage::Restarting;
            s.boot_progress = 5;
            s.status_message = "Stopping runtime for clean restart...".to_string();
            s.last_error = None;
        });

        let coordinator = Arc::clone(self);
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(err) = runtime.stop() {
                let msg = format!("Failed stopping runtime before restart: {err}");
                let _ = db.record_diagnostic_event("runtime", "error", &msg, None);
                coordinator.update_and_emit(Some(&app), |s| {
                    s.lifecycle_state = RuntimeLifecycleState::Error;
                    s.boot_stage = RuntimeBootStage::Error;
                    s.status_message = msg.clone();
                    s.last_error = Some(msg);
                });
                coordinator.busy.store(false, Ordering::SeqCst);
                return;
            }
            let res = coordinator.execute_start_pipeline(&app, &paths, &db, &runtime, headless);
            if let Err(err) = res {
                let msg = err.to_string();
                let _ = runtime.stop();
                let _ = db.record_diagnostic_event("runtime", "error", &msg, None);
                coordinator.update_and_emit(Some(&app), |s| {
                    s.lifecycle_state = RuntimeLifecycleState::Error;
                    s.boot_stage = RuntimeBootStage::Error;
                    s.boot_progress = 0;
                    s.status_message = msg.clone();
                    s.last_error = Some(msg);
                    s.display_open = false;
                    s.display_fullscreen = false;
                    s.host_pid = None;
                });
            }
            coordinator.busy.store(false, Ordering::SeqCst);
        });

        Ok(snap)
    }

    pub fn recover_async(
        self: &Arc<Self>,
        app: AppHandle,
        db: Arc<Database>,
        runtime: Arc<QemuWhpxSupervisor>,
    ) -> CoreResult<RuntimeSessionStatus> {
        if self
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(AppError::runtime(
                "cannot run recovery while another runtime operation is in progress",
            ));
        }

        let snap = self.update_and_emit(Some(&app), |s| {
            s.lifecycle_state = RuntimeLifecycleState::Stopping;
            s.boot_stage = RuntimeBootStage::Recovering;
            s.status_message =
                "Terminating stale VM processes and recovering runtime state...".to_string();
        });

        let coordinator = Arc::clone(self);
        tauri::async_runtime::spawn_blocking(move || {
            let _ = runtime.terminate_active_child_for_recovery();
            let _ = runtime.stop();
            runtime.clear_last_error();
            let _ = db.record_diagnostic_event(
                "runtime",
                "warning",
                "Executed runtime error recovery and cleaned VM supervisor state",
                None,
            );
            let has_img = has_provisioned_runtime_dir_check(&runtime);
            coordinator.update_and_emit(Some(&app), |s| {
                *s = RuntimeSessionStatus::initial(has_img);
                s.status_message = "Runtime recovered cleanly and is ready to start.".to_string();
            });
            coordinator.busy.store(false, Ordering::SeqCst);
        });

        Ok(snap)
    }

    pub fn open_display(
        &self,
        app: &AppHandle,
        runtime: &QemuWhpxSupervisor,
    ) -> CoreResult<RuntimeSessionStatus> {
        runtime.focus_display_window()?;
        Ok(self.update_and_emit(Some(app), |s| {
            s.display_open = true;
            s.status_message = "Android display window focused.".to_string();
        }))
    }

    pub fn set_fullscreen(
        &self,
        app: &AppHandle,
        runtime: &QemuWhpxSupervisor,
        fullscreen: bool,
    ) -> CoreResult<RuntimeSessionStatus> {
        let active_fs = runtime.set_display_fullscreen(fullscreen)?;
        Ok(self.update_and_emit(Some(app), |s| {
            s.display_open = true;
            s.display_fullscreen = active_fs;
            s.status_message = if active_fs {
                "Android display entered fullscreen mode.".to_string()
            } else {
                "Android display restored windowed mode.".to_string()
            };
        }))
    }

    fn execute_start_pipeline(
        &self,
        app: &AppHandle,
        paths: &AppPaths,
        db: &Database,
        runtime: &QemuWhpxSupervisor,
        headless: bool,
    ) -> CoreResult<()> {
        let t_start = Instant::now();

        let active_runtime = db
            .get_active_runtime_id()
            .unwrap_or_else(|_| "ff-aosp-x86_64".to_string());
        if active_runtime == "ff-aosp-arm64-tcg" {
            return Err(AppError::runtime(
                "Experimental ARM64 QEMU TCG profile is selected, but no local AOSP 14 arm64-v8a image is provisioned (and ARM64 TCG cannot use WHPX acceleration). Switch to 'FF AOSP 14 x86_64 (WHPX + gfxstream)' for supported hardware-accelerated runtime execution.",
            ));
        }

        // Step 1: Validate prerequisites
        let diag = collect_host_diagnostics()?;
        if diag.virtualization_support != VirtualizationSupport::Supported {
            return Err(AppError::runtime(
                "Windows Hypervisor Platform (WHPX) is not enabled or usable on this host",
            ));
        }
        resolve_emulator_path()?;
        if !has_provisioned_x86_64_runtime(&paths.runtimes_dir) {
            return Err(AppError::filesystem(format!(
                "Pure 64-bit AOSP 14 runtime image is missing under {}",
                paths.runtimes_dir.display()
            )));
        }

        let settings = db.get_app_settings()?;
        let active_ctrl = db.get_active_control_profile().ok();
        let hw = assess_hardware_with_override(
            &paths.data_dir,
            settings.active_performance_profile,
            Some(settings.custom_vcpu_count),
            Some(settings.custom_memory_mb),
            Some(settings.custom_fps_cap),
        )?;
        if let Some(free_mb) = hw.free_storage_mb {
            if free_mb < 512 {
                return Err(AppError::filesystem(format!(
                    "Insufficient free disk space ({free_mb} MB available, >= 512 MB required)"
                )));
            }
        }

        let qmp_port = allocate_ephemeral_port()?;
        let mut cfg = GfxstreamLaunchConfig::for_android14(&paths.runtimes_dir, qmp_port);
        cfg.vcpu_count = hw.clamped_vm_spec.vcpu_count;
        cfg.memory_mb = hw.clamped_vm_spec.memory_mb;
        if let Some(ref ctrl) = active_ctrl {
            cfg.width = ctrl.target_width;
            cfg.height = ctrl.target_height;
            cfg.dpi = ctrl.target_dpi;
        } else {
            cfg.width = hw.clamped_vm_spec.width;
            cfg.height = hw.clamped_vm_spec.height;
            cfg.dpi = hw.clamped_vm_spec.dpi;
        }
        cfg.graphics_backend = settings.preferred_graphics_backend;
        cfg.headless = headless;
        cfg.enable_audio = true;
        let adb_serial = cfg.adb_serial();

        if self.stop_requested.load(Ordering::Relaxed) {
            return Err(AppError::runtime(
                "Runtime startup cancelled by stop request",
            ));
        }

        // Step 2: Start QEMU + WHPX + gfxstream
        self.update_and_emit(Some(app), |s| {
            s.boot_stage = RuntimeBootStage::StartingQemu;
            s.boot_progress = 25;
            s.vcpu_count = Some(cfg.vcpu_count);
            s.memory_mb = Some(cfg.memory_mb);
            s.adb_serial = Some(adb_serial.clone());
            s.whpx_active = true;
            s.status_message = format!(
                "Launching QEMU WHPX ({} vCPU, {} MB RAM)...",
                cfg.vcpu_count, cfg.memory_mb
            );
        });
        runtime.start_gfxstream(cfg)?;
        let pid = runtime.active_pid();

        // Step 3: Connect QMP
        self.update_and_emit(Some(app), |s| {
            s.boot_stage = RuntimeBootStage::ConnectingQmp;
            s.boot_progress = 40;
            s.host_pid = pid;
            s.status_message = "Connecting to QEMU QMP monitor...".to_string();
        });
        let qmp_status = runtime.query_qmp_status()?;
        if qmp_status != "running" {
            return Err(AppError::runtime(format!(
                "Unexpected QEMU QMP state after launch: {qmp_status}"
            )));
        }

        // Step 4 & 5: Wait for Android boot and ADB attachment
        self.update_and_emit(Some(app), |s| {
            s.boot_stage = RuntimeBootStage::WaitingAndroidBoot;
            s.boot_progress = 60;
            s.qmp_status = Some(qmp_status.clone());
            s.adb_state = "connecting".to_string();
            s.status_message = "Booting pure 64-bit Android 14 and awaiting ADB...".to_string();
        });

        let adb = AdbBridge::discover_serial(&adb_serial)?;
        let boot_deadline = Instant::now() + Duration::from_secs(90);
        let mut adb_attached_reported = false;
        let mut booted = false;

        while Instant::now() < boot_deadline {
            if self.stop_requested.load(Ordering::Relaxed) {
                return Err(AppError::runtime("Runtime startup cancelled by user stop"));
            }
            if runtime.lifecycle_state() == RuntimeLifecycleState::Error {
                let err = runtime
                    .last_error()
                    .unwrap_or_else(|| "QEMU exited unexpectedly during Android boot".to_string());
                return Err(AppError::runtime(err));
            }
            if let Ok(state) = adb.device_state() {
                if state == "device" {
                    if !adb_attached_reported {
                        adb_attached_reported = true;
                        self.update_and_emit(Some(app), |s| {
                            s.boot_stage = RuntimeBootStage::ConnectingAdb;
                            s.boot_progress = 78;
                            s.adb_state = "device".to_string();
                            s.status_message =
                                format!("ADB attached ({adb_serial}); waiting for Android system services...");
                        });
                    }
                    if adb.is_boot_completed().unwrap_or(false)
                        && adb.service_check("package").unwrap_or(false)
                        && adb.service_check("activity").unwrap_or(false)
                    {
                        booted = true;
                        break;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(700));
        }

        if !booted {
            return Err(AppError::runtime(
                "Timed out waiting for Android sys.boot_completed=1 and package/activity services",
            ));
        }

        // Step 6: Verify device state & real renderer
        self.update_and_emit(Some(app), |s| {
            s.boot_stage = RuntimeBootStage::VerifyingDeviceState;
            s.boot_progress = 90;
            s.adb_state = "device".to_string();
            s.status_message =
                "Verifying ABI, zygote64, and active graphics renderer...".to_string();
        });

        let abi = adb.getprop("ro.product.cpu.abi")?;
        let zygote = adb.getprop("ro.zygote")?;
        let android_release = adb.getprop("ro.build.version.release").ok();
        let gles = adb
            .surface_flinger_gles()?
            .unwrap_or_else(|| "Unknown GLES".to_string());
        if settings.preferred_graphics_backend
            != ff_runtime_api::GraphicsBackend::SwiftShaderFallback
            && gles.contains("SwiftShader")
        {
            warn!(renderer = %gles, "Android SurfaceFlinger reported SwiftShader fallback despite hardware request");
        }

        if let Some(ref ctrl) = active_ctrl {
            let _ = adb.apply_display_settings(
                ctrl.target_width,
                ctrl.target_height,
                ctrl.target_dpi,
                ctrl.target_fps,
            );
        }

        // Step 7: Open the Android display
        let mut display_open = false;
        if !headless {
            self.update_and_emit(Some(app), |s| {
                s.boot_stage = RuntimeBootStage::OpeningDisplay;
                s.boot_progress = 96;
                s.status_message =
                    "Opening hardware-accelerated Android display window...".to_string();
            });
            for _ in 0..10 {
                if runtime.focus_display_window().is_ok() {
                    display_open = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            if display_open
                && active_ctrl
                    .as_ref()
                    .map(|c| c.fullscreen_preferred)
                    .unwrap_or(false)
            {
                let _ = runtime.set_display_fullscreen(true);
            }
        }

        let elapsed_ms = t_start.elapsed().as_millis() as u64;
        let started_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| format!("unix:{}", d.as_secs()))
            .unwrap_or_else(|_| "unknown".to_string());

        let _ = db.record_diagnostic_event(
            "runtime",
            "info",
            &format!(
                "Android 14 ({abi}, {zygote}) booted under WHPX in {elapsed_ms} ms; renderer={gles}"
            ),
            None,
        );

        info!(elapsed_ms, abi = %abi, zygote = %zygote, renderer = %gles, "Android runtime READY");
        self.update_and_emit(Some(app), |s| {
            s.lifecycle_state = RuntimeLifecycleState::Running;
            s.boot_stage = RuntimeBootStage::Ready;
            s.boot_progress = 100;
            s.status_message = format!(
                "Android 14 running ({abi} / WHPX) in {:.1} s.",
                elapsed_ms as f64 / 1000.0
            );
            s.qmp_status = Some(qmp_status);
            s.adb_serial = Some(adb_serial);
            s.adb_state = "device".to_string();
            s.android_version = android_release;
            s.android_abi = Some(abi);
            s.zygote_mode = Some(zygote);
            s.renderer_backend = Some(gles);
            s.whpx_active = true;
            s.display_open = display_open;
            s.display_fullscreen = runtime.is_display_fullscreen();
            s.host_pid = pid;
            s.session_started_at = Some(started_epoch);
            s.boot_duration_ms = Some(elapsed_ms);
            s.last_error = None;
        });

        Ok(())
    }
}

fn has_provisioned_runtime_dir_check(runtime: &QemuWhpxSupervisor) -> bool {
    runtime
        .overview()
        .map(|o| o.image_installed)
        .unwrap_or(false)
}

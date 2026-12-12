use std::time::{Duration, Instant};

use ff_android_manager::AdbBridge;
use ff_core::AppPaths;
use ff_runtime_api::{GraphicsBackend, RuntimeLifecycleState};
use ff_vm_manager::{
    allocate_ephemeral_port, has_provisioned_x86_64_runtime, GfxstreamLaunchConfig,
    QemuWhpxSupervisor,
};

#[test]
#[ignore = "Launches windowed WHPX + gfxstream Android display and tests Win32 focus & fullscreen toggle"]
fn phase02_windowed_display_and_fullscreen_toggle() {
    let paths = AppPaths::resolve_and_create().expect("app paths");
    assert!(has_provisioned_x86_64_runtime(&paths.runtimes_dir));

    let qmp_port = allocate_ephemeral_port().expect("ephemeral QMP port");
    let mut cfg = GfxstreamLaunchConfig::for_android14(&paths.runtimes_dir, qmp_port);
    cfg.graphics_backend = GraphicsBackend::Auto;
    cfg.headless = false;
    cfg.enable_audio = false;
    let serial = cfg.adb_serial();

    let supervisor = QemuWhpxSupervisor::new(true);
    let t0 = Instant::now();
    supervisor
        .start_gfxstream(cfg)
        .expect("windowed start_gfxstream");
    assert_eq!(
        supervisor.query_qmp_status().expect("QMP running"),
        "running"
    );

    let adb = AdbBridge::discover_serial(&serial).expect("ADB serial");
    adb.wait_for_boot_completed(Duration::from_secs(90))
        .expect("boot completed");

    let mut hwnd_ready = false;
    for _ in 0..20 {
        if supervisor.has_display_window() {
            hwnd_ready = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    assert!(hwnd_ready, "expected active Qt/QEMU Android display HWND");

    supervisor
        .focus_display_window()
        .expect("focus_display_window");
    assert!(!supervisor.is_display_fullscreen());

    let fs_on = supervisor
        .set_display_fullscreen(true)
        .expect("enter borderless fullscreen");
    assert!(fs_on);
    assert!(supervisor.is_display_fullscreen());
    std::thread::sleep(Duration::from_millis(400));

    let fs_off = supervisor
        .set_display_fullscreen(false)
        .expect("exit borderless fullscreen");
    assert!(!fs_off);
    assert!(!supervisor.is_display_fullscreen());

    supervisor.stop().expect("clean windowed stop");
    assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Stopped);
    println!(
        "[Phase 02 Display] boot_and_fullscreen_verified elapsed={:.2}s",
        t0.elapsed().as_secs_f64()
    );
}

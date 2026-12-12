use std::time::{Duration, Instant};

use ff_android_manager::AdbBridge;
use ff_core::AppPaths;
use ff_database::{Database, UpsertControlBindingInput, UpsertControlProfileInput};
use ff_runtime_api::{GraphicsBackend, RuntimeLifecycleState};
use ff_vm_manager::{
    allocate_ephemeral_port, has_provisioned_x86_64_runtime, GfxstreamLaunchConfig,
    QemuWhpxSupervisor, QmpInputEvent,
};

#[test]
#[ignore = "Launches live Android 14 WHPX VM and measures persistent QMP input latency + live wm size/density/FPS/fullscreen"]
fn phase05_live_qmp_input_display_and_fullscreen_e2e() {
    let paths = AppPaths::resolve_and_create().expect("app paths");
    assert!(has_provisioned_x86_64_runtime(&paths.runtimes_dir));

    // Verify SQLite custom game control profile persistence alongside live runtime
    let db = Database::open_in_memory().expect("open memory DB");
    let custom = db
        .upsert_control_profile(&UpsertControlProfileInput {
            id: "ctrl-e2e".to_string(),
            name: "E2E Shooter Control Profile".to_string(),
            package_name: Some("com.fflauncher.poctest".to_string()),
            aim_sensitivity: 1.5,
            mouse_dpi_scale: 1.2,
            invert_y: false,
            fullscreen_preferred: true,
            target_width: 1600,
            target_height: 900,
            target_dpi: 280,
            target_fps: 60,
            bindings: vec![UpsertControlBindingInput {
                id: "b-e2e-tap".to_string(),
                action_name: "Center Tap".to_string(),
                input_kind: "tap_zone".to_string(),
                host_key: "KeyF".to_string(),
                android_target: "tap:0.50,0.50".to_string(),
                norm_x: Some(0.5),
                norm_y: Some(0.5),
                sensitivity_mult: 1.0,
            }],
        })
        .expect("persist custom control profile");
    assert_eq!(custom.target_width, 1600);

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

    // 1. Measure persistent QMP TCP_NODELAY input dispatch latency
    let us_key = supervisor
        .send_input_events(&[
            QmpInputEvent::Key {
                qcode: "home".to_string(),
                down: true,
            },
            QmpInputEvent::Key {
                qcode: "home".to_string(),
                down: false,
            },
        ])
        .expect("persistent QMP key dispatch");
    let us_tap = supervisor
        .send_input_events(&[QmpInputEvent::Tap {
            norm_x: 0.5,
            norm_y: 0.5,
        }])
        .expect("persistent QMP tap dispatch");
    assert!(
        us_tap < 100_000,
        "expected sub-100ms persistent QMP tap dispatch, got {us_tap} us"
    );

    // 2. Apply live Android resolution, DPI, and FPS settings from custom profile
    adb.apply_display_settings(
        custom.target_width,
        custom.target_height,
        custom.target_dpi,
        custom.target_fps,
    )
    .expect("apply live display settings");
    let (size_str, dpi_str) = adb
        .query_display_settings()
        .expect("query display settings");
    assert!(
        size_str.as_deref().unwrap_or("").contains("1600x900"),
        "expected Override size 1600x900, got {:?}",
        size_str
    );
    assert!(
        dpi_str.as_deref().unwrap_or("").contains("280"),
        "expected Override density 280, got {:?}",
        dpi_str
    );

    // 3. Verify Win32 fullscreen toggle via supervisor
    for _ in 0..20 {
        if supervisor.has_display_window() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(supervisor
        .set_display_fullscreen(true)
        .expect("fullscreen on"));
    std::thread::sleep(Duration::from_millis(250));
    assert!(!supervisor
        .set_display_fullscreen(false)
        .expect("fullscreen off"));

    let _ = adb.reset_display_settings();
    supervisor.stop().expect("clean shutdown");
    assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Stopped);
    println!(
        "[Phase 05 Controls] key_us={us_key} tap_us={us_tap} wm=1600x900@280dpi fullscreen_toggle=ok elapsed={:.2}s",
        t0.elapsed().as_secs_f64()
    );
}

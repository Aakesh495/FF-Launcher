use std::time::{Duration, Instant};

use ff_android_manager::AdbBridge;
use ff_core::{AppPaths, PerformanceProfile};
use ff_database::{Database, UpdateAppSettingsInput};
use ff_performance::{assess_hardware_with_override, collect_live_telemetry, MonitoringMode};
use ff_runtime_api::{GraphicsBackend, RuntimeLifecycleState};
use ff_vm_manager::{
    allocate_ephemeral_port, has_provisioned_x86_64_runtime, GfxstreamLaunchConfig,
    QemuWhpxSupervisor,
};

#[test]
#[ignore = "Launches live Android 14 WHPX VM and verifies Custom clamping, SQLite profile persistence, and Win32 active VM telemetry"]
fn phase07_performance_center_telemetry_and_clamping_e2e() {
    let paths = AppPaths::resolve_and_create().expect("app paths");
    assert!(has_provisioned_x86_64_runtime(&paths.runtimes_dir));

    // 1. Verify adaptive cadence specifications.
    assert_eq!(MonitoringMode::Active.sampling_interval_ms(), Some(1500));
    assert_eq!(
        MonitoringMode::Background.sampling_interval_ms(),
        Some(7000)
    );
    assert_eq!(MonitoringMode::Idle.sampling_interval_ms(), None);

    // 2. Verify all four profiles + host-protected Custom clamping on actual developer hardware.
    let potato = assess_hardware_with_override(
        &paths.data_dir,
        PerformanceProfile::Potato,
        None,
        None,
        None,
    )
    .expect("assess potato hardware");
    let balanced = assess_hardware_with_override(
        &paths.data_dir,
        PerformanceProfile::Balanced,
        None,
        None,
        None,
    )
    .expect("assess balanced hardware");
    let perf = assess_hardware_with_override(
        &paths.data_dir,
        PerformanceProfile::Performance,
        None,
        None,
        None,
    )
    .expect("assess performance hardware");
    assert!(potato.clamped_vm_spec.memory_mb <= balanced.clamped_vm_spec.memory_mb);
    assert!(balanced.clamped_vm_spec.memory_mb <= perf.clamped_vm_spec.memory_mb);
    assert!(potato.clamped_vm_spec.fps_cap < balanced.clamped_vm_spec.fps_cap);

    let clamped_custom = assess_hardware_with_override(
        &paths.data_dir,
        PerformanceProfile::Custom,
        Some(32),
        Some(32768),
        Some(90),
    )
    .expect("assess custom clamped hardware");
    assert!(
        clamped_custom.clamped_vm_spec.vcpu_count <= 14,
        "must reserve at least 2 host threads from Ryzen 7 5825U (16T)"
    );
    assert!(
        clamped_custom.clamped_vm_spec.memory_mb < 16384,
        "must clamp 32768 MB request safely under host RAM"
    );
    assert_eq!(clamped_custom.clamped_vm_spec.fps_cap, 90);

    // 3. Verify SQLite persistence of all 4 profile modes + Custom numeric fields across reopen.
    let temp_db =
        std::env::temp_dir().join(format!("ff_phase07_perf_{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&temp_db);
    {
        let db = Database::open(&temp_db).expect("open temp db");
        let saved = db
            .update_app_settings(&UpdateAppSettingsInput {
                active_performance_profile: PerformanceProfile::Custom,
                preferred_graphics_backend: GraphicsBackend::Auto,
                reduce_ui_animations: false,
                adaptive_monitoring_enabled: true,
                custom_vcpu_count: Some(6),
                custom_memory_mb: Some(4096),
                custom_fps_cap: Some(75),
            })
            .expect("save custom profile");
        assert_eq!(saved.active_performance_profile, PerformanceProfile::Custom);
        assert_eq!(saved.custom_vcpu_count, 6);
        assert_eq!(saved.custom_memory_mb, 4096);
        assert_eq!(saved.custom_fps_cap, 75);
    }
    {
        let db_reopened = Database::open(&temp_db).expect("reopen temp db");
        let loaded = db_reopened.get_app_settings().expect("load persisted");
        assert_eq!(
            loaded.active_performance_profile,
            PerformanceProfile::Custom
        );
        assert_eq!(loaded.custom_vcpu_count, 6);
        assert_eq!(loaded.custom_memory_mb, 4096);
        assert_eq!(loaded.custom_fps_cap, 75);
    }
    let _ = std::fs::remove_file(&temp_db);

    // 4. Baseline idle Win32 telemetry before VM launch.
    let t0 = Instant::now();
    let idle_sample = collect_live_telemetry(&paths.data_dir, None, MonitoringMode::Idle)
        .expect("idle telemetry");
    assert_eq!(idle_sample.sampling_interval_ms, None);
    assert!(idle_sample.launcher_memory_mb.is_some());
    assert_eq!(idle_sample.runtime_pid, None);
    assert_eq!(idle_sample.runtime_cpu_percent, None);

    // 5. Boot live WHPX Android 14 VM and measure live VM tree telemetry over 1.5s active window.
    let qmp_port = allocate_ephemeral_port().expect("ephemeral QMP port");
    let mut cfg = GfxstreamLaunchConfig::for_android14(&paths.runtimes_dir, qmp_port);
    cfg.graphics_backend = GraphicsBackend::Auto;
    cfg.headless = true;
    cfg.enable_audio = false;
    let serial = cfg.adb_serial();

    let supervisor = QemuWhpxSupervisor::new(true);
    supervisor
        .start_gfxstream(cfg)
        .expect("WHPX start_gfxstream");

    let adb = AdbBridge::discover_serial(&serial).expect("ADB serial");
    adb.wait_for_boot_completed(Duration::from_secs(90))
        .expect("boot completed");

    let root_pid = supervisor.active_pid();
    assert!(root_pid.is_some(), "active WHPX root PID must be present");

    // Warm first delta sample
    let _s1 = collect_live_telemetry(&paths.data_dir, root_pid, MonitoringMode::Active)
        .expect("first active telemetry sample");
    std::thread::sleep(Duration::from_millis(1500));

    let s2_t0 = Instant::now();
    let s2 = collect_live_telemetry(&paths.data_dir, root_pid, MonitoringMode::Active)
        .expect("second active telemetry sample");
    let telemetry_probe_ms = s2_t0.elapsed().as_secs_f64() * 1000.0;

    assert_eq!(s2.monitoring_mode, MonitoringMode::Active);
    assert_eq!(s2.sampling_interval_ms, Some(1500));
    assert!(s2.host_cpu_usage_percent.is_some());
    assert!(s2.host_memory_used_mb.is_some());
    assert!(s2.host_memory_total_mb.is_some());
    assert!(s2.launcher_memory_mb.is_some());
    assert_eq!(s2.runtime_pid, root_pid);
    assert!(
        s2.runtime_cpu_percent.is_some(),
        "VM tree CPU % delta must compute"
    );
    assert!(
        s2.runtime_working_set_mb.unwrap_or(0.0) > 50.0,
        "VM tree working set must reflect live guest memory"
    );
    assert!(
        s2.runtime_private_commit_mb.unwrap_or(0.0) > 50.0,
        "VM tree private commit must reflect live guest memory"
    );
    // Honest unsupported hardware sensor assertions:
    assert_eq!(s2.gpu_usage_percent, None);
    assert_eq!(s2.cpu_temp_celsius, None);
    assert!(!s2.thermal_throttling_status.is_empty());

    supervisor.stop().expect("clean VM stop");
    assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Stopped);

    println!(
        "[Phase 07 Performance] clamped_custom={}vCPU/{}MB/{}fps telemetry_probe_ms={:.2} host_cpu={:.1}% host_ram={}/{}MB launcher_mb={:.1} vm_pid={:?} vm_cpu={:.1}% vm_ws={:.1}MB vm_commit={:.1}MB power_state='{}' elapsed={:.2}s",
        clamped_custom.clamped_vm_spec.vcpu_count,
        clamped_custom.clamped_vm_spec.memory_mb,
        clamped_custom.clamped_vm_spec.fps_cap,
        telemetry_probe_ms,
        s2.host_cpu_usage_percent.unwrap_or(-1.0),
        s2.host_memory_used_mb.unwrap_or(0),
        s2.host_memory_total_mb.unwrap_or(0),
        s2.launcher_memory_mb.unwrap_or(-1.0),
        s2.runtime_pid,
        s2.runtime_cpu_percent.unwrap_or(-1.0),
        s2.runtime_working_set_mb.unwrap_or(-1.0),
        s2.runtime_private_commit_mb.unwrap_or(-1.0),
        s2.thermal_throttling_status,
        t0.elapsed().as_secs_f64()
    );
}

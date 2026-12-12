use std::path::PathBuf;
use std::time::{Duration, Instant};

use ff_android_manager::AdbBridge;
use ff_apk_manager::{inspect_apk, CompatibilityAssessment};
use ff_core::AppPaths;
use ff_runtime_api::{GraphicsBackend, RuntimeLifecycleState};
use ff_vm_manager::{
    allocate_ephemeral_port, has_provisioned_x86_64_runtime, resolve_emulator_path,
    GfxstreamLaunchConfig, QemuWhpxSupervisor,
};

#[test]
#[ignore = "Launches live Android 14 WHPX + gfxstream VM and tests APK + 3-cycle restart/recovery (~2 min)"]
fn phase01_full_whpx_boot_apk_and_3cycle_recovery() {
    let paths = AppPaths::resolve_and_create().expect("app paths resolve");
    assert!(
        has_provisioned_x86_64_runtime(&paths.runtimes_dir),
        "Android 14 x86_64 runtime must be provisioned under {}",
        paths.runtimes_dir.display()
    );
    assert!(
        resolve_emulator_path().is_ok(),
        "AOSP emulator.exe must exist"
    );

    let apk_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("tests")
        .join("fixtures")
        .join("ff-poc-test.apk");
    let report = inspect_apk(&apk_path, 34, "x86_64").expect("PoC APK inspects cleanly");
    assert_eq!(
        report.package_name.as_deref(),
        Some("com.fflauncher.poctest")
    );
    assert!(report.requires_user_confirmation);
    assert_eq!(report.compatibility, CompatibilityAssessment::Compatible);

    let supervisor = QemuWhpxSupervisor::new(true);
    let mk_cfg = || {
        let qmp_port = allocate_ephemeral_port().expect("ephemeral QMP port");
        let mut cfg = GfxstreamLaunchConfig::for_android14(&paths.runtimes_dir, qmp_port);
        cfg.graphics_backend = GraphicsBackend::Auto;
        cfg.headless = true;
        cfg.enable_audio = false;
        cfg
    };

    // Cycle 1: Cold boot under WHPX + host gfxstream GPU
    let t_boot0 = Instant::now();
    let cfg1 = mk_cfg();
    let adb_serial = cfg1.adb_serial();
    supervisor
        .start_gfxstream(cfg1)
        .expect("cycle 1 WHPX start");
    let qmp1 = supervisor.query_qmp_status().expect("cycle 1 QMP running");
    assert_eq!(qmp1, "running");

    let adb = AdbBridge::discover_serial(&adb_serial).expect("ADB serial bridge");
    adb.wait_for_boot_completed(Duration::from_secs(120))
        .expect("cycle 1 sys.boot_completed=1");
    let boot1_s = t_boot0.elapsed().as_secs_f64();

    assert_eq!(adb.getprop("ro.product.cpu.abi").expect("abi"), "x86_64");
    assert_eq!(adb.getprop("ro.zygote").expect("zygote"), "zygote64");
    assert_eq!(adb.getprop("sys.boot_completed").expect("boot"), "1");
    assert!(adb.service_check("package").expect("package service"));
    assert!(adb.service_check("activity").expect("activity service"));

    let gles = adb
        .surface_flinger_gles()
        .expect("SurfaceFlinger GLES query")
        .expect("GLES line present");
    assert!(
        !gles.contains("SwiftShader"),
        "expected hardware gfxstream renderer, got: {gles}"
    );
    println!("[Cycle 1] boot={boot1_s:.2}s qmp={qmp1} gles={gles}");

    // Clean slate if an earlier diagnostic run left com.fflauncher.poctest installed
    if adb
        .list_packages()
        .expect("pre-check list packages")
        .iter()
        .any(|p| p == "com.fflauncher.poctest")
    {
        adb.uninstall_package("com.fflauncher.poctest")
            .expect("pre-test cleanup uninstall");
    }

    // APK Lifecycle: confirmation gate -> install -> list -> launch -> pidof -> persist
    assert!(adb.install_apk(&apk_path, false).is_err());
    adb.install_apk(&apk_path, true)
        .expect("confirmed APK install succeeds");
    assert!(adb
        .list_packages()
        .expect("list packages")
        .iter()
        .any(|p| p == "com.fflauncher.poctest"));

    adb.launch_package("com.fflauncher.poctest")
        .expect("launch PoC activity");
    std::thread::sleep(Duration::from_secs(2));
    let mut pid = None;
    for _ in 0..8 {
        pid = adb
            .package_pid("com.fflauncher.poctest")
            .expect("pidof query");
        if pid.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    assert!(
        pid.is_some(),
        "expected sustained running Android process (>2s) for com.fflauncher.poctest"
    );
    // Confirm the process remains alive after another second (catches fast-crash ART failures)
    std::thread::sleep(Duration::from_secs(1));
    assert!(
        adb.package_pid("com.fflauncher.poctest")
            .expect("sustained pidof query")
            .is_some(),
        "com.fflauncher.poctest exited unexpectedly shortly after launch"
    );
    println!(
        "[Cycle 1] launched com.fflauncher.poctest sustained pid={:?}",
        pid
    );

    // Cycle 2: Clean QMP restart & userdata package persistence check
    let t_boot2 = Instant::now();
    supervisor
        .restart_gfxstream(mk_cfg())
        .expect("cycle 2 restart");
    assert_eq!(
        supervisor.query_qmp_status().expect("cycle 2 QMP"),
        "running"
    );
    adb.wait_for_boot_completed(Duration::from_secs(120))
        .expect("cycle 2 boot");
    assert!(
        adb.list_packages()
            .expect("cycle 2 list packages")
            .iter()
            .any(|p| p == "com.fflauncher.poctest"),
        "installed package must persist across clean QMP restart"
    );
    println!(
        "[Cycle 2] restart boot={:.2}s package persisted=true",
        t_boot2.elapsed().as_secs_f64()
    );

    // Cycle 3: Clean QMP restart -> Forced termination -> Recovery boot -> Uninstall
    let t_boot3 = Instant::now();
    supervisor
        .restart_gfxstream(mk_cfg())
        .expect("cycle 3 restart");
    assert_eq!(
        supervisor.query_qmp_status().expect("cycle 3 QMP"),
        "running"
    );
    adb.wait_for_boot_completed(Duration::from_secs(120))
        .expect("cycle 3 boot");
    println!(
        "[Cycle 3] restart boot={:.2}s -> simulating forced crash",
        t_boot3.elapsed().as_secs_f64()
    );

    supervisor
        .terminate_active_child_for_recovery()
        .expect("force terminate active VM tree");
    assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Error);
    assert!(supervisor.last_error().is_some());

    // Recovery Boot Cycle 4
    let t_rec = Instant::now();
    supervisor
        .start_gfxstream(mk_cfg())
        .expect("recovery boot after forced termination");
    assert!(supervisor.last_error().is_none());
    assert_eq!(
        supervisor.query_qmp_status().expect("recovery QMP"),
        "running"
    );
    adb.wait_for_boot_completed(Duration::from_secs(120))
        .expect("recovery boot completed");
    assert!(
        adb.list_packages()
            .expect("recovery list packages")
            .iter()
            .any(|p| p == "com.fflauncher.poctest"),
        "installed package must survive forced crash recovery"
    );

    adb.uninstall_package("com.fflauncher.poctest")
        .expect("uninstall PoC APK");
    assert!(!adb
        .list_packages()
        .expect("post-uninstall list packages")
        .iter()
        .any(|p| p == "com.fflauncher.poctest"));

    supervisor.stop().expect("final graceful QMP shutdown");
    assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Stopped);
    println!(
        "[Recovery Cycle 4] boot={:.2}s uninstall=true final_stop=Stopped",
        t_rec.elapsed().as_secs_f64()
    );
}

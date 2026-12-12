use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ff_android_manager::AdbBridge;
use ff_core::AppPaths;
use ff_database::{Database, GuestPackageSyncInput};
use ff_runtime_api::{GraphicsBackend, RuntimeLifecycleState};
use ff_vm_manager::{
    allocate_ephemeral_port, has_provisioned_x86_64_runtime, GfxstreamLaunchConfig,
    QemuWhpxSupervisor,
};

#[test]
#[ignore = "Launches live Android 14 WHPX VM and validates batched PM sync, PLAY, running PID tracking, and uninstall in My Games"]
fn phase06_live_my_games_pm_sync_play_and_uninstall_e2e() {
    let paths = AppPaths::resolve_and_create().expect("app paths");
    assert!(has_provisioned_x86_64_runtime(&paths.runtimes_dir));

    let apk_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("tests")
        .join("fixtures")
        .join("ff-poc-test.apk");
    assert!(apk_path.is_file(), "ff-poc-test.apk fixture must exist");

    let db = Database::open_in_memory().expect("open memory DB");
    let hints = HashMap::new();
    // Clean DB contains zero fake installed games initially.
    assert!(db
        .list_library_games(&hints, &HashMap::new())
        .expect("initial empty library")
        .is_empty());

    let qmp_port = allocate_ephemeral_port().expect("ephemeral QMP port");
    let mut cfg = GfxstreamLaunchConfig::for_android14(&paths.runtimes_dir, qmp_port);
    cfg.graphics_backend = GraphicsBackend::Auto;
    cfg.headless = true;
    cfg.enable_audio = false;
    let serial = cfg.adb_serial();

    let supervisor = QemuWhpxSupervisor::new(true);
    let t0 = Instant::now();
    supervisor
        .start_gfxstream(cfg)
        .expect("WHPX start_gfxstream");

    let adb = AdbBridge::discover_serial(&serial).expect("ADB serial");
    adb.wait_for_boot_completed(Duration::from_secs(90))
        .expect("boot completed");

    // Ensure clean slate on guest
    if adb.has_package("com.fflauncher.poctest").unwrap_or(false) {
        adb.uninstall_package("com.fflauncher.poctest")
            .expect("pre-test uninstall");
    }

    // 1. Install package -> batched PM sync discovers version + install state cleanly
    adb.install_package_bundle(&apk_path, true)
        .expect("install PoC APK");

    let t_sync = Instant::now();
    let guest_pkgs = adb
        .list_third_party_packages_detailed()
        .expect("batched PM sync");
    let sync_ms = t_sync.elapsed().as_millis();
    assert!(guest_pkgs
        .iter()
        .any(|p| p.package_name == "com.fflauncher.poctest"));

    let sync_inputs: Vec<GuestPackageSyncInput> = guest_pkgs
        .iter()
        .map(|p| GuestPackageSyncInput {
            package_name: p.package_name.clone(),
            version_name: p.version_name.clone(),
            primary_cpu_abi: p.primary_cpu_abi.clone(),
            first_install_time: p.first_install_time.clone(),
        })
        .collect();
    db.sync_guest_installed_packages(&sync_inputs, &hints)
        .expect("SQLite single-tx sync");

    let games_before = db
        .list_library_games(&hints, &HashMap::new())
        .expect("list library after install");
    let poc_entry = games_before
        .iter()
        .find(|g| g.package_name == "com.fflauncher.poctest")
        .expect("PoC present in My Games");
    assert_eq!(poc_entry.install_state, "installed");
    assert_eq!(poc_entry.installed_version.as_deref(), Some("1.0.0"));
    assert!(!poc_entry.is_running);

    // 2. PLAY -> verify live running PID reported by batched sync + launch history persisted
    adb.launch_package("com.fflauncher.poctest")
        .expect("PLAY launch");
    std::thread::sleep(Duration::from_secs(2));

    let running_pkgs = adb
        .list_third_party_packages_detailed()
        .expect("batched PM running query");
    let mut pids = HashMap::new();
    for rp in &running_pkgs {
        if let Some(pid) = rp.running_pid {
            pids.insert(rp.package_name.clone(), pid);
        }
    }
    let games_running = db
        .list_library_games(&hints, &pids)
        .expect("list running library");
    let poc_running = games_running
        .iter()
        .find(|g| g.package_name == "com.fflauncher.poctest")
        .expect("PoC present while running");
    assert!(
        poc_running.is_running,
        "expected batched sync to detect running PID"
    );
    assert!(poc_running.running_pid.is_some());
    db.record_game_launch(
        "com.fflauncher.poctest",
        "launched",
        Some(&format!("pid={:?}", poc_running.running_pid)),
    )
    .expect("record launch history");
    assert_eq!(db.list_launch_history(10).expect("launch history").len(), 1);

    // 3. Stop + Uninstall + re-sync -> My Games removes uninstalled package cleanly
    adb.force_stop_package("com.fflauncher.poctest")
        .expect("stop running package");
    adb.uninstall_package("com.fflauncher.poctest")
        .expect("uninstall package");

    let post_pkgs = adb
        .list_third_party_packages_detailed()
        .expect("post-uninstall PM sync");
    let post_inputs: Vec<GuestPackageSyncInput> = post_pkgs
        .iter()
        .map(|p| GuestPackageSyncInput {
            package_name: p.package_name.clone(),
            version_name: p.version_name.clone(),
            primary_cpu_abi: p.primary_cpu_abi.clone(),
            first_install_time: p.first_install_time.clone(),
        })
        .collect();
    db.sync_guest_installed_packages(&post_inputs, &hints)
        .expect("post-uninstall SQLite sync");
    let games_after = db
        .list_library_games(&hints, &HashMap::new())
        .expect("post-uninstall list");
    assert!(
        !games_after
            .iter()
            .any(|g| g.package_name == "com.fflauncher.poctest"),
        "uninstalled package must disappear from installed My Games view"
    );

    supervisor.stop().expect("clean shutdown");
    assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Stopped);
    println!(
        "[Phase 06 My Games] batched_sync_ms={sync_ms} running_pid={:?} uninstall_sync=ok elapsed={:.2}s",
        poc_running.running_pid,
        t0.elapsed().as_secs_f64()
    );
}

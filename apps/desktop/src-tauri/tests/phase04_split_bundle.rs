use std::path::PathBuf;
use std::time::{Duration, Instant};

use ff_android_manager::AdbBridge;
use ff_apk_manager::{inspect_package_for_abilist, CompatibilityAssessment, PackageFormat};
use ff_core::AppPaths;
use ff_runtime_api::{GraphicsBackend, RuntimeLifecycleState};
use ff_vm_manager::{
    allocate_ephemeral_port, has_provisioned_x86_64_runtime, GfxstreamLaunchConfig,
    QemuWhpxSupervisor,
};

#[test]
#[ignore = "Launches live Android 14 WHPX VM and validates .xapk split install, OBB deployment, and ARM64 honest blocking"]
fn phase04_split_xapk_obb_and_arm_block_e2e() {
    let paths = AppPaths::resolve_and_create().expect("app paths");
    assert!(has_provisioned_x86_64_runtime(&paths.runtimes_dir));

    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("tests")
        .join("fixtures");
    let split_xapk = fixtures.join("ff-poc-split.xapk");
    let arm_xapk = fixtures.join("ff-poc-arm-blocked.xapk");
    assert!(split_xapk.is_file(), "ff-poc-split.xapk fixture must exist");
    assert!(
        arm_xapk.is_file(),
        "ff-poc-arm-blocked.xapk fixture must exist"
    );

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

    let api = adb.api_level().expect("guest api level");
    let abis = adb.supported_abis().expect("guest supported abis");
    let has_bridge = adb.has_native_bridge().expect("native bridge query");
    assert_eq!(api, 34);
    assert_eq!(abis, vec!["x86_64".to_string()]);
    assert!(!has_bridge, "AOSP 14 default image has no ARM bridge");

    // Clean slate
    if adb.has_package("com.fflauncher.poctest").unwrap_or(false) {
        adb.uninstall_package("com.fflauncher.poctest")
            .expect("pre-test cleanup");
    }

    // 1. ARM64 bundle must be honestly classified and blocked pre-install
    let abi_refs: Vec<&str> = abis.iter().map(String::as_str).collect();
    let arm_report =
        inspect_package_for_abilist(&arm_xapk, api, &abi_refs).expect("ARM XAPK inspects");
    assert_eq!(
        arm_report.compatibility,
        CompatibilityAssessment::IncompatibleArchitecture
    );
    assert!(arm_report.requires_arm_translation);
    let arm_err = adb
        .install_package_bundle(&arm_xapk, true)
        .expect_err("must reject ARM64 bundle cleanly without faking install");
    assert!(arm_err
        .to_string()
        .contains("requires verified ARM translation"));

    // 2. Compatible multi-split XAPK with OBB payload: unconfirmed rejected, confirmed succeeds
    let split_report =
        inspect_package_for_abilist(&split_xapk, api, &abi_refs).expect("Split XAPK inspects");
    assert_eq!(split_report.format, PackageFormat::XapkBundle);
    assert_eq!(split_report.split_apk_names.len(), 2);
    assert_eq!(split_report.obb_expansions.len(), 1);
    assert_eq!(
        split_report.compatibility,
        CompatibilityAssessment::Compatible
    );
    assert!(adb.install_package_bundle(&split_xapk, false).is_err());

    let installed_report = adb
        .install_package_bundle(&split_xapk, true)
        .expect("atomic split XAPK + OBB install succeeds");
    assert_eq!(
        installed_report.package_name.as_deref(),
        Some("com.fflauncher.poctest")
    );
    assert!(adb
        .has_package("com.fflauncher.poctest")
        .expect("package confirmed registered in PM"));

    // 3. Launch split-installed app and verify sustained execution (>2s)
    adb.launch_package("com.fflauncher.poctest")
        .expect("launch split-installed package");
    std::thread::sleep(Duration::from_secs(2));
    let pid = adb
        .package_pid("com.fflauncher.poctest")
        .expect("pid query");
    assert!(
        pid.is_some(),
        "expected running PID for split-installed PoC"
    );

    // 4. Uninstall cleanly
    adb.uninstall_package("com.fflauncher.poctest")
        .expect("clean uninstall");
    assert!(!adb
        .has_package("com.fflauncher.poctest")
        .expect("post-uninstall check"));

    supervisor.stop().expect("clean shutdown");
    assert_eq!(supervisor.lifecycle_state(), RuntimeLifecycleState::Stopped);
    println!(
        "[Phase 04 Split XAPK] verified split+OBB install pid={:?} arm_block=true elapsed={:.2}s",
        pid,
        t0.elapsed().as_secs_f64()
    );
}

use std::sync::atomic::AtomicU8;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use ff_apk_manager::{inspect_apk, CompatibilityAssessment};
use ff_downloads::{download_file_resumable, DownloadRequest, DownloadState, DOWNLOAD_CTRL_RUN};
use ff_store::StoreCatalogue;

#[tokio::test]
#[ignore = "Requires live HTTPS internet access to verify official F-Droid APK download and SHA-256"]
async fn phase03_verified_fdroid_https_download_and_inspect() {
    let cat = StoreCatalogue::load_dev_catalogue().expect("dev catalogue loads");
    let entry = cat
        .find_by_id("org.fdroid.fdroid")
        .expect("org.fdroid.fdroid entry present");
    let url = entry
        .download_url
        .as_ref()
        .expect("F-Droid HTTPS URL configured")
        .clone();
    let expected_sha = entry
        .sha256
        .as_ref()
        .expect("F-Droid SHA-256 configured")
        .clone();

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("ff_p03_fdroid_{nonce}"));
    std::fs::create_dir_all(&dir).unwrap();

    let req = DownloadRequest {
        id: "org_fdroid_fdroid".to_string(),
        url,
        file_name: "org.fdroid.fdroid.apk".to_string(),
        expected_sha256: Some(expected_sha.clone()),
    };

    let ctrl = Arc::new(AtomicU8::new(DOWNLOAD_CTRL_RUN));
    let mut progress_events = 0usize;
    let res = download_file_resumable(&req, &dir, ctrl, |_| {
        progress_events += 1;
    })
    .await
    .expect("F-Droid HTTPS download succeeds");

    assert_eq!(res.state, DownloadState::Completed);
    assert!(res.sha256_verified);
    assert!(progress_events >= 2);
    assert_eq!(res.downloaded_bytes, 12_774_751);

    let report = inspect_apk(&dir.join("org.fdroid.fdroid.apk"), 34, "x86_64")
        .expect("APK inspection succeeds");
    assert_eq!(report.package_name.as_deref(), Some("org.fdroid.fdroid"));
    assert_eq!(report.sha256, expected_sha);
    assert_eq!(report.compatibility, CompatibilityAssessment::Compatible);
    assert!(report.requires_user_confirmation);

    println!(
        "[Phase 03 Store] F-Droid verified bytes={} events={} abi={:?}",
        res.downloaded_bytes, progress_events, report.supported_abis
    );
    let _ = std::fs::remove_dir_all(&dir);
}

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ff_core::validation::{safe_join, validate_safe_segment};
use ff_core::{AppError, CoreResult};
use reqwest::header::RANGE;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DOWNLOAD_CTRL_RUN: u8 = 0;
pub const DOWNLOAD_CTRL_PAUSE: u8 = 1;
pub const DOWNLOAD_CTRL_CANCEL: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub state: DownloadState,
    pub destination_path: String,
    pub sha256_verified: bool,
}

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub id: String,
    pub url: String,
    pub file_name: String,
    pub expected_sha256: Option<String>,
}

impl DownloadRequest {
    pub fn validate(&self, downloads_dir: &Path) -> CoreResult<PathBuf> {
        validate_safe_segment(&self.id)?;
        validate_safe_segment(&self.file_name)?;
        if !self.url.starts_with("https://") && !self.url.starts_with("http://127.0.0.1") {
            return Err(AppError::validation(
                "download URL must use HTTPS (or localhost for test harnesses)",
            ));
        }
        if let Some(hash) = &self.expected_sha256 {
            if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(AppError::validation("expected_sha256 must be 64 hex chars"));
            }
        }
        safe_join(downloads_dir, Path::new(&self.file_name))
    }
}

pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> CoreResult<bool> {
    let mut file = File::open(path)
        .map_err(|err| AppError::filesystem(format!("failed opening downloaded file: {err}")))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|err| AppError::filesystem(format!("failed reading file for hash: {err}")))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(actual.eq_ignore_ascii_case(expected_hex.trim()))
}

/// Streams a download with optional `.part` Range resume, Pause (`1`) / Cancel (`2`)
/// control states, throttled live progress callbacks, and mandatory SHA-256 verification.
pub async fn download_file_resumable<F>(
    request: &DownloadRequest,
    downloads_dir: &Path,
    control: Arc<AtomicU8>,
    mut on_progress: F,
) -> CoreResult<DownloadProgress>
where
    F: FnMut(&DownloadProgress) + Send,
{
    let final_path = request.validate(downloads_dir)?;
    let part_path = PathBuf::from(format!("{}.part", final_path.display()));
    let existing_len = part_path.metadata().map(|m| m.len()).unwrap_or(0);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|err| AppError::runtime(format!("HTTP client init failed: {err}")))?;

    let mut req = client.get(&request.url);
    if existing_len > 0 {
        req = req.header(RANGE, format!("bytes={existing_len}-"));
    }

    let mut response = req
        .send()
        .await
        .map_err(|err| AppError::runtime(format!("download request failed: {err}")))?;

    let status = response.status();
    if status.as_u16() == 416 && existing_len > 0 {
        // Handle partial mismatch cleanly by resetting corrupt `.part` and restarting once.
        let _ = std::fs::remove_file(&part_path);
        response =
            client.get(&request.url).send().await.map_err(|err| {
                AppError::runtime(format!("retry download request failed: {err}"))
            })?;
    } else if !status.is_success() {
        return Err(AppError::runtime(format!(
            "download returned HTTP {status}"
        )));
    }

    let final_status = response.status();
    if !final_status.is_success() {
        return Err(AppError::runtime(format!(
            "download returned HTTP {final_status}"
        )));
    }

    let resume_accepted = final_status.as_u16() == 206 && existing_len > 0;
    let mut file = if resume_accepted {
        OpenOptions::new()
            .append(true)
            .open(&part_path)
            .map_err(|err| AppError::filesystem(format!("failed appending .part file: {err}")))?
    } else {
        File::create(&part_path)
            .map_err(|err| AppError::filesystem(format!("failed creating .part file: {err}")))?
    };

    let base_offset = if resume_accepted { existing_len } else { 0 };
    let total_bytes = response.content_length().map(|len| base_offset + len);
    let mut downloaded_bytes = base_offset;
    let mut last_emit = Instant::now();

    on_progress(&DownloadProgress {
        id: request.id.clone(),
        downloaded_bytes,
        total_bytes,
        state: DownloadState::Downloading,
        destination_path: final_path.display().to_string(),
        sha256_verified: false,
    });

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|err| AppError::runtime(format!("stream read error: {err}")))?
    {
        let ctrl = control.load(Ordering::Relaxed);
        if ctrl == DOWNLOAD_CTRL_CANCEL {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            let cancelled = DownloadProgress {
                id: request.id.clone(),
                downloaded_bytes,
                total_bytes,
                state: DownloadState::Cancelled,
                destination_path: final_path.display().to_string(),
                sha256_verified: false,
            };
            on_progress(&cancelled);
            return Ok(cancelled);
        }
        if ctrl == DOWNLOAD_CTRL_PAUSE {
            let _ = file.flush();
            let paused = DownloadProgress {
                id: request.id.clone(),
                downloaded_bytes,
                total_bytes,
                state: DownloadState::Paused,
                destination_path: final_path.display().to_string(),
                sha256_verified: false,
            };
            on_progress(&paused);
            return Ok(paused);
        }

        file.write_all(&chunk)
            .map_err(|err| AppError::filesystem(format!("failed writing download chunk: {err}")))?;
        downloaded_bytes += chunk.len() as u64;

        if last_emit.elapsed() >= Duration::from_millis(150) {
            on_progress(&DownloadProgress {
                id: request.id.clone(),
                downloaded_bytes,
                total_bytes,
                state: DownloadState::Downloading,
                destination_path: final_path.display().to_string(),
                sha256_verified: false,
            });
            last_emit = Instant::now();
        }
    }

    file.flush()
        .map_err(|err| AppError::filesystem(format!("failed flushing download file: {err}")))?;
    drop(file);

    let sha256_verified = if let Some(expected) = &request.expected_sha256 {
        let ok = verify_file_sha256(&part_path, expected)?;
        if !ok {
            let _ = std::fs::remove_file(&part_path);
            return Err(AppError::validation(
                "downloaded file failed SHA-256 integrity verification and was removed",
            ));
        }
        true
    } else {
        false
    };

    std::fs::rename(&part_path, &final_path)
        .map_err(|err| AppError::filesystem(format!("failed finalizing download file: {err}")))?;

    let done = DownloadProgress {
        id: request.id.clone(),
        downloaded_bytes,
        total_bytes,
        state: DownloadState::Completed,
        destination_path: final_path.display().to_string(),
        sha256_verified,
    };
    on_progress(&done);
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn validates_https_and_rejects_traversal_filenames() {
        let dir = Path::new("D:/sandbox/downloads");
        let bad_http = DownloadRequest {
            id: "dl-1".to_string(),
            url: "http://evil.example.com/app.apk".to_string(),
            file_name: "app.apk".to_string(),
            expected_sha256: None,
        };
        assert!(bad_http.validate(dir).is_err());

        let bad_path = DownloadRequest {
            id: "dl-2".to_string(),
            url: "https://example.com/app.apk".to_string(),
            file_name: "../evil.apk".to_string(),
            expected_sha256: None,
        };
        assert!(bad_path.validate(dir).is_err());
    }

    #[test]
    fn verifies_sha256_digest_of_local_file() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ff_dl_hash_{nonce}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("payload.bin");
        std::fs::write(&path, b"ff-launcher-integrity-check").unwrap();

        let expected: String = Sha256::digest(b"ff-launcher-integrity-check")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert!(verify_file_sha256(&path, &expected).unwrap());
        assert!(!verify_file_sha256(&path, &"0".repeat(64)).unwrap());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn streams_resumes_range_and_verifies_sha256_locally() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;

        let payload = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
        let split_at = 20usize;
        let expected_hash: String = Sha256::digest(payload)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for _ in 0..2 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut req_buf = [0u8; 2048];
                let n = stream.read(&mut req_buf).unwrap_or(0);
                let req_str = String::from_utf8_lossy(&req_buf[..n]);
                if req_str.contains("Range: bytes=20-") {
                    let body = &payload[split_at..];
                    let hdr = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes 20-{}/{}\r\nConnection: close\r\n\r\n",
                        body.len(),
                        payload.len() - 1,
                        payload.len()
                    );
                    let _ = stream.write_all(hdr.as_bytes());
                    let _ = stream.write_all(body);
                } else {
                    let body = payload;
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(hdr.as_bytes());
                    let _ = stream.write_all(body);
                }
            }
        });

        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ff_dl_range_{nonce}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("test.apk.part"), &payload[..split_at]).unwrap();

        let req = DownloadRequest {
            id: "dl-test".to_string(),
            url: format!("http://127.0.0.1:{port}/test.apk"),
            file_name: "test.apk".to_string(),
            expected_sha256: Some(expected_hash),
        };
        let ctrl = Arc::new(AtomicU8::new(DOWNLOAD_CTRL_RUN));
        let mut updates = 0usize;
        let res = download_file_resumable(&req, &dir, ctrl, |_| {
            updates += 1;
        })
        .await
        .expect("resumable download succeeds");

        assert_eq!(res.state, DownloadState::Completed);
        assert!(res.sha256_verified);
        assert_eq!(res.downloaded_bytes, payload.len() as u64);
        assert!(updates >= 2);
        assert_eq!(std::fs::read(dir.join("test.apk")).unwrap(), payload);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

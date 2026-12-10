use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ff_core::validation::{safe_join, validate_safe_segment};
use ff_core::{AppError, CoreResult};
use reqwest::header::RANGE;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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
    let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok(actual.eq_ignore_ascii_case(expected_hex.trim()))
}

/// Streams a download with optional `.part` Range resume, pause/cancel flag,
/// and mandatory SHA-256 verification when `expected_sha256` is supplied.
pub async fn download_file_resumable(
    request: &DownloadRequest,
    downloads_dir: &Path,
    pause_or_cancel: Arc<AtomicBool>,
) -> CoreResult<DownloadProgress> {
    let final_path = request.validate(downloads_dir)?;
    let part_path = PathBuf::from(format!("{}.part", final_path.display()));
    let existing_len = part_path.metadata().map(|m| m.len()).unwrap_or(0);

    let client = reqwest::Client::builder()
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
    if !status.is_success() {
        return Err(AppError::runtime(format!("download returned HTTP {status}")));
    }

    let resume_accepted = status.as_u16() == 206 && existing_len > 0;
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

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|err| AppError::runtime(format!("stream read error: {err}")))?
    {
        if pause_or_cancel.load(Ordering::Relaxed) {
            return Ok(DownloadProgress {
                id: request.id.clone(),
                downloaded_bytes,
                total_bytes,
                state: DownloadState::Paused,
                destination_path: final_path.display().to_string(),
                sha256_verified: false,
            });
        }
        file.write_all(&chunk)
            .map_err(|err| AppError::filesystem(format!("failed writing download chunk: {err}")))?;
        downloaded_bytes += chunk.len() as u64;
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

    Ok(DownloadProgress {
        id: request.id.clone(),
        downloaded_bytes,
        total_bytes,
        state: DownloadState::Completed,
        destination_path: final_path.display().to_string(),
        sha256_verified,
    })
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
}

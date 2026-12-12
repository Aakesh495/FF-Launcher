use std::fs;
use std::path::Path;

use ff_core::{AppError, CoreResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionalAccountStatus {
    pub mode: String,
    pub signed_in: bool,
    pub display_name: String,
    pub sync_enabled: bool,
    pub credential_protection: String,
}

impl OptionalAccountStatus {
    pub fn guest(display_name: impl Into<String>) -> Self {
        Self {
            mode: "guest".to_string(),
            signed_in: false,
            display_name: display_name.into(),
            sync_enabled: false,
            credential_protection: "Windows DPAPI (optional account only)".to_string(),
        }
    }
}

/// Encrypts sensitive session tokens using Windows DPAPI (`CryptProtectData`),
/// scoped to the current Windows user account. Never stores plaintext credentials.
#[cfg(windows)]
pub fn protect_secret_dpapi(plaintext: &[u8]) -> CoreResult<Vec<u8>> {
    use std::ffi::c_void;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct DataBlob {
        cbData: u32,
        pbData: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            pDataIn: *const DataBlob,
            szDataDescr: *const u16,
            pOptionalEntropy: *const DataBlob,
            pvReserved: *mut c_void,
            pPromptStruct: *mut c_void,
            dwFlags: u32,
            pDataOut: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hMem: *mut c_void) -> *mut c_void;
    }

    if plaintext.is_empty() {
        return Err(AppError::validation("cannot protect empty secret"));
    }

    let in_blob = DataBlob {
        cbData: plaintext.len() as u32,
        pbData: plaintext.as_ptr() as *mut u8,
    };
    let mut out_blob = DataBlob {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    // CRYPTPROTECT_UI_FORBIDDEN = 0x1
    // SAFETY: `in_blob` points to valid slice memory for the duration of the call; `out_blob`
    // buffer allocated by CryptProtectData is freed via LocalFree below.
    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0x1,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return Err(AppError::Internal {
            message: "Windows DPAPI CryptProtectData failed".to_string(),
        });
    }

    // SAFETY: `CryptProtectData` succeeded with non-null `out_blob.pbData` and `out_blob.cbData` bytes;
    // copies ciphertext into Vec and frees Windows-owned memory with `LocalFree`.
    let encrypted = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(out_blob.pbData as *mut c_void);
        vec
    };
    Ok(encrypted)
}

#[cfg(windows)]
pub fn unprotect_secret_dpapi(ciphertext: &[u8]) -> CoreResult<Vec<u8>> {
    use std::ffi::c_void;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct DataBlob {
        cbData: u32,
        pbData: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptUnprotectData(
            pDataIn: *const DataBlob,
            ppszDataDescr: *mut *mut u16,
            pOptionalEntropy: *const DataBlob,
            pvReserved: *mut c_void,
            pPromptStruct: *mut c_void,
            dwFlags: u32,
            pDataOut: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hMem: *mut c_void) -> *mut c_void;
    }

    if ciphertext.is_empty() {
        return Err(AppError::validation("empty DPAPI ciphertext"));
    }

    let in_blob = DataBlob {
        cbData: ciphertext.len() as u32,
        pbData: ciphertext.as_ptr() as *mut u8,
    };
    let mut out_blob = DataBlob {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    // SAFETY: `in_blob` points to valid slice memory; decrypted buffer freed via LocalFree.
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0x1,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return Err(AppError::Internal {
            message: "Windows DPAPI CryptUnprotectData failed".to_string(),
        });
    }

    // SAFETY: `CryptUnprotectData` succeeded with non-null `out_blob.pbData` and `out_blob.cbData` bytes;
    // copies plaintext into Vec and frees Windows-owned memory with `LocalFree`.
    let decrypted = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(out_blob.pbData as *mut c_void);
        vec
    };
    Ok(decrypted)
}

pub fn save_protected_token(path: &Path, token: &str) -> CoreResult<()> {
    #[cfg(windows)]
    {
        let encrypted = protect_secret_dpapi(token.as_bytes())?;
        fs::write(path, encrypted)
            .map_err(|err| AppError::filesystem(format!("failed writing protected token: {err}")))
    }
    #[cfg(not(windows))]
    {
        let _ = (path, token);
        Err(AppError::runtime("DPAPI token protection requires Windows"))
    }
}

pub fn load_protected_token(path: &Path) -> CoreResult<Option<String>> {
    if !path.is_file() {
        return Ok(None);
    }
    #[cfg(windows)]
    {
        let bytes = fs::read(path).map_err(|err| {
            AppError::filesystem(format!("failed reading protected token: {err}"))
        })?;
        let plain = unprotect_secret_dpapi(&bytes)?;
        let token = String::from_utf8(plain).map_err(|_| AppError::Internal {
            message: "invalid UTF-8 token".to_string(),
        })?;
        Ok(Some(token))
    }
    #[cfg(not(windows))]
    {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn guest_status_never_requires_sign_in() {
        let status = OptionalAccountStatus::guest("Guest Gamer");
        assert!(!status.signed_in);
        assert_eq!(status.mode, "guest");
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_protects_and_roundtrips_token_without_plaintext_on_disk() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ff_dpapi_test_{nonce}"));
        fs::create_dir_all(&dir).unwrap();
        let token_file = dir.join("session.bin");

        let secret = "ff_optional_sync_token_987654";
        save_protected_token(&token_file, secret).expect("protect token");

        let raw_on_disk = fs::read(&token_file).unwrap();
        assert!(!raw_on_disk
            .windows(secret.len())
            .any(|w| w == secret.as_bytes()));

        let restored = load_protected_token(&token_file).expect("unprotect token");
        assert_eq!(restored.as_deref(), Some(secret));

        let _ = fs::remove_dir_all(&dir);
    }
}

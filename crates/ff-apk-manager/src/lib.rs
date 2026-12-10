use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use ff_core::{AppError, CoreResult};
use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageFormat {
    StandardApk,
    SplitApksBundle,
    XapkBundle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompatibilityAssessment {
    Compatible,
    CompatibleWithLimitations,
    IncompatibleArchitecture,
    UnsupportedAndroidVersion,
    InvalidPackage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApkInspectionReport {
    pub file_path: String,
    pub file_size_bytes: u64,
    pub format: PackageFormat,
    pub sha256: String,
    pub package_name: Option<String>,
    pub version_name: Option<String>,
    pub version_code: Option<u32>,
    pub min_sdk_version: Option<u32>,
    pub permissions: Vec<String>,
    pub supported_abis: Vec<String>,
    pub has_v1_signature: bool,
    pub has_v2_or_v3_sig_block: bool,
    pub compatibility: CompatibilityAssessment,
    pub security_warnings: Vec<String>,
    pub requires_user_confirmation: bool,
}

/// Inspects a local `.apk` file without executing or installing it.
pub fn inspect_apk(path: &Path, runtime_android_api: u32, runtime_abi: &str) -> CoreResult<ApkInspectionReport> {
    if !path.is_file() {
        return Err(AppError::filesystem(format!(
            "APK file not found: {}",
            path.display()
        )));
    }

    let format = detect_package_format(path)?;
    if format != PackageFormat::StandardApk {
        return Err(AppError::validation(
            "only standard .apk files are supported in this milestone; split/APKS/XAPK bundles are reserved for a later subphase",
        ));
    }

    let mut file = File::open(path)
        .map_err(|err| AppError::filesystem(format!("failed to open APK: {err}")))?;
    let file_size_bytes = file
        .metadata()
        .map_err(|err| AppError::filesystem(format!("failed to read APK metadata: {err}")))?
        .len();

    let sha256 = compute_sha256(&mut file)?;
    file.seek(SeekFrom::Start(0))
        .map_err(|err| AppError::filesystem(format!("failed to rewind APK: {err}")))?;

    let mut data = Vec::with_capacity(file_size_bytes.min(128 * 1024 * 1024) as usize);
    if file_size_bytes > 2 * 1024 * 1024 * 1024 {
        return Err(AppError::validation("APK exceeds 2 GB safety inspection limit"));
    }
    file.read_to_end(&mut data)
        .map_err(|err| AppError::filesystem(format!("failed to read APK contents: {err}")))?;

    let (entries, eocd_offset) = parse_zip_central_directory(&data)?;
    let has_v2_or_v3_sig_block = detect_apk_sig_block_v2(&data, eocd_offset);

    let mut abis = BTreeSet::new();
    let mut has_v1_signature = false;
    let mut manifest_bytes: Option<Vec<u8>> = None;

    for entry in &entries {
        if let Some(rest) = entry.name.strip_prefix("lib/") {
            if let Some((abi, _)) = rest.split_once('/') {
                if !abi.is_empty() {
                    abis.insert(abi.to_string());
                }
            }
        }
        if entry.name.starts_with("META-INF/")
            && (entry.name.ends_with(".RSA")
                || entry.name.ends_with(".DSA")
                || entry.name.ends_with(".EC"))
        {
            has_v1_signature = true;
        }
        if entry.name == "AndroidManifest.xml" {
            manifest_bytes = Some(extract_zip_entry(&data, entry)?);
        }
    }

    let manifest_raw = manifest_bytes.ok_or_else(|| {
        AppError::validation("invalid APK: AndroidManifest.xml is missing from archive")
    })?;
    let parsed_manifest = parse_binary_manifest(&manifest_raw);

    let supported_abis: Vec<String> = abis.into_iter().collect();
    let mut security_warnings = vec![
        "SHA-256 verifies file integrity only; it does not guarantee an APK is free of malware."
            .to_string(),
        "User confirmation is required before installing any imported APK.".to_string(),
    ];

    if !has_v1_signature && !has_v2_or_v3_sig_block {
        security_warnings.push(
            "No APK v1 or v2/v3 signature block was detected; Android package manager will likely reject this file."
                .to_string(),
        );
    }

    let compatibility = assess_compatibility(
        parsed_manifest.package_name.as_deref(),
        parsed_manifest.min_sdk_version,
        &supported_abis,
        runtime_android_api,
        runtime_abi,
        &mut security_warnings,
    );

    Ok(ApkInspectionReport {
        file_path: path.display().to_string(),
        file_size_bytes,
        format,
        sha256,
        package_name: parsed_manifest.package_name,
        version_name: parsed_manifest.version_name,
        version_code: parsed_manifest.version_code,
        min_sdk_version: parsed_manifest.min_sdk_version,
        permissions: parsed_manifest.permissions,
        supported_abis,
        has_v1_signature,
        has_v2_or_v3_sig_block,
        compatibility,
        security_warnings,
        requires_user_confirmation: true,
    })
}

fn detect_package_format(path: &Path) -> CoreResult<PackageFormat> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "apk" => Ok(PackageFormat::StandardApk),
        "apks" => Ok(PackageFormat::SplitApksBundle),
        "xapk" => Ok(PackageFormat::XapkBundle),
        _ => Err(AppError::validation(
            "unsupported package extension; expected .apk",
        )),
    }
}

fn assess_compatibility(
    package_name: Option<&str>,
    min_sdk: Option<u32>,
    abis: &[String],
    runtime_android_api: u32,
    runtime_abi: &str,
    warnings: &mut Vec<String>,
) -> CompatibilityAssessment {
    if package_name.is_none() {
        warnings.push("Failed to extract Android package identifier from AndroidManifest.xml.".to_string());
        return CompatibilityAssessment::InvalidPackage;
    }

    if let Some(min) = min_sdk {
        if min > runtime_android_api {
            warnings.push(format!(
                "APK requires Android API {min}, which exceeds runtime API {runtime_android_api}."
            ));
            return CompatibilityAssessment::UnsupportedAndroidVersion;
        }
    }

    if abis.is_empty() {
        return CompatibilityAssessment::Compatible;
    }

    if abis.iter().any(|abi| abi == runtime_abi) {
        CompatibilityAssessment::Compatible
    } else {
        warnings.push(format!(
            "APK native libraries ({}) do not include runtime ABI '{runtime_abi}'; requires verified ARM translation.",
            abis.join(", ")
        ));
        CompatibilityAssessment::IncompatibleArchitecture
    }
}

fn compute_sha256(file: &mut File) -> CoreResult<String> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|err| AppError::filesystem(format!("failed reading APK for hash: {err}")))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

struct ZipEntry {
    name: String,
    compression_method: u16,
    compressed_size: usize,
    local_header_offset: usize,
}

fn read_u16_le(buf: &[u8], offset: usize) -> Option<u16> {
    buf.get(offset..offset + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32_le(buf: &[u8], offset: usize) -> Option<u32> {
    buf.get(offset..offset + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn parse_zip_central_directory(data: &[u8]) -> CoreResult<(Vec<ZipEntry>, usize)> {
    if data.len() < 22 {
        return Err(AppError::validation("file is too small to be a valid APK/ZIP"));
    }

    let min_search = data.len().saturating_sub(22 + 65535);
    let mut eocd_pos = None;
    for pos in (min_search..=data.len() - 22).rev() {
        if &data[pos..pos + 4] == b"PK\x05\x06" {
            eocd_pos = Some(pos);
            break;
        }
    }

    let eocd_pos = eocd_pos.ok_or_else(|| AppError::validation("ZIP end-of-central-directory not found"))?;
    let total_entries = read_u16_le(data, eocd_pos + 10).unwrap_or(0) as usize;
    let cd_offset = read_u32_le(data, eocd_pos + 16).unwrap_or(0) as usize;

    if cd_offset >= eocd_pos {
        return Err(AppError::validation("corrupted ZIP central directory offset"));
    }

    let mut entries = Vec::with_capacity(total_entries);
    let mut cursor = cd_offset;
    for _ in 0..total_entries {
        if data.get(cursor..cursor + 4) != Some(b"PK\x01\x02") {
            return Err(AppError::validation("invalid ZIP central directory entry"));
        }
        let method = read_u16_le(data, cursor + 10).unwrap_or(0);
        let compressed_size = read_u32_le(data, cursor + 20).unwrap_or(0) as usize;
        let name_len = read_u16_le(data, cursor + 28).unwrap_or(0) as usize;
        let extra_len = read_u16_le(data, cursor + 30).unwrap_or(0) as usize;
        let comment_len = read_u16_le(data, cursor + 32).unwrap_or(0) as usize;
        let local_offset = read_u32_le(data, cursor + 42).unwrap_or(0) as usize;

        let name_start = cursor + 46;
        let name_end = name_start + name_len;
        let name_bytes = data
            .get(name_start..name_end)
            .ok_or_else(|| AppError::validation("truncated ZIP filename"))?;
        let name = String::from_utf8_lossy(name_bytes).to_string();

        entries.push(ZipEntry {
            name,
            compression_method: method,
            compressed_size,
            local_header_offset: local_offset,
        });

        cursor = name_end + extra_len + comment_len;
    }

    Ok((entries, cd_offset))
}

fn extract_zip_entry(data: &[u8], entry: &ZipEntry) -> CoreResult<Vec<u8>> {
    let off = entry.local_header_offset;
    if data.get(off..off + 4) != Some(b"PK\x03\x04") {
        return Err(AppError::validation("invalid ZIP local file header"));
    }
    let name_len = read_u16_le(data, off + 26).unwrap_or(0) as usize;
    let extra_len = read_u16_le(data, off + 28).unwrap_or(0) as usize;
    let payload_start = off + 30 + name_len + extra_len;
    let payload_end = payload_start + entry.compressed_size;
    let slice = data
        .get(payload_start..payload_end)
        .ok_or_else(|| AppError::validation("truncated ZIP entry payload"))?;

    match entry.compression_method {
        0 => Ok(slice.to_vec()),
        8 => {
            let mut decoder = DeflateDecoder::new(slice);
            let mut out = Vec::new();
            decoder
                .read_to_end(&mut out)
                .map_err(|err| AppError::validation(format!("failed to inflate APK entry: {err}")))?;
            Ok(out)
        }
        other => Err(AppError::validation(format!(
            "unsupported ZIP compression method {other}"
        ))),
    }
}

fn detect_apk_sig_block_v2(data: &[u8], cd_offset: usize) -> bool {
    if cd_offset < 24 {
        return false;
    }
    let magic_start = cd_offset - 16;
    data.get(magic_start..cd_offset) == Some(b"APK Sig Block 42")
}

#[derive(Default)]
struct ParsedManifest {
    package_name: Option<String>,
    version_name: Option<String>,
    version_code: Option<u32>,
    min_sdk_version: Option<u32>,
    permissions: Vec<String>,
}

/// Parses standard Android Binary XML (AXML) chunks to extract package metadata.
fn parse_binary_manifest(bytes: &[u8]) -> ParsedManifest {
    let mut out = ParsedManifest::default();
    if bytes.len() < 8 || read_u16_le(bytes, 0) != Some(0x0003) {
        return out;
    }

    let mut strings: Vec<String> = Vec::new();
    let mut cursor = 8usize;

    while cursor + 8 <= bytes.len() {
        let chunk_type = read_u16_le(bytes, cursor).unwrap_or(0);
        let header_size = read_u16_le(bytes, cursor + 2).unwrap_or(0) as usize;
        let chunk_size = read_u32_le(bytes, cursor + 4).unwrap_or(0) as usize;
        if chunk_size < 8 || cursor + chunk_size > bytes.len() {
            break;
        }

        match chunk_type {
            // RES_STRING_POOL_TYPE
            0x0001 => {
                if let Some(pool) = parse_string_pool(&bytes[cursor..cursor + chunk_size], header_size) {
                    strings = pool;
                }
            }
            // RES_XML_START_ELEMENT_TYPE
            0x0102 if cursor + 36 <= bytes.len() => {
                let name_idx = read_u32_le(bytes, cursor + 20).unwrap_or(u32::MAX) as usize;
                let attr_count = read_u16_le(bytes, cursor + 28).unwrap_or(0) as usize;
                let elem_name = strings.get(name_idx).map(String::as_str).unwrap_or("");

                let mut attr_cursor = cursor + 36;
                for _ in 0..attr_count {
                    if attr_cursor + 20 > cursor + chunk_size {
                        break;
                    }
                    let attr_name_idx = read_u32_le(bytes, attr_cursor + 4).unwrap_or(u32::MAX) as usize;
                    let raw_val_idx = read_u32_le(bytes, attr_cursor + 8).unwrap_or(u32::MAX) as usize;
                    let val_type = bytes[attr_cursor + 15];
                    let val_data = read_u32_le(bytes, attr_cursor + 16).unwrap_or(0);
                    let attr_name = strings.get(attr_name_idx).map(String::as_str).unwrap_or("");

                    let str_val = if raw_val_idx != u32::MAX as usize {
                        strings.get(raw_val_idx).cloned()
                    } else if val_type == 0x03 {
                        strings.get(val_data as usize).cloned()
                    } else {
                        None
                    };

                    match (elem_name, attr_name) {
                        ("manifest", "package") => out.package_name = str_val,
                        ("manifest", "versionName") => out.version_name = str_val,
                        ("manifest", "versionCode") => out.version_code = Some(val_data),
                        ("uses-sdk", "minSdkVersion") => out.min_sdk_version = Some(val_data),
                        ("uses-permission", "name") => {
                            if let Some(perm) = str_val {
                                out.permissions.push(perm);
                            }
                        }
                        _ => {}
                    }

                    attr_cursor += 20;
                }
            }
            _ => {}
        }

        cursor += chunk_size;
    }

    out
}

fn parse_string_pool(chunk: &[u8], header_size: usize) -> Option<Vec<String>> {
    if chunk.len() < 28 {
        return None;
    }
    let string_count = read_u32_le(chunk, 8)? as usize;
    let flags = read_u32_le(chunk, 16)?;
    let strings_start = read_u32_le(chunk, 20)? as usize;
    let is_utf8 = (flags & (1 << 8)) != 0;

    let mut result = Vec::with_capacity(string_count);
    for i in 0..string_count {
        let idx_off = header_size + i * 4;
        let str_rel = read_u32_le(chunk, idx_off)? as usize;
        let pos = strings_start + str_rel;
        if pos >= chunk.len() {
            break;
        }

        if is_utf8 {
            let mut p = pos;
            let (_, adv1) = read_utf8_len(chunk, p)?;
            p += adv1;
            let (byte_len, adv2) = read_utf8_len(chunk, p)?;
            p += adv2;
            let s = String::from_utf8_lossy(chunk.get(p..p + byte_len)?).to_string();
            result.push(s);
        } else {
            let char_len = read_u16_le(chunk, pos)? as usize;
            let mut units = Vec::with_capacity(char_len);
            let start = pos + 2;
            for j in 0..char_len {
                units.push(read_u16_le(chunk, start + j * 2)?);
            }
            result.push(String::from_utf16_lossy(&units));
        }
    }
    Some(result)
}

fn read_utf8_len(buf: &[u8], pos: usize) -> Option<(usize, usize)> {
    let first = *buf.get(pos)?;
    if (first & 0x80) == 0 {
        Some((first as usize, 1))
    } else {
        let second = *buf.get(pos + 1)?;
        Some(((((first & 0x7F) as usize) << 8) | second as usize, 2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn build_axml(package: &str, version_name: &str, version_code: u32, min_sdk: u32) -> Vec<u8> {
        let strings = [
            "manifest",
            "package",
            "versionName",
            "versionCode",
            "uses-sdk",
            "minSdkVersion",
            package,
            version_name,
        ];

        // Build UTF-8 string pool
        let mut pool_data = Vec::new();
        let mut offsets = Vec::new();
        for s in &strings {
            offsets.push(pool_data.len() as u32);
            let len = s.len() as u8;
            pool_data.push(len);
            pool_data.push(len);
            pool_data.extend_from_slice(s.as_bytes());
            pool_data.push(0);
        }
        while pool_data.len() % 4 != 0 {
            pool_data.push(0);
        }

        let header_size = 28u16;
        let strings_start = header_size as u32 + (strings.len() as u32 * 4);
        let pool_chunk_size = strings_start + pool_data.len() as u32;

        let mut pool_chunk = Vec::new();
        pool_chunk.extend_from_slice(&0x0001u16.to_le_bytes());
        pool_chunk.extend_from_slice(&header_size.to_le_bytes());
        pool_chunk.extend_from_slice(&pool_chunk_size.to_le_bytes());
        pool_chunk.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        pool_chunk.extend_from_slice(&0u32.to_le_bytes()); // styleCount
        pool_chunk.extend_from_slice(&(1u32 << 8).to_le_bytes()); // UTF8_FLAG
        pool_chunk.extend_from_slice(&strings_start.to_le_bytes());
        pool_chunk.extend_from_slice(&0u32.to_le_bytes()); // stylesStart
        for off in offsets {
            pool_chunk.extend_from_slice(&off.to_le_bytes());
        }
        pool_chunk.extend_from_slice(&pool_data);

        let start_elem = |name_idx: u32, attrs: &[(u32, u32, u8, u32)]| -> Vec<u8> {
            let chunk_size = 36 + attrs.len() * 20;
            let mut b = Vec::new();
            b.extend_from_slice(&0x0102u16.to_le_bytes());
            b.extend_from_slice(&16u16.to_le_bytes());
            b.extend_from_slice(&(chunk_size as u32).to_le_bytes());
            b.extend_from_slice(&1u32.to_le_bytes()); // line
            b.extend_from_slice(&u32::MAX.to_le_bytes()); // comment
            b.extend_from_slice(&u32::MAX.to_le_bytes()); // ns
            b.extend_from_slice(&name_idx.to_le_bytes());
            b.extend_from_slice(&0x0014u16.to_le_bytes()); // attrStart
            b.extend_from_slice(&20u16.to_le_bytes()); // attrSize
            b.extend_from_slice(&(attrs.len() as u16).to_le_bytes());
            b.extend_from_slice(&0u16.to_le_bytes());
            b.extend_from_slice(&0u16.to_le_bytes());
            b.extend_from_slice(&0u16.to_le_bytes());
            for &(aname, raw, vtype, vdata) in attrs {
                b.extend_from_slice(&u32::MAX.to_le_bytes()); // ns
                b.extend_from_slice(&aname.to_le_bytes());
                b.extend_from_slice(&raw.to_le_bytes());
                b.extend_from_slice(&8u16.to_le_bytes());
                b.push(0);
                b.push(vtype);
                b.extend_from_slice(&vdata.to_le_bytes());
            }
            b
        };

        let elem_manifest = start_elem(
            0,
            &[
                (1, 6, 0x03, 6),
                (2, 7, 0x03, 7),
                (3, u32::MAX, 0x10, version_code),
            ],
        );
        let elem_sdk = start_elem(4, &[(5, u32::MAX, 0x10, min_sdk)]);

        let total_size = 8 + pool_chunk.len() + elem_manifest.len() + elem_sdk.len();
        let mut axml = Vec::new();
        axml.extend_from_slice(&0x0003u16.to_le_bytes());
        axml.extend_from_slice(&8u16.to_le_bytes());
        axml.extend_from_slice(&(total_size as u32).to_le_bytes());
        axml.extend_from_slice(&pool_chunk);
        axml.extend_from_slice(&elem_manifest);
        axml.extend_from_slice(&elem_sdk);
        axml
    }

    fn build_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();

        for (name, content) in entries {
            let local_offset = out.len() as u32;
            let name_bytes = name.as_bytes();
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // stored
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(content.len() as u32).to_le_bytes());
            out.extend_from_slice(&(content.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(content);

            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&(content.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(content.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&local_offset.to_le_bytes());
            cd.extend_from_slice(name_bytes);
        }

        let cd_offset = out.len() as u32;
        let cd_size = cd.len() as u32;
        out.extend_from_slice(&cd);
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn inspects_valid_apk_and_detects_abi_mismatch() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ff_apk_test_{nonce}"));
        fs::create_dir_all(&dir).unwrap();
        let apk_path = dir.join("sample.apk");

        let axml = build_axml("com.example.game", "2.1.0", 42, 24);
        let zip = build_stored_zip(&[
            ("AndroidManifest.xml", &axml),
            ("lib/arm64-v8a/libgame.so", b"ELF"),
            ("META-INF/CERT.RSA", b"SIG"),
        ]);
        File::create(&apk_path).unwrap().write_all(&zip).unwrap();

        let report = inspect_apk(&apk_path, 34, "x86_64").expect("inspection succeeds");
        assert_eq!(report.package_name.as_deref(), Some("com.example.game"));
        assert_eq!(report.version_name.as_deref(), Some("2.1.0"));
        assert_eq!(report.version_code, Some(42));
        assert_eq!(report.min_sdk_version, Some(24));
        assert!(report.has_v1_signature);
        assert!(report.requires_user_confirmation);
        assert_eq!(report.supported_abis, vec!["arm64-v8a".to_string()]);
        assert_eq!(
            report.compatibility,
            CompatibilityAssessment::IncompatibleArchitecture
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn inspects_generated_poc_test_apk_if_present() {
        let fixture = Path::new("../../tests/fixtures/ff-poc-test.apk");
        if !fixture.is_file() {
            return;
        }
        let report = inspect_apk(fixture, 28, "x86_64").expect("fixture APK inspection");
        assert_eq!(report.package_name.as_deref(), Some("com.fflauncher.poctest"));
        assert_eq!(report.version_name.as_deref(), Some("1.0.0"));
        assert_eq!(report.version_code, Some(1));
        assert_eq!(report.min_sdk_version, Some(24));
        assert!(report.has_v1_signature);
        assert_eq!(report.compatibility, CompatibilityAssessment::Compatible);
    }
}

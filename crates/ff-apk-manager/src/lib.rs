use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ff_core::validation::validate_safe_segment;
use ff_core::{AppError, CoreResult};
use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_ARCHIVE_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024; // 4 GiB
const MAX_CENTRAL_DIR_BYTES: usize = 64 * 1024 * 1024; // 64 MiB
const MAX_ZIP_ENTRIES: usize = 50_000;
const MAX_MANIFEST_XML_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB
const MAX_XAPK_JSON_BYTES: u64 = 4 * 1024 * 1024; // 4 MiB
const MAX_SPLIT_APK_STAGE_BYTES: u64 = 1024 * 1024 * 1024; // 1 GiB per split APK
const MAX_TOTAL_STAGE_BYTES: u64 = 4 * 1024 * 1024 * 1024; // 4 GiB total staged bundle

static STAGE_NONCE: AtomicU64 = AtomicU64::new(1);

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObbExpansionInfo {
    pub id: Option<String>,
    pub file_name: String,
    pub install_location: String,
    pub install_path: String,
    pub compressed_size_bytes: u64,
    pub uncompressed_size_bytes: u64,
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
    #[serde(default)]
    pub split_apk_names: Vec<String>,
    #[serde(default)]
    pub obb_expansions: Vec<ObbExpansionInfo>,
    #[serde(default)]
    pub has_gms_dependency_hint: bool,
    #[serde(default)]
    pub requires_arm_translation: bool,
    #[serde(default)]
    pub arm64_supported: bool,
    #[serde(default)]
    pub x86_64_supported: bool,
    #[serde(default)]
    pub recommended_runtime_id: Option<String>,
    #[serde(default)]
    pub compatibility_explanation: String,
    pub compatibility: CompatibilityAssessment,
    pub security_warnings: Vec<String>,
    pub requires_user_confirmation: bool,
}

#[derive(Debug, Clone)]
pub struct StagedObbFile {
    pub local_path: PathBuf,
    pub guest_rel_path: String,
    pub size_bytes: u64,
}

pub struct StagedPackageBundle {
    pub report: ApkInspectionReport,
    pub apk_paths: Vec<PathBuf>,
    pub obb_files: Vec<StagedObbFile>,
    _temp_dir: Option<ScopedTempDir>,
}

struct ScopedTempDir {
    path: PathBuf,
}

impl ScopedTempDir {
    fn new(prefix: &str) -> CoreResult<Self> {
        let nonce = STAGE_NONCE.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("{prefix}_{pid}_{nonce}"));
        fs::create_dir_all(&path).map_err(|err| {
            AppError::filesystem(format!(
                "failed to create scoped staging directory {}: {err}",
                path.display()
            ))
        })?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScopedTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Inspects a local `.apk`, `.apks`, or `.xapk` file against a single ABI or comma-separated abilist.
pub fn inspect_apk(
    path: &Path,
    runtime_android_api: u32,
    runtime_abi: &str,
) -> CoreResult<ApkInspectionReport> {
    let abilist: Vec<&str> = runtime_abi
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    inspect_package_for_abilist(path, runtime_android_api, &abilist)
}

/// Inspects a local `.apk`, `.apks`, or `.xapk` package using streaming seek-based ZIP reads
/// (bounded memory even for large split bundles) without executing or installing it.
pub fn inspect_package_for_abilist(
    path: &Path,
    runtime_android_api: u32,
    runtime_abilist: &[&str],
) -> CoreResult<ApkInspectionReport> {
    let (report, _) = inspect_or_stage_internal(path, runtime_android_api, runtime_abilist, false)?;
    Ok(report)
}

/// Inspects and safely stages `.apk`, `.apks`, or compatible split APKs + `.obb` expansion payloads
/// into a scoped temporary directory cleaned up automatically when the returned handle drops.
pub fn stage_package_bundle_for_install(
    path: &Path,
    runtime_android_api: u32,
    runtime_abilist: &[&str],
) -> CoreResult<StagedPackageBundle> {
    let (_report, staged) =
        inspect_or_stage_internal(path, runtime_android_api, runtime_abilist, true)?;
    staged.ok_or_else(|| AppError::runtime("failed staging package bundle for install"))
}

fn inspect_or_stage_internal(
    path: &Path,
    runtime_android_api: u32,
    runtime_abilist: &[&str],
    stage_files: bool,
) -> CoreResult<(ApkInspectionReport, Option<StagedPackageBundle>)> {
    if !path.is_file() {
        return Err(AppError::filesystem(format!(
            "Package file not found: {}",
            path.display()
        )));
    }

    let format = detect_package_format(path)?;
    let mut file = File::open(path)
        .map_err(|err| AppError::filesystem(format!("failed to open package: {err}")))?;
    let file_size_bytes = file
        .metadata()
        .map_err(|err| AppError::filesystem(format!("failed to read package metadata: {err}")))?
        .len();

    if file_size_bytes > MAX_ARCHIVE_FILE_BYTES {
        return Err(AppError::validation(
            "package exceeds 4 GiB safety inspection limit",
        ));
    }

    let sha256 = compute_sha256_streaming(&mut file)?;
    file.seek(SeekFrom::Start(0))
        .map_err(|err| AppError::filesystem(format!("failed to rewind package: {err}")))?;

    match format {
        PackageFormat::StandardApk => {
            let single = inspect_apk_reader(&mut file, file_size_bytes)?;
            let mut security_warnings = default_security_warnings();
            if !single.has_v1_signature && !single.has_v2_or_v3_sig_block {
                security_warnings.push(
                    "No APK v1 or v2/v3 signature block was detected; Android package manager will likely reject this file."
                        .to_string(),
                );
            }
            let outcome = assess_compatibility(
                single.manifest.package_name.as_deref(),
                single.manifest.min_sdk_version,
                &single.supported_abis,
                single.manifest.has_gms_dependency_hint,
                runtime_android_api,
                runtime_abilist,
                &mut security_warnings,
            );

            let report = ApkInspectionReport {
                file_path: path.display().to_string(),
                file_size_bytes,
                format,
                sha256,
                package_name: single.manifest.package_name,
                version_name: single.manifest.version_name,
                version_code: single.manifest.version_code,
                min_sdk_version: single.manifest.min_sdk_version,
                permissions: single.manifest.permissions,
                supported_abis: single.supported_abis,
                has_v1_signature: single.has_v1_signature,
                has_v2_or_v3_sig_block: single.has_v2_or_v3_sig_block,
                split_apk_names: Vec::new(),
                obb_expansions: Vec::new(),
                has_gms_dependency_hint: single.manifest.has_gms_dependency_hint,
                requires_arm_translation: outcome.requires_arm_translation,
                arm64_supported: outcome.arm64_supported,
                x86_64_supported: outcome.x86_64_supported,
                recommended_runtime_id: outcome.recommended_runtime_id,
                compatibility_explanation: outcome.compatibility_explanation,
                compatibility: outcome.compatibility,
                security_warnings,
                requires_user_confirmation: true,
            };

            let staged = if stage_files {
                Some(StagedPackageBundle {
                    report: report.clone(),
                    apk_paths: vec![path.to_path_buf()],
                    obb_files: Vec::new(),
                    _temp_dir: None,
                })
            } else {
                None
            };
            Ok((report, staged))
        }
        PackageFormat::SplitApksBundle | PackageFormat::XapkBundle => inspect_or_stage_container(
            path,
            &mut file,
            file_size_bytes,
            format,
            sha256,
            runtime_android_api,
            runtime_abilist,
            stage_files,
        ),
    }
}

struct SingleApkDetails {
    manifest: ParsedManifest,
    supported_abis: Vec<String>,
    has_v1_signature: bool,
    has_v2_or_v3_sig_block: bool,
}

fn inspect_apk_reader<R: Read + Seek>(
    reader: &mut R,
    file_size_bytes: u64,
) -> CoreResult<SingleApkDetails> {
    let (entries, cd_offset) = parse_zip_central_directory_streaming(reader, file_size_bytes)?;
    let has_v2_or_v3_sig_block = detect_apk_sig_block_v2_streaming(reader, cd_offset)?;

    let mut abis = BTreeSet::new();
    let mut has_v1_signature = false;
    let mut manifest_entry: Option<ZipEntry> = None;

    for entry in entries {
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
            manifest_entry = Some(entry);
        }
    }

    let manifest_entry = manifest_entry.ok_or_else(|| {
        AppError::validation("invalid APK: AndroidManifest.xml is missing from archive")
    })?;
    let manifest_raw = extract_zip_entry_capped(reader, &manifest_entry, MAX_MANIFEST_XML_BYTES)?;
    let manifest = parse_binary_manifest(&manifest_raw);

    Ok(SingleApkDetails {
        manifest,
        supported_abis: abis.into_iter().collect(),
        has_v1_signature,
        has_v2_or_v3_sig_block,
    })
}

#[derive(Debug, Deserialize)]
struct XapkManifestJson {
    xapk_version: Option<u32>,
    package_name: Option<String>,
    version_code: Option<serde_json::Value>,
    version_name: Option<String>,
    min_sdk_version: Option<serde_json::Value>,
    permissions: Option<Vec<String>>,
    #[serde(default)]
    split_apks: Vec<XapkSplitEntry>,
    #[serde(default)]
    expansions: Vec<XapkExpansionEntry>,
}

#[derive(Debug, Deserialize)]
struct XapkSplitEntry {
    file: String,
    id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XapkExpansionEntry {
    file: String,
    install_location: Option<String>,
    install_path: Option<String>,
}

struct ContainerSplitInspection {
    entry: ZipEntry,
    details: SingleApkDetails,
    declared_id: Option<String>,
}

#[allow(clippy::too_many_arguments)]
fn inspect_or_stage_container(
    archive_path: &Path,
    file: &mut File,
    file_size_bytes: u64,
    format: PackageFormat,
    sha256: String,
    runtime_android_api: u32,
    runtime_abilist: &[&str],
    stage_files: bool,
) -> CoreResult<(ApkInspectionReport, Option<StagedPackageBundle>)> {
    let (entries, _) = parse_zip_central_directory_streaming(file, file_size_bytes)?;
    let temp_dir = ScopedTempDir::new("ff_bundle_stage")?;

    let mut security_warnings = default_security_warnings();
    let mut xapk_manifest: Option<XapkManifestJson> = None;

    if format == PackageFormat::XapkBundle {
        let mf_entry = entries
            .iter()
            .find(|e| e.name == "manifest.json")
            .cloned()
            .ok_or_else(|| {
                AppError::validation("invalid .xapk bundle: manifest.json is missing")
            })?;
        let raw_json = extract_zip_entry_capped(file, &mf_entry, MAX_XAPK_JSON_BYTES)?;
        let parsed: XapkManifestJson = serde_json::from_slice(&raw_json).map_err(|err| {
            AppError::validation(format!("invalid .xapk manifest.json schema: {err}"))
        })?;
        let _ = parsed.xapk_version;
        xapk_manifest = Some(parsed);
    }

    // Collect target split entries and validate every declared XAPK entry exists safely.
    let mut apk_targets: Vec<(ZipEntry, Option<String>)> = Vec::new();
    let mut obb_infos: Vec<(ZipEntry, ObbExpansionInfo)> = Vec::new();

    if let Some(ref mf) = xapk_manifest {
        let declared_pkg = mf
            .package_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::validation(".xapk manifest.json missing package_name"))?;
        validate_android_package_id(declared_pkg)?;

        if mf.split_apks.is_empty() {
            // Legacy single base XAPK (<package_name>.apk alongside OBB)
            for entry in &entries {
                if entry.name.to_ascii_lowercase().ends_with(".apk") {
                    apk_targets.push((entry.clone(), None));
                }
            }
        } else {
            for sp in &mf.split_apks {
                validate_zip_entry_path(&sp.file)?;
                let found = entries
                    .iter()
                    .find(|e| e.name == sp.file)
                    .cloned()
                    .ok_or_else(|| {
                        AppError::validation(format!(
                            ".xapk manifest references missing APK split: {}",
                            sp.file
                        ))
                    })?;
                apk_targets.push((found, sp.id.clone()));
            }
        }

        for exp in &mf.expansions {
            validate_zip_entry_path(&exp.file)?;
            let found = entries
                .iter()
                .find(|e| e.name == exp.file)
                .cloned()
                .ok_or_else(|| {
                    AppError::validation(format!(
                        ".xapk manifest references missing expansion OBB: {}",
                        exp.file
                    ))
                })?;
            let install_location = exp
                .install_location
                .clone()
                .unwrap_or_else(|| "EXTERNAL_STORAGE".to_string());
            if install_location != "EXTERNAL_STORAGE" && install_location != "EXTERNAL" {
                return Err(AppError::validation(format!(
                    "unsupported XAPK expansion install_location '{install_location}'"
                )));
            }
            let raw_install_path = exp
                .install_path
                .as_deref()
                .ok_or_else(|| AppError::validation("XAPK expansion missing install_path"))?;
            let sanitized_rel_path = validate_obb_install_path(raw_install_path, declared_pkg)?;
            let file_name = sanitized_rel_path
                .rsplit('/')
                .next()
                .unwrap_or(&found.name)
                .to_string();
            obb_infos.push((
                found.clone(),
                ObbExpansionInfo {
                    id: Some("main".to_string()),
                    file_name,
                    install_location,
                    install_path: sanitized_rel_path,
                    compressed_size_bytes: found.compressed_size,
                    uncompressed_size_bytes: found.uncompressed_size,
                },
            ));
        }
    } else {
        // APKS bundle: inspect every *.apk entry in the archive.
        for entry in &entries {
            if entry.name.to_ascii_lowercase().ends_with(".apk") {
                apk_targets.push((entry.clone(), None));
            }
        }
    }

    if apk_targets.is_empty() {
        return Err(AppError::validation(
            "split bundle contains no installable .apk payloads",
        ));
    }

    let mut inspected_splits: Vec<ContainerSplitInspection> = Vec::with_capacity(apk_targets.len());
    let mut staged_apk_map: Vec<(String, PathBuf)> = Vec::new();
    let mut total_staged_bytes: u64 = 0;

    for (idx, (entry, declared_id)) in apk_targets.into_iter().enumerate() {
        let details = if entry.compression_method == 0 {
            let payload_off = local_payload_offset(file, entry.local_header_offset)?;
            let mut sub = SubRangeReader::new(file, payload_off, entry.compressed_size)?;
            inspect_apk_reader(&mut sub, entry.compressed_size)?
        } else {
            let staged_path = temp_dir
                .path()
                .join(format!("inspect_{idx}_{}", safe_leaf_name(&entry.name)));
            let written = extract_zip_entry_to_file_capped(
                file,
                &entry,
                &staged_path,
                MAX_SPLIT_APK_STAGE_BYTES,
                &mut total_staged_bytes,
            )?;
            let mut sf = File::open(&staged_path).map_err(|err| {
                AppError::filesystem(format!("failed opening extracted split APK: {err}"))
            })?;
            let d = inspect_apk_reader(&mut sf, written)?;
            if stage_files {
                staged_apk_map.push((entry.name.clone(), staged_path));
            } else {
                let _ = fs::remove_file(&staged_path);
            }
            d
        };

        inspected_splits.push(ContainerSplitInspection {
            entry,
            details,
            declared_id,
        });
    }

    // Verify all splits belong to one consistent Android package identifier.
    let mut package_names = BTreeSet::new();
    for sp in &inspected_splits {
        if let Some(ref pkg) = sp.details.manifest.package_name {
            package_names.insert(pkg.clone());
        } else {
            return Err(AppError::validation(format!(
                "split APK '{}' is missing package identifier",
                sp.entry.name
            )));
        }
    }
    if package_names.len() != 1 {
        return Err(AppError::validation(format!(
            "split bundle contains inconsistent package identifiers: {}",
            package_names.into_iter().collect::<Vec<_>>().join(", ")
        )));
    }
    let package_name = package_names.into_iter().next();

    if let Some(ref mf) = xapk_manifest {
        if mf.package_name.as_deref() != package_name.as_deref() {
            return Err(AppError::validation(
                ".xapk manifest.json package_name disagrees with base APK AndroidManifest.xml",
            ));
        }
    }

    // Find base APK (`split` attribute absent, or named `base.apk` / `id == "base"`).
    let base_idx = inspected_splits
        .iter()
        .position(|s| s.details.manifest.split_name.is_none())
        .or_else(|| {
            inspected_splits
                .iter()
                .position(|s| s.declared_id.as_deref() == Some("base"))
        })
        .ok_or_else(|| {
            AppError::validation("split bundle has no base APK (manifest without split attribute)")
        })?;

    let mut all_abis = BTreeSet::new();
    let mut split_names = Vec::with_capacity(inspected_splits.len());
    let mut selected_split_indices = Vec::new();
    let mut any_unsigned = false;
    let mut all_v1 = true;
    let mut all_v2 = true;
    let mut has_gms_hint = false;
    let mut min_sdk = inspected_splits[base_idx].details.manifest.min_sdk_version;
    let mut permissions_set = BTreeSet::new();

    for p in &inspected_splits[base_idx].details.manifest.permissions {
        permissions_set.insert(p.clone());
    }
    if let Some(ref mf) = xapk_manifest {
        if min_sdk.is_none() {
            min_sdk = mf.min_sdk_version.as_ref().and_then(parse_flexible_u32);
        }
        if let Some(ref perms) = mf.permissions {
            for p in perms {
                permissions_set.insert(p.clone());
            }
        }
    }

    for (idx, sp) in inspected_splits.iter().enumerate() {
        split_names.push(sp.entry.name.clone());
        for abi in &sp.details.supported_abis {
            all_abis.insert(abi.clone());
        }
        if !sp.details.has_v1_signature && !sp.details.has_v2_or_v3_sig_block {
            any_unsigned = true;
        }
        all_v1 &= sp.details.has_v1_signature;
        all_v2 &= sp.details.has_v2_or_v3_sig_block;
        has_gms_hint |= sp.details.manifest.has_gms_dependency_hint;

        if idx == base_idx {
            continue;
        }
        // Select compatible split APKs:
        // Keep splits without native ABI restrictions, or splits whose native ABIs intersect runtime_abilist.
        let split_abis = &sp.details.supported_abis;
        if split_abis.is_empty()
            || split_abis
                .iter()
                .any(|abi| runtime_abilist.iter().any(|r| r == abi))
        {
            selected_split_indices.push(idx);
        }
    }

    if any_unsigned {
        security_warnings.push(
            "One or more split APKs in this bundle lack v1/v2/v3 signature metadata; Android PackageInstaller will reject unsigned splits."
                .to_string(),
        );
    }
    if !obb_infos.is_empty() {
        security_warnings.push(format!(
            "Bundle includes {} OBB expansion payload(s) targeted strictly to Android/obb/{}/.",
            obb_infos.len(),
            package_name.as_deref().unwrap_or("unknown")
        ));
    }

    let supported_abis: Vec<String> = all_abis.into_iter().collect();
    let outcome = assess_compatibility(
        package_name.as_deref(),
        min_sdk,
        &supported_abis,
        has_gms_hint,
        runtime_android_api,
        runtime_abilist,
        &mut security_warnings,
    );

    let version_name = inspected_splits[base_idx]
        .details
        .manifest
        .version_name
        .clone()
        .or_else(|| xapk_manifest.as_ref().and_then(|m| m.version_name.clone()));
    let version_code = inspected_splits[base_idx]
        .details
        .manifest
        .version_code
        .or_else(|| {
            xapk_manifest
                .as_ref()
                .and_then(|m| m.version_code.as_ref().and_then(parse_flexible_u32))
        });

    let report_obb_infos: Vec<ObbExpansionInfo> =
        obb_infos.iter().map(|(_, info)| info.clone()).collect();

    let report = ApkInspectionReport {
        file_path: archive_path.display().to_string(),
        file_size_bytes,
        format,
        sha256,
        package_name,
        version_name,
        version_code,
        min_sdk_version: min_sdk,
        permissions: permissions_set.into_iter().collect(),
        supported_abis,
        has_v1_signature: all_v1,
        has_v2_or_v3_sig_block: all_v2,
        split_apk_names: split_names,
        obb_expansions: report_obb_infos,
        has_gms_dependency_hint: has_gms_hint,
        requires_arm_translation: outcome.requires_arm_translation,
        arm64_supported: outcome.arm64_supported,
        x86_64_supported: outcome.x86_64_supported,
        recommended_runtime_id: outcome.recommended_runtime_id,
        compatibility_explanation: outcome.compatibility_explanation,
        compatibility: outcome.compatibility,
        security_warnings,
        requires_user_confirmation: true,
    };

    if !stage_files {
        return Ok((report, None));
    }

    // Stage base + selected split APKs and validated OBB payloads in deterministic order.
    let mut apk_paths = Vec::new();
    let mut ordered_indices = Vec::with_capacity(1 + selected_split_indices.len());
    ordered_indices.push(base_idx);
    ordered_indices.extend(selected_split_indices);

    for idx in ordered_indices {
        let entry = &inspected_splits[idx].entry;
        if let Some((_, existing)) = staged_apk_map.iter().find(|(n, _)| n == &entry.name) {
            apk_paths.push(existing.clone());
        } else {
            let dest = temp_dir
                .path()
                .join(format!("stage_{idx}_{}", safe_leaf_name(&entry.name)));
            extract_zip_entry_to_file_capped(
                file,
                entry,
                &dest,
                MAX_SPLIT_APK_STAGE_BYTES,
                &mut total_staged_bytes,
            )?;
            apk_paths.push(dest);
        }
    }

    let mut staged_obbs = Vec::new();
    for (idx, (entry, info)) in obb_infos.into_iter().enumerate() {
        let obb_dest = temp_dir
            .path()
            .join(format!("obb_{idx}_{}", safe_leaf_name(&info.file_name)));
        let written = extract_zip_entry_to_file_capped(
            file,
            &entry,
            &obb_dest,
            MAX_TOTAL_STAGE_BYTES,
            &mut total_staged_bytes,
        )?;
        staged_obbs.push(StagedObbFile {
            local_path: obb_dest,
            guest_rel_path: info.install_path,
            size_bytes: written,
        });
    }

    let staged = StagedPackageBundle {
        report: report.clone(),
        apk_paths,
        obb_files: staged_obbs,
        _temp_dir: Some(temp_dir),
    };

    Ok((report, Some(staged)))
}

fn default_security_warnings() -> Vec<String> {
    vec![
        "SHA-256 verifies file integrity only; it does not guarantee a package is free of malware."
            .to_string(),
        "User confirmation is required before installing any imported package or split bundle."
            .to_string(),
    ]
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
            "unsupported package extension; expected .apk, .apks, or .xapk",
        )),
    }
}

struct CompatibilityOutcome {
    compatibility: CompatibilityAssessment,
    requires_arm_translation: bool,
    arm64_supported: bool,
    x86_64_supported: bool,
    recommended_runtime_id: Option<String>,
    compatibility_explanation: String,
}

fn assess_compatibility(
    package_name: Option<&str>,
    min_sdk: Option<u32>,
    abis: &[String],
    has_gms_dependency_hint: bool,
    runtime_android_api: u32,
    runtime_abilist: &[&str],
    warnings: &mut Vec<String>,
) -> CompatibilityOutcome {
    let has_arm64 = abis.iter().any(|a| a == "arm64-v8a");
    let has_x86_64 = abis.iter().any(|a| a == "x86_64");
    let arm64_supported = abis.is_empty() || has_arm64;
    let x86_64_supported = abis.is_empty() || has_x86_64;

    if package_name.is_none() {
        let msg =
            "Failed to extract Android package identifier from AndroidManifest.xml.".to_string();
        warnings.push(msg.clone());
        return CompatibilityOutcome {
            compatibility: CompatibilityAssessment::InvalidPackage,
            requires_arm_translation: false,
            arm64_supported,
            x86_64_supported,
            recommended_runtime_id: None,
            compatibility_explanation: msg,
        };
    }

    if let Some(min) = min_sdk {
        if min > runtime_android_api {
            let msg = format!(
                "Package requires Android API {min}, which exceeds active runtime API {runtime_android_api}."
            );
            warnings.push(msg.clone());
            return CompatibilityOutcome {
                compatibility: CompatibilityAssessment::UnsupportedAndroidVersion,
                requires_arm_translation: false,
                arm64_supported,
                x86_64_supported,
                recommended_runtime_id: None,
                compatibility_explanation: msg,
            };
        }
    }

    let gms_suffix = if has_gms_dependency_hint {
        warnings.push(
            "Manifest references Google Play Services / Billing; pure AOSP runtime has no GMS installed."
                .to_string(),
        );
        " Requires Google Play Services (GMS is unavailable in pure AOSP)."
    } else {
        ""
    };

    if abis.is_empty() {
        let status = if has_gms_dependency_hint {
            CompatibilityAssessment::CompatibleWithLimitations
        } else {
            CompatibilityAssessment::Compatible
        };
        return CompatibilityOutcome {
            compatibility: status,
            requires_arm_translation: false,
            arm64_supported: true,
            x86_64_supported: true,
            recommended_runtime_id: Some("ff-aosp-x86_64".to_string()),
            compatibility_explanation: format!(
                "Universal / architecture-independent package compatible with FF AOSP 14 x86_64 (WHPX).{gms_suffix}"
            ),
        };
    }

    if abis
        .iter()
        .any(|abi| runtime_abilist.iter().any(|r| r == abi))
    {
        let status = if has_gms_dependency_hint {
            CompatibilityAssessment::CompatibleWithLimitations
        } else {
            CompatibilityAssessment::Compatible
        };
        return CompatibilityOutcome {
            compatibility: status,
            requires_arm_translation: false,
            arm64_supported,
            x86_64_supported,
            recommended_runtime_id: Some(
                if runtime_abilist.contains(&"arm64-v8a") && !has_x86_64 {
                    "ff-aosp-arm64-tcg".to_string()
                } else {
                    "ff-aosp-x86_64".to_string()
                },
            ),
            compatibility_explanation: format!(
                "Package ABIs [{}] match active runtime ABI list [{}].{gms_suffix}",
                abis.join(", "),
                runtime_abilist.join(", ")
            ),
        };
    }

    let is_arm_only = abis
        .iter()
        .all(|a| a == "arm64-v8a" || a == "armeabi-v7a" || a == "armeabi");
    let recommended = if has_arm64 {
        Some("ff-aosp-arm64-tcg".to_string())
    } else {
        None
    };
    let explanation = if has_arm64 {
        format!(
            "Package ships ARM binaries [{}] only; incompatible with pure x86_64 WHPX runtime (no proprietary ARM translation bridge). Requires an external AOSP 14 arm64-v8a image for QEMU TCG mode (software CPU emulation, reduced FPS) or an x86_64 build.{gms_suffix}",
            abis.join(", ")
        )
    } else {
        format!(
            "Native libraries [{}] do not match active runtime ABI list [{}].{gms_suffix}",
            abis.join(", "),
            runtime_abilist.join(", ")
        )
    };
    warnings.push(explanation.clone());
    CompatibilityOutcome {
        compatibility: CompatibilityAssessment::IncompatibleArchitecture,
        requires_arm_translation: is_arm_only,
        arm64_supported,
        x86_64_supported,
        recommended_runtime_id: recommended,
        compatibility_explanation: explanation,
    }
}

fn compute_sha256_streaming(file: &mut File) -> CoreResult<String> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|err| {
            AppError::filesystem(format!("failed reading package for hash: {err}"))
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Debug, Clone)]
struct ZipEntry {
    name: String,
    compression_method: u16,
    compressed_size: u64,
    uncompressed_size: u64,
    local_header_offset: u64,
}

fn read_u16_le(buf: &[u8], offset: usize) -> Option<u16> {
    buf.get(offset..offset + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32_le(buf: &[u8], offset: usize) -> Option<u32> {
    buf.get(offset..offset + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_u64_le(buf: &[u8], offset: usize) -> Option<u64> {
    buf.get(offset..offset + 8)
        .map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
}

fn validate_zip_entry_path(name: &str) -> CoreResult<()> {
    if name.is_empty() || name.contains('\0') || name.contains('\\') {
        return Err(AppError::validation(format!(
            "unsafe ZIP entry name '{name}'"
        )));
    }
    if name.starts_with('/') || name.as_bytes().get(1) == Some(&b':') {
        return Err(AppError::validation(format!(
            "absolute path rejected in ZIP entry '{name}'"
        )));
    }
    for seg in name.split('/') {
        if seg == ".." {
            return Err(AppError::validation(format!(
                "path traversal '..' rejected in ZIP entry '{name}'"
            )));
        }
    }
    Ok(())
}

fn validate_obb_install_path(raw_path: &str, package_name: &str) -> CoreResult<String> {
    let normalized = raw_path.trim().replace('\\', "/");
    validate_zip_entry_path(&normalized)?;
    let expected_prefix = format!("Android/obb/{package_name}/");
    let file_part = normalized.strip_prefix(&expected_prefix).ok_or_else(|| {
        AppError::validation(format!(
            "XAPK OBB install_path '{raw_path}' must target '{expected_prefix}<file>.obb'"
        ))
    })?;
    if file_part.contains('/') || !file_part.to_ascii_lowercase().ends_with(".obb") {
        return Err(AppError::validation(format!(
            "invalid XAPK OBB expansion filename '{file_part}'"
        )));
    }
    validate_safe_segment(file_part)?;
    Ok(format!("{expected_prefix}{file_part}"))
}

fn validate_android_package_id(pkg: &str) -> CoreResult<()> {
    if pkg.len() < 3 || pkg.len() > 150 || !pkg.contains('.') {
        return Err(AppError::validation("invalid package identifier"));
    }
    if !pkg
        .split('.')
        .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
    {
        return Err(AppError::validation(
            "invalid package identifier characters",
        ));
    }
    Ok(())
}

fn safe_leaf_name(entry_name: &str) -> String {
    let leaf = entry_name.rsplit('/').next().unwrap_or("payload");
    let cleaned: String = leaf
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "payload".to_string()
    } else {
        cleaned
    }
}

fn parse_flexible_u32(val: &serde_json::Value) -> Option<u32> {
    match val {
        serde_json::Value::Number(n) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        serde_json::Value::String(s) => s.trim().parse::<u32>().ok(),
        _ => None,
    }
}

fn parse_zip_central_directory_streaming<R: Read + Seek>(
    reader: &mut R,
    file_size: u64,
) -> CoreResult<(Vec<ZipEntry>, u64)> {
    if file_size < 22 {
        return Err(AppError::validation(
            "file is too small to be a valid APK/ZIP archive",
        ));
    }

    let tail_len = file_size.min(22 + 65_535) as usize;
    let tail_start = file_size - tail_len as u64;
    reader
        .seek(SeekFrom::Start(tail_start))
        .map_err(|err| AppError::filesystem(format!("failed seeking ZIP tail: {err}")))?;
    let mut tail = vec![0u8; tail_len];
    reader
        .read_exact(&mut tail)
        .map_err(|err| AppError::filesystem(format!("failed reading ZIP tail: {err}")))?;

    let mut eocd_rel = None;
    for pos in (0..=tail_len - 22).rev() {
        if &tail[pos..pos + 4] == b"PK\x05\x06" {
            eocd_rel = Some(pos);
            break;
        }
    }
    let eocd_rel =
        eocd_rel.ok_or_else(|| AppError::validation("ZIP end-of-central-directory not found"))?;
    let eocd_abs = tail_start + eocd_rel as u64;

    let mut total_entries = read_u16_le(&tail, eocd_rel + 10).unwrap_or(0) as u64;
    let mut cd_size = read_u32_le(&tail, eocd_rel + 12).unwrap_or(0) as u64;
    let mut cd_offset = read_u32_le(&tail, eocd_rel + 16).unwrap_or(0) as u64;

    if (total_entries == u16::MAX as u64
        || cd_size == u32::MAX as u64
        || cd_offset == u32::MAX as u64)
        && eocd_abs >= 20
    {
        let mut loc = [0u8; 20];
        reader
            .seek(SeekFrom::Start(eocd_abs - 20))
            .map_err(|err| AppError::filesystem(format!("failed seeking Zip64 locator: {err}")))?;
        reader
            .read_exact(&mut loc)
            .map_err(|err| AppError::filesystem(format!("failed reading Zip64 locator: {err}")))?;
        if &loc[0..4] == b"PK\x06\x07" {
            let z64_off = read_u64_le(&loc, 8).unwrap_or(0);
            if z64_off + 56 <= eocd_abs {
                let mut z64 = [0u8; 56];
                reader.seek(SeekFrom::Start(z64_off)).map_err(|err| {
                    AppError::filesystem(format!("failed seeking Zip64 EOCD: {err}"))
                })?;
                reader.read_exact(&mut z64).map_err(|err| {
                    AppError::filesystem(format!("failed reading Zip64 EOCD: {err}"))
                })?;
                if &z64[0..4] == b"PK\x06\x06" {
                    total_entries = read_u64_le(&z64, 32).unwrap_or(total_entries);
                    cd_size = read_u64_le(&z64, 40).unwrap_or(cd_size);
                    cd_offset = read_u64_le(&z64, 48).unwrap_or(cd_offset);
                }
            }
        }
    }

    if cd_offset >= eocd_abs || cd_offset.saturating_add(cd_size) > eocd_abs {
        return Err(AppError::validation(
            "corrupted ZIP central directory offset",
        ));
    }
    if cd_size > MAX_CENTRAL_DIR_BYTES as u64 || total_entries > MAX_ZIP_ENTRIES as u64 {
        return Err(AppError::validation(
            "ZIP central directory exceeds safety limits",
        ));
    }

    reader
        .seek(SeekFrom::Start(cd_offset))
        .map_err(|err| AppError::filesystem(format!("failed seeking central directory: {err}")))?;
    let mut cd_buf = vec![0u8; cd_size as usize];
    reader
        .read_exact(&mut cd_buf)
        .map_err(|err| AppError::filesystem(format!("failed reading central directory: {err}")))?;

    let mut entries = Vec::with_capacity(total_entries as usize);
    let mut cursor = 0usize;
    for _ in 0..total_entries {
        if cd_buf.get(cursor..cursor + 4) != Some(b"PK\x01\x02") {
            return Err(AppError::validation("invalid ZIP central directory entry"));
        }
        let method = read_u16_le(&cd_buf, cursor + 10).unwrap_or(0);
        let comp32 = read_u32_le(&cd_buf, cursor + 20).unwrap_or(0) as u64;
        let uncomp32 = read_u32_le(&cd_buf, cursor + 24).unwrap_or(0) as u64;
        let name_len = read_u16_le(&cd_buf, cursor + 28).unwrap_or(0) as usize;
        let extra_len = read_u16_le(&cd_buf, cursor + 30).unwrap_or(0) as usize;
        let comment_len = read_u16_le(&cd_buf, cursor + 32).unwrap_or(0) as usize;
        let external_attrs = read_u32_le(&cd_buf, cursor + 38).unwrap_or(0);
        let local32 = read_u32_le(&cd_buf, cursor + 42).unwrap_or(0) as u64;

        // Reject Unix symlinks (S_IFLNK = 0o120000 = 0xA000) in upper 16 bits.
        if ((external_attrs >> 16) & 0xF000) == 0xA000 {
            return Err(AppError::validation(
                "ZIP symbolic link entries are rejected for security",
            ));
        }

        let name_start = cursor + 46;
        let name_end = name_start + name_len;
        let name_bytes = cd_buf
            .get(name_start..name_end)
            .ok_or_else(|| AppError::validation("truncated ZIP filename"))?;
        let name = String::from_utf8_lossy(name_bytes).to_string();
        validate_zip_entry_path(&name)?;

        let extra_end = name_end + extra_len;
        let extra = cd_buf
            .get(name_end..extra_end)
            .ok_or_else(|| AppError::validation("truncated ZIP extra field"))?;
        let (compressed_size, uncompressed_size, local_header_offset) =
            resolve_zip64_extra(extra, comp32, uncomp32, local32);

        entries.push(ZipEntry {
            name,
            compression_method: method,
            compressed_size,
            uncompressed_size,
            local_header_offset,
        });

        cursor = extra_end + comment_len;
    }

    Ok((entries, cd_offset))
}

fn resolve_zip64_extra(extra: &[u8], comp32: u64, uncomp32: u64, local32: u64) -> (u64, u64, u64) {
    let mut comp = comp32;
    let mut uncomp = uncomp32;
    let mut local = local32;
    let mut pos = 0usize;
    while pos + 4 <= extra.len() {
        let header_id = read_u16_le(extra, pos).unwrap_or(0);
        let field_size = read_u16_le(extra, pos + 2).unwrap_or(0) as usize;
        pos += 4;
        if pos + field_size > extra.len() {
            break;
        }
        if header_id == 0x0001 {
            let mut zoff = pos;
            if uncomp == u32::MAX as u64 && zoff + 8 <= pos + field_size {
                uncomp = read_u64_le(extra, zoff).unwrap_or(uncomp);
                zoff += 8;
            }
            if comp == u32::MAX as u64 && zoff + 8 <= pos + field_size {
                comp = read_u64_le(extra, zoff).unwrap_or(comp);
                zoff += 8;
            }
            if local == u32::MAX as u64 && zoff + 8 <= pos + field_size {
                local = read_u64_le(extra, zoff).unwrap_or(local);
            }
            break;
        }
        pos += field_size;
    }
    (comp, uncomp, local)
}

fn local_payload_offset<R: Read + Seek>(
    reader: &mut R,
    local_header_offset: u64,
) -> CoreResult<u64> {
    reader
        .seek(SeekFrom::Start(local_header_offset))
        .map_err(|err| AppError::filesystem(format!("failed seeking local ZIP header: {err}")))?;
    let mut hdr = [0u8; 30];
    reader
        .read_exact(&mut hdr)
        .map_err(|err| AppError::validation(format!("invalid ZIP local file header: {err}")))?;
    if &hdr[0..4] != b"PK\x03\x04" {
        return Err(AppError::validation("invalid ZIP local file header magic"));
    }
    let name_len = read_u16_le(&hdr, 26).unwrap_or(0) as u64;
    let extra_len = read_u16_le(&hdr, 28).unwrap_or(0) as u64;
    Ok(local_header_offset + 30 + name_len + extra_len)
}

fn extract_zip_entry_capped<R: Read + Seek>(
    reader: &mut R,
    entry: &ZipEntry,
    max_bytes: u64,
) -> CoreResult<Vec<u8>> {
    if entry.uncompressed_size > max_bytes {
        return Err(AppError::validation(format!(
            "ZIP entry '{}' exceeds maximum safe size ({} > {max_bytes})",
            entry.name, entry.uncompressed_size
        )));
    }
    let payload_start = local_payload_offset(reader, entry.local_header_offset)?;
    reader
        .seek(SeekFrom::Start(payload_start))
        .map_err(|err| AppError::filesystem(format!("failed seeking ZIP entry payload: {err}")))?;
    let bounded_src = reader.take(entry.compressed_size);

    match entry.compression_method {
        0 => {
            if entry.compressed_size > max_bytes {
                return Err(AppError::validation(
                    "stored ZIP entry exceeds maximum safe size",
                ));
            }
            let mut out = Vec::with_capacity(entry.compressed_size.min(64 * 1024) as usize);
            bounded_src
                .take(max_bytes + 1)
                .read_to_end(&mut out)
                .map_err(|err| {
                    AppError::validation(format!("failed reading stored ZIP entry: {err}"))
                })?;
            if out.len() as u64 > max_bytes {
                return Err(AppError::validation(
                    "ZIP entry exceeded safe uncompressed cap",
                ));
            }
            Ok(out)
        }
        8 => {
            let decoder = DeflateDecoder::new(bounded_src);
            let mut out = Vec::new();
            decoder
                .take(max_bytes + 1)
                .read_to_end(&mut out)
                .map_err(|err| {
                    AppError::validation(format!("failed inflating ZIP entry: {err}"))
                })?;
            if out.len() as u64 > max_bytes {
                return Err(AppError::validation(format!(
                    "ZIP entry '{}' exceeded decompression limit (zip bomb protection)",
                    entry.name
                )));
            }
            Ok(out)
        }
        other => Err(AppError::validation(format!(
            "unsupported ZIP compression method {other}"
        ))),
    }
}

fn extract_zip_entry_to_file_capped<R: Read + Seek>(
    reader: &mut R,
    entry: &ZipEntry,
    dest: &Path,
    entry_limit_bytes: u64,
    total_staged_bytes: &mut u64,
) -> CoreResult<u64> {
    let payload_start = local_payload_offset(reader, entry.local_header_offset)?;
    reader
        .seek(SeekFrom::Start(payload_start))
        .map_err(|err| AppError::filesystem(format!("failed seeking ZIP entry payload: {err}")))?;

    let file = File::create(dest).map_err(|err| {
        AppError::filesystem(format!(
            "failed creating staged file {}: {err}",
            dest.display()
        ))
    })?;
    let mut writer = BufWriter::new(file);
    let bounded_src = reader.take(entry.compressed_size);

    let mut written: u64 = 0;
    let mut buf = [0u8; 64 * 1024];

    match entry.compression_method {
        0 => {
            let mut stream = bounded_src;
            loop {
                let n = stream
                    .read(&mut buf)
                    .map_err(|err| AppError::validation(format!("failed reading entry: {err}")))?;
                if n == 0 {
                    break;
                }
                check_budget(
                    &mut written,
                    total_staged_bytes,
                    n as u64,
                    entry_limit_bytes,
                )?;
                writer.write_all(&buf[..n]).map_err(|err| {
                    AppError::filesystem(format!("failed writing staged payload: {err}"))
                })?;
            }
        }
        8 => {
            let mut stream = DeflateDecoder::new(bounded_src);
            loop {
                let n = stream.read(&mut buf).map_err(|err| {
                    AppError::validation(format!("failed inflating entry: {err}"))
                })?;
                if n == 0 {
                    break;
                }
                check_budget(
                    &mut written,
                    total_staged_bytes,
                    n as u64,
                    entry_limit_bytes,
                )?;
                writer.write_all(&buf[..n]).map_err(|err| {
                    AppError::filesystem(format!("failed writing staged payload: {err}"))
                })?;
            }
        }
        other => {
            return Err(AppError::validation(format!(
                "unsupported ZIP compression method {other}"
            )));
        }
    }

    writer
        .flush()
        .map_err(|err| AppError::filesystem(format!("failed flushing staged payload: {err}")))?;
    Ok(written)
}

fn check_budget(
    entry_written: &mut u64,
    total_staged_bytes: &mut u64,
    delta: u64,
    entry_limit_bytes: u64,
) -> CoreResult<()> {
    *entry_written = entry_written.saturating_add(delta);
    *total_staged_bytes = total_staged_bytes.saturating_add(delta);
    if *entry_written > entry_limit_bytes || *total_staged_bytes > MAX_TOTAL_STAGE_BYTES {
        return Err(AppError::validation(
            "bundle extraction exceeded safe decompression size limit (zip bomb protection)",
        ));
    }
    Ok(())
}

fn detect_apk_sig_block_v2_streaming<R: Read + Seek>(
    reader: &mut R,
    cd_offset: u64,
) -> CoreResult<bool> {
    if cd_offset < 24 {
        return Ok(false);
    }
    reader
        .seek(SeekFrom::Start(cd_offset - 16))
        .map_err(|err| AppError::filesystem(format!("failed seeking APK Sig Block: {err}")))?;
    let mut magic = [0u8; 16];
    reader
        .read_exact(&mut magic)
        .map_err(|err| AppError::filesystem(format!("failed reading APK Sig Block: {err}")))?;
    Ok(&magic == b"APK Sig Block 42")
}

/// Bounded read/seek slice over an uncompressed (`method == 0`) embedded `.apk` inside `.apks`/`.xapk`.
struct SubRangeReader<'a> {
    inner: &'a mut File,
    base: u64,
    len: u64,
    pos: u64,
}

impl<'a> SubRangeReader<'a> {
    fn new(inner: &'a mut File, base: u64, len: u64) -> CoreResult<Self> {
        inner.seek(SeekFrom::Start(base)).map_err(|err| {
            AppError::filesystem(format!("failed seeking embedded APK slice: {err}"))
        })?;
        Ok(Self {
            inner,
            base,
            len,
            pos: 0,
        })
    }
}

impl Read for SubRangeReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let remaining = self.len.saturating_sub(self.pos);
        if remaining == 0 {
            return Ok(0);
        }
        let max_to_read = (buf.len() as u64).min(remaining) as usize;
        self.inner.seek(SeekFrom::Start(self.base + self.pos))?;
        let n = self.inner.read(&mut buf[..max_to_read])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for SubRangeReader<'_> {
    fn seek(&mut self, style: SeekFrom) -> std::io::Result<u64> {
        let new_pos: i64 = match style {
            SeekFrom::Start(offset) => offset as i64,
            SeekFrom::End(offset) => self.len as i64 + offset,
            SeekFrom::Current(offset) => self.pos as i64 + offset,
        };
        if new_pos < 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "negative seek position",
            ));
        }
        self.pos = (new_pos as u64).min(self.len);
        Ok(self.pos)
    }
}

#[derive(Default)]
struct ParsedManifest {
    package_name: Option<String>,
    split_name: Option<String>,
    version_name: Option<String>,
    version_code: Option<u32>,
    min_sdk_version: Option<u32>,
    permissions: Vec<String>,
    has_gms_dependency_hint: bool,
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
                if let Some(pool) =
                    parse_string_pool(&bytes[cursor..cursor + chunk_size], header_size)
                {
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
                    let attr_name_idx =
                        read_u32_le(bytes, attr_cursor + 4).unwrap_or(u32::MAX) as usize;
                    let raw_val_idx =
                        read_u32_le(bytes, attr_cursor + 8).unwrap_or(u32::MAX) as usize;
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
                        ("manifest", "split") => out.split_name = str_val,
                        ("manifest", "versionName") => out.version_name = str_val,
                        ("manifest", "versionCode") => out.version_code = Some(val_data),
                        ("uses-sdk", "minSdkVersion") => out.min_sdk_version = Some(val_data),
                        ("uses-permission", "name") => {
                            if let Some(perm) = str_val {
                                if perm.starts_with("com.google.android.gms.")
                                    || perm.starts_with("com.android.vending.")
                                {
                                    out.has_gms_dependency_hint = true;
                                }
                                out.permissions.push(perm);
                            }
                        }
                        ("meta-data", "name") | ("uses-library", "name") => {
                            if let Some(val) = str_val {
                                if val.contains("com.google.android.gms")
                                    || val.contains("com.android.vending")
                                {
                                    out.has_gms_dependency_hint = true;
                                }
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

    // Also scan string pool for Google Play Billing / GMS client markers if binary tags used short indices.
    if !out.has_gms_dependency_hint
        && strings.iter().any(|s| {
            s.contains("com.google.android.gms.version")
                || s.contains("com.android.vending.BILLING")
                || s.contains("com.google.android.finsky")
        })
    {
        out.has_gms_dependency_hint = true;
    }

    let _ = BufReader::new(&b""[..]);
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
    use std::time::{SystemTime, UNIX_EPOCH};

    fn build_axml_with_split(
        package: &str,
        split_name: Option<&str>,
        version_name: &str,
        version_code: u32,
        min_sdk: u32,
    ) -> Vec<u8> {
        let mut strings = vec![
            "manifest",
            "package",
            "versionName",
            "versionCode",
            "uses-sdk",
            "minSdkVersion",
            package,
            version_name,
        ];
        let split_attr_idx = strings.len() as u32;
        strings.push("split");
        let split_val_idx = strings.len() as u32;
        if let Some(sp) = split_name {
            strings.push(sp);
        }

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
        pool_chunk.extend_from_slice(&0u32.to_le_bytes());
        pool_chunk.extend_from_slice(&(1u32 << 8).to_le_bytes());
        pool_chunk.extend_from_slice(&strings_start.to_le_bytes());
        pool_chunk.extend_from_slice(&0u32.to_le_bytes());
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
            b.extend_from_slice(&1u32.to_le_bytes());
            b.extend_from_slice(&u32::MAX.to_le_bytes());
            b.extend_from_slice(&u32::MAX.to_le_bytes());
            b.extend_from_slice(&name_idx.to_le_bytes());
            b.extend_from_slice(&0x0014u16.to_le_bytes());
            b.extend_from_slice(&20u16.to_le_bytes());
            b.extend_from_slice(&(attrs.len() as u16).to_le_bytes());
            b.extend_from_slice(&0u16.to_le_bytes());
            b.extend_from_slice(&0u16.to_le_bytes());
            b.extend_from_slice(&0u16.to_le_bytes());
            for &(aname, raw, vtype, vdata) in attrs {
                b.extend_from_slice(&u32::MAX.to_le_bytes());
                b.extend_from_slice(&aname.to_le_bytes());
                b.extend_from_slice(&raw.to_le_bytes());
                b.extend_from_slice(&8u16.to_le_bytes());
                b.push(0);
                b.push(vtype);
                b.extend_from_slice(&vdata.to_le_bytes());
            }
            b
        };

        let mut manifest_attrs = vec![
            (1, 6, 0x03, 6),
            (2, 7, 0x03, 7),
            (3, u32::MAX, 0x10, version_code),
        ];
        if split_name.is_some() {
            manifest_attrs.push((split_attr_idx, split_val_idx, 0x03, split_val_idx));
        }

        let elem_manifest = start_elem(0, &manifest_attrs);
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
            out.extend_from_slice(&0u16.to_le_bytes());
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

    fn temp_dir_for_test(prefix: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{prefix}_{nonce}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn inspects_valid_apk_and_detects_abi_mismatch() {
        let dir = temp_dir_for_test("ff_apk_test");
        let apk_path = dir.join("sample.apk");

        let axml = build_axml_with_split("com.example.game", None, "2.1.0", 42, 24);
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
        assert!(report.requires_arm_translation);
        assert!(report.arm64_supported);
        assert!(!report.x86_64_supported);
        assert_eq!(
            report.recommended_runtime_id.as_deref(),
            Some("ff-aosp-arm64-tcg")
        );
        assert!(report
            .compatibility_explanation
            .contains("incompatible with pure x86_64 WHPX runtime"));
        assert!(report.requires_user_confirmation);
        assert_eq!(report.supported_abis, vec!["arm64-v8a".to_string()]);
        assert_eq!(
            report.compatibility,
            CompatibilityAssessment::IncompatibleArchitecture
        );

        // Verify a dual-ABI APK reports native x86_64 readiness on ff-aosp-x86_64
        let dual_apk = dir.join("dual.apk");
        let dual_zip = build_stored_zip(&[
            ("AndroidManifest.xml", &axml),
            ("lib/arm64-v8a/libgame.so", b"ELF"),
            ("lib/x86_64/libgame.so", b"ELF"),
            ("META-INF/CERT.RSA", b"SIG"),
        ]);
        File::create(&dual_apk)
            .unwrap()
            .write_all(&dual_zip)
            .unwrap();
        let dual_report = inspect_apk(&dual_apk, 34, "x86_64").expect("dual APK inspects");
        assert!(dual_report.arm64_supported);
        assert!(dual_report.x86_64_supported);
        assert!(!dual_report.requires_arm_translation);
        assert_eq!(
            dual_report.recommended_runtime_id.as_deref(),
            Some("ff-aosp-x86_64")
        );
        assert_eq!(
            dual_report.compatibility,
            CompatibilityAssessment::Compatible
        );

        // Verify pure Java/Kotlin (no native .so) APK with GMS hint reports limitations accurately
        let gms_apk = dir.join("gms_noarch.apk");
        let gms_axml = build_axml_with_split(
            "com.example.gms",
            None,
            "1.0+com.android.vending.BILLING",
            1,
            24,
        );
        let gms_zip = build_stored_zip(&[
            ("AndroidManifest.xml", &gms_axml),
            ("classes.dex", b"dex"),
            ("META-INF/CERT.RSA", b"SIG"),
        ]);
        File::create(&gms_apk).unwrap().write_all(&gms_zip).unwrap();
        let gms_report = inspect_apk(&gms_apk, 34, "x86_64").expect("gms APK inspects");
        assert!(gms_report.has_gms_dependency_hint);
        assert_eq!(
            gms_report.compatibility,
            CompatibilityAssessment::CompatibleWithLimitations
        );
        assert_eq!(
            gms_report.recommended_runtime_id.as_deref(),
            Some("ff-aosp-x86_64")
        );
        assert!(gms_report
            .compatibility_explanation
            .contains("Google Play Services"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn inspects_and_stages_valid_apks_and_xapk_split_bundles() {
        let dir = temp_dir_for_test("ff_split_bundle_test");
        let base_axml = build_axml_with_split("com.example.splitapp", None, "3.0.0", 300, 24);
        let split_x86_axml = build_axml_with_split(
            "com.example.splitapp",
            Some("config.x86_64"),
            "3.0.0",
            300,
            24,
        );
        let split_arm_axml = build_axml_with_split(
            "com.example.splitapp",
            Some("config.arm64_v8a"),
            "3.0.0",
            300,
            24,
        );

        let base_apk = build_stored_zip(&[
            ("AndroidManifest.xml", &base_axml),
            ("META-INF/CERT.RSA", b"SIG"),
        ]);
        let x86_apk = build_stored_zip(&[
            ("AndroidManifest.xml", &split_x86_axml),
            ("lib/x86_64/libcore.so", b"ELF64"),
            ("META-INF/CERT.RSA", b"SIG"),
        ]);
        let arm_apk = build_stored_zip(&[
            ("AndroidManifest.xml", &split_arm_axml),
            ("lib/arm64-v8a/libcore.so", b"ARM64"),
            ("META-INF/CERT.RSA", b"SIG"),
        ]);

        // 1. Inspect + stage APKS filtering out foreign ARM64 split automatically
        let apks_path = dir.join("multi.apks");
        let apks_zip = build_stored_zip(&[
            ("base.apk", &base_apk),
            ("split_x86_64.apk", &x86_apk),
            ("split_arm64_v8a.apk", &arm_apk),
        ]);
        File::create(&apks_path)
            .unwrap()
            .write_all(&apks_zip)
            .unwrap();

        let staged = stage_package_bundle_for_install(&apks_path, 34, &["x86_64"])
            .expect("APKS bundle stages cleanly");
        assert_eq!(staged.report.format, PackageFormat::SplitApksBundle);
        assert_eq!(
            staged.report.compatibility,
            CompatibilityAssessment::Compatible
        );
        assert_eq!(staged.report.split_apk_names.len(), 3);
        assert_eq!(staged.apk_paths.len(), 2); // base.apk + split_x86_64.apk only

        let staged_root = staged._temp_dir.as_ref().unwrap().path().to_path_buf();
        assert!(staged.apk_paths.iter().all(|p| p.is_file()));
        drop(staged);
        assert!(!staged_root.exists(), "ScopedTempDir must delete on drop");

        // 2. Inspect + stage XAPK with validated OBB expansion
        let xapk_path = dir.join("game.xapk");
        let xapk_mf = serde_json::json!({
            "xapk_version": 2,
            "package_name": "com.example.splitapp",
            "version_code": 300,
            "version_name": "3.0.0",
            "min_sdk_version": "24",
            "split_apks": [
                { "file": "com.example.splitapp.apk", "id": "base" },
                { "file": "config.x86_64.apk", "id": "config.x86_64" }
            ],
            "expansions": [
                {
                    "file": "Android/obb/com.example.splitapp/main.300.com.example.splitapp.obb",
                    "install_location": "EXTERNAL_STORAGE",
                    "install_path": "Android/obb/com.example.splitapp/main.300.com.example.splitapp.obb"
                }
            ]
        });
        let xapk_zip = build_stored_zip(&[
            ("manifest.json", xapk_mf.to_string().as_bytes()),
            ("com.example.splitapp.apk", &base_apk),
            ("config.x86_64.apk", &x86_apk),
            (
                "Android/obb/com.example.splitapp/main.300.com.example.splitapp.obb",
                b"OBB_ASSET_DATA",
            ),
        ]);
        File::create(&xapk_path)
            .unwrap()
            .write_all(&xapk_zip)
            .unwrap();

        let staged_xapk = stage_package_bundle_for_install(&xapk_path, 34, &["x86_64"])
            .expect("XAPK bundle stages cleanly");
        assert_eq!(staged_xapk.report.format, PackageFormat::XapkBundle);
        assert_eq!(staged_xapk.report.obb_expansions.len(), 1);
        assert_eq!(staged_xapk.obb_files.len(), 1);
        assert_eq!(
            staged_xapk.obb_files[0].guest_rel_path,
            "Android/obb/com.example.splitapp/main.300.com.example.splitapp.obb"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_xapk_path_traversal_and_inconsistent_splits() {
        let dir = temp_dir_for_test("ff_xapk_sec_test");
        let base_axml = build_axml_with_split("com.example.good", None, "1.0", 1, 21);
        let base_apk = build_stored_zip(&[
            ("AndroidManifest.xml", &base_axml),
            ("META-INF/CERT.RSA", b"SIG"),
        ]);

        // Traversal attempt inside XAPK install_path
        let bad_xapk = dir.join("evil.xapk");
        let evil_mf = serde_json::json!({
            "xapk_version": 2,
            "package_name": "com.example.good",
            "split_apks": [{ "file": "base.apk", "id": "base" }],
            "expansions": [{
                "file": "payload.obb",
                "install_location": "EXTERNAL_STORAGE",
                "install_path": "Android/obb/com.example.good/../../system/evil.obb"
            }]
        });
        let evil_zip = build_stored_zip(&[
            ("manifest.json", evil_mf.to_string().as_bytes()),
            ("base.apk", &base_apk),
            ("payload.obb", b"BAD"),
        ]);
        File::create(&bad_xapk)
            .unwrap()
            .write_all(&evil_zip)
            .unwrap();
        let err = inspect_apk(&bad_xapk, 34, "x86_64").expect_err("must reject traversal");
        assert!(err.to_string().contains(".."));

        // Inconsistent split package identifiers inside .apks
        let other_axml =
            build_axml_with_split("com.example.rogue", Some("config.x86_64"), "1.0", 1, 21);
        let other_apk = build_stored_zip(&[
            ("AndroidManifest.xml", &other_axml),
            ("META-INF/CERT.RSA", b"SIG"),
        ]);
        let bad_apks = dir.join("mismatch.apks");
        let mismatch_zip = build_stored_zip(&[("base.apk", &base_apk), ("rogue.apk", &other_apk)]);
        File::create(&bad_apks)
            .unwrap()
            .write_all(&mismatch_zip)
            .unwrap();
        let err2 =
            inspect_apk(&bad_apks, 34, "x86_64").expect_err("must reject mixed package names");
        assert!(err2
            .to_string()
            .contains("inconsistent package identifiers"));

        // Unsupported minSdkVersion classification
        let high_sdk_axml = build_axml_with_split("com.example.future", None, "9.0", 900, 99);
        let high_sdk_apk = dir.join("future.apk");
        let high_sdk_zip = build_stored_zip(&[
            ("AndroidManifest.xml", &high_sdk_axml),
            ("META-INF/CERT.RSA", b"SIG"),
        ]);
        File::create(&high_sdk_apk)
            .unwrap()
            .write_all(&high_sdk_zip)
            .unwrap();
        let future_report = inspect_apk(&high_sdk_apk, 34, "x86_64").expect("future APK inspects");
        assert_eq!(
            future_report.compatibility,
            CompatibilityAssessment::UnsupportedAndroidVersion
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
        assert_eq!(
            report.package_name.as_deref(),
            Some("com.fflauncher.poctest")
        );
        assert_eq!(report.version_name.as_deref(), Some("1.0.0"));
        assert_eq!(report.version_code, Some(1));
        assert_eq!(report.min_sdk_version, Some(24));
        assert!(report.has_v1_signature);
        assert_eq!(report.compatibility, CompatibilityAssessment::Compatible);
    }
}

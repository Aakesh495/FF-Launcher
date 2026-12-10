use std::path::Path;

use ff_core::{AppError, CoreResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistributionSource {
    AuthorizedPublisher,
    AuthorizedPublisherPending,
    FreewareVerified,
    OpenSourceMit,
    OpenSourceGpl,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreEntry {
    pub id: String,
    pub package_name: String,
    pub title: String,
    pub publisher: String,
    pub category: String,
    pub distribution_source: DistributionSource,
    pub version: String,
    pub size_bytes: Option<u64>,
    pub min_android_api: u32,
    pub supported_abis: Vec<String>,
    pub featured: bool,
    pub popular: bool,
    pub recently_added: bool,
    pub download_url: Option<String>,
    pub sha256: Option<String>,
    pub compatibility_note: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreCatalogue {
    pub catalogue_version: String,
    pub policy_note: String,
    pub entries: Vec<StoreEntry>,
}

impl StoreCatalogue {
    pub fn load_dev_catalogue() -> CoreResult<Self> {
        let raw = include_str!("../../../services/catalogue-api/dev-catalogue.json");
        Self::from_json_str(raw)
    }

    pub fn load_from_file(path: &Path) -> CoreResult<Self> {
        let raw = std::fs::read_to_string(path).map_err(|err| {
            AppError::filesystem(format!("failed to read catalogue {}: {err}", path.display()))
        })?;
        Self::from_json_str(&raw)
    }

    pub fn from_json_str(raw: &str) -> CoreResult<Self> {
        let parsed: Self = serde_json::from_str(raw)
            .map_err(|err| AppError::validation(format!("invalid catalogue JSON: {err}")))?;
        for entry in &parsed.entries {
            if entry.id.trim().is_empty() || entry.package_name.trim().is_empty() {
                return Err(AppError::validation("store entry missing id or packageName"));
            }
            if let Some(url) = &entry.download_url {
                if !url.starts_with("https://") {
                    return Err(AppError::validation(format!(
                        "store downloadUrl must use HTTPS: {}",
                        entry.id
                    )));
                }
            }
        }
        Ok(parsed)
    }

    pub fn search(&self, query: &str, category: Option<&str>) -> Vec<&StoreEntry> {
        let q = query.trim().to_ascii_lowercase();
        let cat = category
            .map(|c| c.trim().to_ascii_lowercase())
            .filter(|c| !c.is_empty() && c != "all");

        self.entries
            .iter()
            .filter(|entry| {
                let matches_cat = cat
                    .as_ref()
                    .map(|c| entry.category.to_ascii_lowercase() == *c)
                    .unwrap_or(true);
                let matches_query = q.is_empty()
                    || entry.title.to_ascii_lowercase().contains(&q)
                    || entry.package_name.to_ascii_lowercase().contains(&q)
                    || entry.publisher.to_ascii_lowercase().contains(&q);
                matches_cat && matches_query
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_dev_catalogue_and_filters_by_query_and_category() {
        let cat = StoreCatalogue::load_dev_catalogue().expect("dev catalogue loads");
        assert!(cat.entries.len() >= 3);

        let ff = cat.search("free fire", None);
        assert_eq!(ff.len(), 1);
        assert_eq!(ff[0].package_name, "com.dts.freefireth");

        let oss = cat.search("", Some("Open Source"));
        assert_eq!(oss.len(), 2);
    }

    #[test]
    fn rejects_non_https_download_url() {
        let raw = r#"{
          "catalogueVersion": "1",
          "policyNote": "test",
          "entries": [{
            "id": "x",
            "packageName": "org.example.app",
            "title": "Insecure",
            "publisher": "Test",
            "category": "Open Source",
            "distributionSource": "open_source_mit",
            "version": "1.0",
            "sizeBytes": 100,
            "minAndroidApi": 24,
            "supportedAbis": ["x86_64"],
            "featured": false,
            "popular": false,
            "recentlyAdded": false,
            "downloadUrl": "http://insecure.example.com/app.apk",
            "sha256": null,
            "compatibilityNote": "test",
            "description": "test"
          }]
        }"#;
        assert!(StoreCatalogue::from_json_str(raw).is_err());
    }
}

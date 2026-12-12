use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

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
    #[serde(default)]
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub artwork_accent: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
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

#[derive(Debug, Clone, Default)]
pub struct StorePageQuery {
    pub query: String,
    pub category: Option<String>,
    pub featured_only: bool,
    pub page: usize,
    pub page_size: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorePageResult {
    pub catalogue_version: String,
    pub policy_note: String,
    pub entries: Vec<StoreEntry>,
    pub categories: Vec<String>,
    pub page: usize,
    pub page_size: usize,
    pub total_entries: usize,
    pub total_pages: usize,
    pub cache_hit: bool,
}

impl StoreCatalogue {
    pub fn load_dev_catalogue() -> CoreResult<Self> {
        let raw = include_str!("../../../services/catalogue-api/dev-catalogue.json");
        Self::from_json_str(raw)
    }

    pub fn load_from_file(path: &Path) -> CoreResult<Self> {
        let raw = std::fs::read_to_string(path).map_err(|err| {
            AppError::filesystem(format!(
                "failed to read catalogue {}: {err}",
                path.display()
            ))
        })?;
        Self::from_json_str(&raw)
    }

    pub fn from_json_str(raw: &str) -> CoreResult<Self> {
        let parsed: Self = serde_json::from_str(raw)
            .map_err(|err| AppError::validation(format!("invalid catalogue JSON: {err}")))?;
        for entry in &parsed.entries {
            if entry.id.trim().is_empty() || entry.package_name.trim().is_empty() {
                return Err(AppError::validation(
                    "store entry missing id or packageName",
                ));
            }
            if let Some(url) = &entry.download_url {
                if !url.starts_with("https://") && !url.starts_with("http://127.0.0.1") {
                    return Err(AppError::validation(format!(
                        "store downloadUrl must use HTTPS: {}",
                        entry.id
                    )));
                }
            }
            if let Some(art) = &entry.artwork_url {
                if !art.starts_with("https://") {
                    return Err(AppError::validation(format!(
                        "store artworkUrl must use HTTPS: {}",
                        entry.id
                    )));
                }
            }
        }
        Ok(parsed)
    }

    pub fn find_by_id(&self, id: &str) -> Option<&StoreEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn categories(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for entry in &self.entries {
            if !entry.category.trim().is_empty() {
                set.insert(entry.category.clone());
            }
        }
        let mut out = vec!["All".to_string()];
        out.extend(set);
        out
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
                    || entry.publisher.to_ascii_lowercase().contains(&q)
                    || entry
                        .tags
                        .iter()
                        .any(|t| t.to_ascii_lowercase().contains(&q));
                matches_cat && matches_query
            })
            .collect()
    }

    pub fn query_page(&self, params: &StorePageQuery, cache_hit: bool) -> StorePageResult {
        let page_size = params.page_size.clamp(1, 50);
        let matches: Vec<StoreEntry> = self
            .search(&params.query, params.category.as_deref())
            .into_iter()
            .filter(|entry| !params.featured_only || entry.featured)
            .cloned()
            .collect();
        let total_entries = matches.len();
        let total_pages = total_entries.max(1).div_ceil(page_size);
        let page = params.page.clamp(1, total_pages);
        let start = (page - 1) * page_size;
        let paged = matches.into_iter().skip(start).take(page_size).collect();

        StorePageResult {
            catalogue_version: self.catalogue_version.clone(),
            policy_note: self.policy_note.clone(),
            entries: paged,
            categories: self.categories(),
            page,
            page_size,
            total_entries,
            total_pages,
            cache_hit,
        }
    }
}

struct CachedCatalogueEntry {
    catalogue: StoreCatalogue,
    loaded_at: Instant,
}

/// TTL in-memory + disk cache so Store search, filtering, and pagination stay
/// instant without repetitive JSON parsing or coupling to app updates.
pub struct StoreCatalogueCache {
    inner: Mutex<Option<CachedCatalogueEntry>>,
    disk_cache_path: PathBuf,
    ttl: Duration,
}

impl StoreCatalogueCache {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            inner: Mutex::new(None),
            disk_cache_path: data_dir.join("store-catalogue-cache.json"),
            ttl: Duration::from_secs(300),
        }
    }

    pub fn load_cached(&self) -> CoreResult<(StoreCatalogue, bool)> {
        let mut guard = self.inner.lock().map_err(|_| AppError::Internal {
            message: "store cache lock poisoned".to_string(),
        })?;

        if let Some(entry) = guard.as_ref() {
            if entry.loaded_at.elapsed() < self.ttl {
                return Ok((entry.catalogue.clone(), true));
            }
        }

        // Prefer local override if newer, else bundled validated dev catalogue.
        let loaded = if self.disk_cache_path.is_file() {
            StoreCatalogue::load_from_file(&self.disk_cache_path)
                .or_else(|_| StoreCatalogue::load_dev_catalogue())?
        } else {
            let dev = StoreCatalogue::load_dev_catalogue()?;
            if let Ok(serialized) = serde_json::to_string_pretty(&dev) {
                let _ = std::fs::write(&self.disk_cache_path, serialized);
            }
            dev
        };

        // Ensure bundled newer catalogue version upgrades disk cache automatically.
        let dev = StoreCatalogue::load_dev_catalogue()?;
        let effective = if loaded.catalogue_version != dev.catalogue_version {
            if let Ok(serialized) = serde_json::to_string_pretty(&dev) {
                let _ = std::fs::write(&self.disk_cache_path, serialized);
            }
            dev
        } else {
            loaded
        };

        *guard = Some(CachedCatalogueEntry {
            catalogue: effective.clone(),
            loaded_at: Instant::now(),
        });
        Ok((effective, false))
    }

    pub fn refresh_from_catalogue(&self, catalogue: StoreCatalogue) -> CoreResult<()> {
        if let Ok(serialized) = serde_json::to_string_pretty(&catalogue) {
            std::fs::write(&self.disk_cache_path, serialized).map_err(|err| {
                AppError::filesystem(format!("failed writing store cache: {err}"))
            })?;
        }
        let mut guard = self.inner.lock().map_err(|_| AppError::Internal {
            message: "store cache lock poisoned".to_string(),
        })?;
        *guard = Some(CachedCatalogueEntry {
            catalogue,
            loaded_at: Instant::now(),
        });
        Ok(())
    }

    pub fn query_page(&self, params: &StorePageQuery) -> CoreResult<StorePageResult> {
        let (cat, cache_hit) = self.load_cached()?;
        Ok(cat.query_page(params, cache_hit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn loads_dev_catalogue_and_filters_by_query_and_category() {
        let cat = StoreCatalogue::load_dev_catalogue().expect("dev catalogue loads");
        assert!(cat.entries.len() >= 4);

        let ff = cat.search("free fire", None);
        assert_eq!(ff.len(), 2);
        assert!(ff.iter().any(|e| e.package_name == "com.dts.freefireth"));

        let oss = cat.search("", Some("Open Source"));
        assert_eq!(oss.len(), 2);
    }

    #[test]
    fn paginates_and_caches_catalogue_hits() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ff_store_cache_{nonce}"));
        std::fs::create_dir_all(&dir).unwrap();

        let cache = StoreCatalogueCache::new(&dir);
        let p1 = cache
            .query_page(&StorePageQuery {
                query: String::new(),
                category: None,
                featured_only: false,
                page: 1,
                page_size: 2,
            })
            .expect("page 1 loads");
        assert!(!p1.cache_hit);
        assert_eq!(p1.entries.len(), 2);
        assert!(p1.total_pages >= 2);

        let p2 = cache
            .query_page(&StorePageQuery {
                query: String::new(),
                category: None,
                featured_only: false,
                page: 2,
                page_size: 2,
            })
            .expect("page 2 uses cache");
        assert!(p2.cache_hit);
        assert!(!p2.entries.is_empty());
        assert_ne!(p1.entries[0].id, p2.entries[0].id);

        let _ = std::fs::remove_dir_all(&dir);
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

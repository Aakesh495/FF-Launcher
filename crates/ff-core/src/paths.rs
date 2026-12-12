use std::fs;
use std::path::PathBuf;

use crate::error::{AppError, CoreResult};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub runtimes_dir: PathBuf,
    pub downloads_dir: PathBuf,
}

impl AppPaths {
    /// Resolves and creates safe local application directories under the user's
    /// local app data directory without requiring administrator privileges.
    pub fn resolve_and_create() -> CoreResult<Self> {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .ok_or_else(|| {
                AppError::filesystem("unable to resolve local application data directory")
            })?;

        let root = base.join("FFLauncher");
        let paths = Self {
            data_dir: root.join("data"),
            logs_dir: root.join("logs"),
            runtimes_dir: root.join("runtimes"),
            downloads_dir: root.join("downloads"),
        };

        for dir in [
            &paths.data_dir,
            &paths.logs_dir,
            &paths.runtimes_dir,
            &paths.downloads_dir,
        ] {
            fs::create_dir_all(dir).map_err(|err| {
                AppError::filesystem(format!(
                    "failed to create directory {}: {err}",
                    dir.display()
                ))
            })?;
        }

        Ok(paths)
    }
}

use std::path::{Component, Path, PathBuf};

use crate::error::{AppError, CoreResult};

/// Validates a relative identifier or filename so it cannot escape a base directory.
pub fn validate_safe_segment(segment: &str) -> CoreResult<&str> {
    if segment.is_empty() || segment.len() > 128 {
        return Err(AppError::validation(
            "identifier must be between 1 and 128 characters",
        ));
    }

    if segment == "." || segment == ".." || segment.contains(['/', '\\', '\0', ':']) {
        return Err(AppError::validation(
            "identifier contains disallowed path characters",
        ));
    }

    Ok(segment)
}

/// Joins a relative path onto `base_dir` while rejecting any `..`, root, or prefix components.
pub fn safe_join(base_dir: &Path, relative: &Path) -> CoreResult<PathBuf> {
    let mut joined = base_dir.to_path_buf();
    for component in relative.components() {
        match component {
            Component::Normal(part) => joined.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::validation(
                    "relative path escapes target base directory",
                ));
            }
        }
    }
    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_segments() {
        assert!(validate_safe_segment("..").is_err());
        assert!(validate_safe_segment("a/b").is_err());
        assert!(validate_safe_segment(r"a\b").is_err());
        assert!(validate_safe_segment("C:evil").is_err());
        assert!(validate_safe_segment("valid-id_01").is_ok());
    }

    #[test]
    fn safe_join_blocks_parent_dir() {
        let base = Path::new("D:/sandbox/base");
        assert!(safe_join(base, Path::new("../secret")).is_err());
        assert_eq!(
            safe_join(base, Path::new("games/freefire.apk")).unwrap(),
            PathBuf::from("D:/sandbox/base/games/freefire.apk")
        );
    }
}

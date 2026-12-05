use std::path::Path;

use serde::Serialize;

use crate::error::{RelgetError, Result};

/// File count and total size for a cache directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CacheReport {
    pub files: usize,
    pub bytes: u64,
}

/// Count regular files directly inside `directory` and sum their sizes.
pub fn inspect(directory: &Path) -> Result<CacheReport> {
    let mut report = CacheReport { files: 0, bytes: 0 };

    if !directory.is_dir() {
        return Ok(report);
    }

    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let metadata = std::fs::symlink_metadata(entry.path())?;
        if metadata.file_type().is_file() {
            report.files += 1;
            report.bytes += metadata.len();
        }
    }

    Ok(report)
}

/// Delete regular files directly inside `directory`, skipping symlinks and
/// subdirectories. Never recurses and never touches the RPM database.
pub fn clean(directory: &Path) -> Result<CacheReport> {
    let mut report = CacheReport { files: 0, bytes: 0 };

    if !directory.is_dir() {
        return Ok(report);
    }

    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = std::fs::symlink_metadata(&path)?;

        if !metadata.file_type().is_file() {
            continue;
        }

        let size = metadata.len();
        std::fs::remove_file(&path).map_err(|error| {
            RelgetError::State(format!("cannot remove {}: {error}", path.display()))
        })?;
        report.files += 1;
        report.bytes += size;
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn inspect_counts_only_direct_regular_files() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path();
        std::fs::write(directory.join("a.rpm"), b"abc").unwrap();
        std::fs::write(directory.join("b.rpm.part"), b"de").unwrap();
        std::fs::create_dir(directory.join("nested")).unwrap();
        std::fs::write(directory.join("nested").join("c.rpm"), b"ignored").unwrap();
        symlink(directory.join("a.rpm"), directory.join("link.rpm")).unwrap();

        let report = inspect(directory).unwrap();

        assert_eq!(report, CacheReport { files: 2, bytes: 5 });
    }

    #[test]
    fn clean_removes_files_but_leaves_symlinks_and_subdirectories() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path();
        std::fs::write(directory.join("a.rpm"), b"abc").unwrap();
        std::fs::write(directory.join("b.rpm.part"), b"de").unwrap();
        std::fs::create_dir(directory.join("nested")).unwrap();
        symlink(directory.join("a.rpm"), directory.join("link.rpm")).unwrap();

        let report = clean(directory).unwrap();

        assert_eq!(report, CacheReport { files: 2, bytes: 5 });
        assert!(!directory.join("a.rpm").exists());
        assert!(!directory.join("b.rpm.part").exists());
        assert!(directory.join("nested").is_dir());
        assert!(std::fs::symlink_metadata(directory.join("link.rpm")).is_ok());
        assert!(inspect(directory).unwrap().files == 0);
    }

    #[test]
    fn missing_directory_is_an_empty_cache() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("does-not-exist");

        assert_eq!(
            inspect(&missing).unwrap(),
            CacheReport { files: 0, bytes: 0 }
        );
        assert_eq!(clean(&missing).unwrap(), CacheReport { files: 0, bytes: 0 });
    }
}

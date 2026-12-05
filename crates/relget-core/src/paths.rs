use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::error::{RelgetError, Result};

const APP_NAME: &str = "relget";

/// XDG-backed locations used by relget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    data_dir: PathBuf,
    config_dir: PathBuf,
    cache_dir: PathBuf,
}

impl Paths {
    /// Resolve the standard user directories (`$XDG_DATA_HOME/relget`, ...).
    pub fn resolve() -> Result<Self> {
        let dirs = ProjectDirs::from("", "", APP_NAME)
            .ok_or_else(|| RelgetError::State("could not determine XDG base directories".into()))?;
        Ok(Self::new(
            dirs.data_dir(),
            dirs.config_dir(),
            dirs.cache_dir(),
        ))
    }

    /// Build a set of paths from explicit roots; useful for tests.
    pub fn new(
        data_dir: impl Into<PathBuf>,
        config_dir: impl Into<PathBuf>,
        cache_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            data_dir: data_dir.into(),
            config_dir: config_dir.into(),
            cache_dir: cache_dir.into(),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    /// Create the directories relget writes to.
    pub fn ensure(&self) -> Result<()> {
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::create_dir_all(&self.config_dir)?;
        std::fs::create_dir_all(self.rpm_cache_dir())?;
        Ok(())
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("relget.db")
    }

    pub fn lock_path(&self) -> PathBuf {
        self.data_dir.join("relget.lock")
    }

    pub fn rpm_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("rpms")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_paths_live_under_the_data_and_cache_roots() {
        let paths = Paths::new(
            "/tmp/relget-data",
            "/tmp/relget-config",
            "/tmp/relget-cache",
        );
        assert_eq!(paths.db_path(), PathBuf::from("/tmp/relget-data/relget.db"));
        assert_eq!(
            paths.lock_path(),
            PathBuf::from("/tmp/relget-data/relget.lock")
        );
        assert_eq!(
            paths.rpm_cache_dir(),
            PathBuf::from("/tmp/relget-cache/rpms")
        );
    }

    #[test]
    fn ensure_creates_directories() {
        let temp = tempfile::tempdir().unwrap();
        let paths = Paths::new(
            temp.path().join("data"),
            temp.path().join("config"),
            temp.path().join("cache"),
        );

        paths.ensure().unwrap();

        assert!(paths.data_dir().is_dir());
        assert!(paths.config_dir().is_dir());
        assert!(paths.rpm_cache_dir().is_dir());
    }
}

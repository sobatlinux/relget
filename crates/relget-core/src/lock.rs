use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use fs2::FileExt;

use crate::error::{RelgetError, Result};

/// An advisory exclusive lock held while mutating local state.
///
/// The lock is released when this value is dropped.
#[derive(Debug)]
pub struct StateLock {
    file: File,
    path: PathBuf,
}

impl StateLock {
    /// Acquire the lock, waiting for a competing process to release it.
    pub fn acquire(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let file = open_lock_file(path)?;
        FileExt::lock_exclusive(&file).map_err(|error| lock_error(path, error))?;
        Ok(Self {
            file,
            path: path.to_path_buf(),
        })
    }

    /// Try to acquire the lock without waiting.
    ///
    /// Returns `Ok(None)` when another process already holds it.
    pub fn try_acquire(path: impl AsRef<Path>) -> Result<Option<Self>> {
        let path = path.as_ref();
        let file = open_lock_file(path)?;
        match FileExt::try_lock_exclusive(&file) {
            Ok(()) => Ok(Some(Self {
                file,
                path: path.to_path_buf(),
            })),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
            Err(error) => Err(lock_error(path, error)),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for StateLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.file);
    }
}

fn open_lock_file(path: &Path) -> Result<File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    Ok(OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(path)?)
}

fn lock_error(path: &Path, error: std::io::Error) -> RelgetError {
    RelgetError::State(format!("cannot lock {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_lock_is_refused_while_first_is_held() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("relget.lock");

        let first = StateLock::acquire(&path).unwrap();
        assert_eq!(first.path(), path);

        assert!(StateLock::try_acquire(&path).unwrap().is_none());

        drop(first);
        assert!(StateLock::try_acquire(&path).unwrap().is_some());
    }

    #[test]
    fn acquiring_creates_the_parent_directory() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("nested").join("relget.lock");

        let lock = StateLock::acquire(&path).unwrap();
        assert!(path.exists());
        drop(lock);
    }
}

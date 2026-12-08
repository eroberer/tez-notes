//! One Tez at a time per database. Two windows writing the same file would
//! overwrite each other's changes, so the app holds a lock on `tez.lock`
//! next to `tez.db` until it quits. The OS drops the lock when the process
//! ends, even after a crash, so a stale file never blocks a start.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use crate::{Error, Result};

pub const LOCK_FILE: &str = "tez.lock";

#[derive(Debug)]
pub struct DataLock {
    file: File,
    path: PathBuf,
}

impl DataLock {
    /// Lock the folder of `db_file`. `Error::AlreadyOpen` if another Tez
    /// holds it.
    pub fn acquire(db_file: &Path) -> Result<Self> {
        let path = db_file.with_file_name(LOCK_FILE);
        let file = OpenOptions::new().create(true).truncate(false).write(true).open(&path)?;
        match file.try_lock() {
            Ok(()) => Ok(Self { file, path }),
            Err(TryLockError::WouldBlock) => Err(Error::AlreadyOpen),
            Err(TryLockError::Error(e)) => Err(e.into()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Unlock and delete the file (the database moved to another folder).
    pub fn remove(self) {
        let Self { file, path } = self;
        drop(file);
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_lock_on_the_same_folder_fails() {
        let root = std::env::temp_dir().join(format!("tez-lock-{}", std::process::id()));
        let (a, b) = (root.join("a"), root.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();

        let first = DataLock::acquire(&a.join("tez.db")).unwrap();
        assert!(matches!(DataLock::acquire(&a.join("tez.db")), Err(Error::AlreadyOpen)));
        // Another data folder is not blocked.
        let other = DataLock::acquire(&b.join("tez.db")).unwrap();
        // Released when dropped; the file may stay.
        drop(first);
        let again = DataLock::acquire(&a.join("tez.db")).unwrap();
        assert!(a.join(LOCK_FILE).exists());
        again.remove();
        assert!(!a.join(LOCK_FILE).exists());
        drop(other);
        let _ = std::fs::remove_dir_all(&root);
    }
}

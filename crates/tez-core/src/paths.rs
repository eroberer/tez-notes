//! Where Tez keeps its files.
//!
//! Default layout, inside the user's Documents folder:
//!
//! ```text
//! Documents/tez/notes/tez.db      database
//! Documents/tez/attachments/      copies of attached files
//! Documents/tez/backups/          daily zip backups
//! ```
//!
//! `dirs::document_dir()` asks the OS for the real Documents location (on
//! Windows the Known Folder API), so redirected folders are handled.

use std::path::{Path, PathBuf};

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDirs {
    pub db_file: PathBuf,
    pub attachments: PathBuf,
    pub backups: PathBuf,
}

impl DataDirs {
    /// The default layout under `Documents/tez`.
    pub fn default_location() -> Result<Self> {
        let docs = dirs::document_dir().ok_or(Error::NoDocumentsDir)?;
        Ok(Self::under(&docs.join("tez")))
    }

    /// The same layout under any root folder (used by tests and settings).
    pub fn under(root: &Path) -> Self {
        Self {
            db_file: root.join("notes").join("tez.db"),
            attachments: root.join("attachments"),
            backups: root.join("backups"),
        }
    }

    pub fn create_all(&self) -> Result<()> {
        if let Some(parent) = self.db_file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::create_dir_all(&self.attachments)?;
        std::fs::create_dir_all(&self.backups)?;
        Ok(())
    }

    /// True if the database sits in a folder that a sync client (OneDrive,
    /// iCloud, Dropbox, Google Drive) is likely to sync. A live SQLite file in
    /// such a folder can get locked or duplicated, so the UI warns about it.
    pub fn db_in_synced_folder(&self) -> bool {
        let p = self.db_file.to_string_lossy().to_lowercase();
        ["onedrive", "icloud", "mobile documents", "dropbox", "google drive", "googledrive"]
            .iter()
            .any(|needle| p.contains(needle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_and_sync_detection() {
        let d = DataDirs::under(Path::new("C:/Users/ahmet/OneDrive - Firma/Documents/tez"));
        assert!(d.db_file.ends_with("notes/tez.db"));
        assert!(d.db_in_synced_folder());
        assert!(!DataDirs::under(Path::new("C:/Users/ahmet/Documents/tez")).db_in_synced_folder());
    }
}

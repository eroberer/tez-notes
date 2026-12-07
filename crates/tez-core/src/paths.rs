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

    /// Override paths from a `locations.txt` file (`db=`, `attachments=`,
    /// `backups=` lines). A missing file or unknown lines change nothing.
    pub fn apply_locations(&mut self, file: &Path) {
        let Ok(text) = std::fs::read_to_string(file) else { return };
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            let path = PathBuf::from(value);
            match key.trim() {
                "db" => self.db_file = path,
                "attachments" => self.attachments = path,
                "backups" => self.backups = path,
                _ => {}
            }
        }
    }

    /// Remember these locations for the next start.
    pub fn save_locations(&self, file: &Path) -> Result<()> {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = format!(
            "db={}\nattachments={}\nbackups={}\n",
            self.db_file.display(),
            self.attachments.display(),
            self.backups.display()
        );
        std::fs::write(file, text)?;
        Ok(())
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

/// Where the locations chosen in Settings are kept: a small text file in
/// the OS settings folder (the database can't hold its own location).
pub fn locations_file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("tez").join("locations.txt"))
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

    #[test]
    fn locations_round_trip() {
        let root = std::env::temp_dir().join(format!("tez-locations-{}", std::process::id()));
        let file = root.join("locations.txt");
        let mut d = DataDirs::under(&root.join("a"));
        d.backups = root.join("elsewhere");
        d.save_locations(&file).unwrap();
        let mut e = DataDirs::under(&root.join("b"));
        e.apply_locations(&file);
        assert_eq!(d, e);
        // Missing file: nothing changes.
        let mut f = DataDirs::under(&root.join("c"));
        f.apply_locations(&root.join("none.txt"));
        assert_eq!(f, DataDirs::under(&root.join("c")));
        let _ = std::fs::remove_dir_all(&root);
    }
}

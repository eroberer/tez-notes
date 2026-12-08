//! Backups and moving to another computer.
//!
//! A backup is a zip with:
//!
//! ```text
//! manifest.txt          "tez-backup 1" + creation time
//! tez.db                consistent copy of the database (VACUUM INTO)
//! attachments/...       every attached file
//! ```
//!
//! Daily backups and "Export everything" use the same format, so any daily
//! backup can be restored with "Restore from zip".

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::paths::DataDirs;
use crate::store::Store;
use crate::time::{local_date_stamp, now_ms, Millis, DAY};
use crate::{Error, Result};

const MANIFEST: &str = "manifest.txt";
const MANIFEST_HEADER: &str = "tez-backup 1";
/// How many daily backups to keep.
pub const KEEP_DAILY: usize = 14;

/// Write a full backup of `store` and the attachments folder to `dest`.
pub fn export_zip(store: &Store, dirs: &DataDirs, dest: &Path) -> Result<()> {
    let tmp_db = dest.with_extension("db.tmp");
    let _ = fs::remove_file(&tmp_db);
    store
        .connection()
        .execute("VACUUM INTO ?1", [tmp_db.to_string_lossy().as_ref()])?;

    let result = (|| -> Result<()> {
        let file = File::create(dest)?;
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        zip.start_file(MANIFEST, opts)?;
        writeln!(zip, "{MANIFEST_HEADER}\ncreated {}", now_ms())?;

        zip.start_file("tez.db", opts)?;
        io::copy(&mut File::open(&tmp_db)?, &mut zip)?;

        if dirs.attachments.is_dir() {
            for entry in fs::read_dir(&dirs.attachments)? {
                let entry = entry?;
                if entry.file_type()?.is_file() {
                    let name = format!("attachments/{}", entry.file_name().to_string_lossy());
                    zip.start_file(name, opts)?;
                    io::copy(&mut File::open(entry.path())?, &mut zip)?;
                }
            }
        }
        zip.finish()?;
        Ok(())
    })();
    let _ = fs::remove_file(&tmp_db);
    if result.is_err() {
        let _ = fs::remove_file(dest);
    }
    result
}

/// Check that a zip is a Tez backup before touching any data.
pub fn validate_zip(path: &Path) -> Result<()> {
    let mut zip = ZipArchive::new(File::open(path)?)?;
    let mut manifest = String::new();
    zip.by_name(MANIFEST)
        .map_err(|_| Error::InvalidBackup("manifest missing".into()))?
        .read_to_string(&mut manifest)?;
    if !manifest.starts_with(MANIFEST_HEADER) {
        return Err(Error::InvalidBackup("unknown format".into()));
    }
    let mut db = zip.by_name("tez.db").map_err(|_| Error::InvalidBackup("database missing".into()))?;
    // A backup from a newer Tez can't be restored into this one. The
    // version is `PRAGMA user_version`: 4 bytes at offset 60 of the header.
    let mut header = [0u8; 100];
    db.read_exact(&mut header).map_err(|_| Error::InvalidBackup("database too short".into()))?;
    if !header.starts_with(b"SQLite format 3\0") {
        return Err(Error::InvalidBackup("database unreadable".into()));
    }
    let version = i32::from_be_bytes([header[60], header[61], header[62], header[63]]);
    crate::db::check_version(version.into())
}

/// Replace the current data with a backup.
///
/// Takes the open `Store` and closes it; the caller reopens it afterwards. Before
/// anything is replaced, the current data is saved as
/// `backups/before-restore-<date>.zip`, so a wrong choice can be undone.
pub fn restore_zip(src: &Path, dirs: &DataDirs, current: Store) -> Result<PathBuf> {
    validate_zip(src)?;
    fs::create_dir_all(&dirs.backups)?;
    let safety = dirs.backups.join(format!("before-restore-{}-{}.zip", local_date_stamp(now_ms()), now_ms()));
    export_zip(&current, dirs, &safety)?;
    // Close the database before replacing its file (Windows cannot rename
    // over an open file).
    drop(current);

    let mut zip = ZipArchive::new(File::open(src)?)?;
    let staging = dirs.attachments.with_extension("restoring");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;
    let new_db = dirs.db_file.with_extension("db.restoring");

    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let Some(rel) = f.enclosed_name() else { continue };
        if rel == Path::new("tez.db") {
            io::copy(&mut f, &mut File::create(&new_db)?)?;
        } else if let Ok(name) = rel.strip_prefix("attachments") {
            if !name.as_os_str().is_empty() && f.is_file() {
                io::copy(&mut f, &mut File::create(staging.join(name))?)?;
            }
        }
    }

    // Swap in the restored files. WAL side files of the old database go too.
    for ext in ["db-wal", "db-shm"] {
        let _ = fs::remove_file(dirs.db_file.with_extension(ext));
    }
    fs::rename(&new_db, &dirs.db_file)?;
    let _ = fs::remove_dir_all(&dirs.attachments);
    fs::rename(&staging, &dirs.attachments)?;
    Ok(safety)
}

/// Make today's backup if the newest one is older than a day, then delete
/// the oldest daily backups beyond `KEEP_DAILY`. Returns the new file, if any.
pub fn daily_backup(store: &Store, dirs: &DataDirs, now: Millis) -> Result<Option<PathBuf>> {
    fs::create_dir_all(&dirs.backups)?;
    let mut daily: Vec<(PathBuf, Millis)> = fs::read_dir(&dirs.backups)?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with("tez-") && n.ends_with(".zip")
        })
        .filter_map(|e| {
            let modified = e.metadata().ok()?.modified().ok()?;
            let ms = modified.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as Millis;
            Some((e.path(), ms))
        })
        .collect();
    daily.sort_by_key(|(_, ms)| *ms);

    let newest = daily.last().map(|(_, ms)| *ms).unwrap_or(0);
    let mut made = None;
    if now - newest >= DAY {
        let dest = dirs.backups.join(format!("tez-{}.zip", local_date_stamp(now)));
        export_zip(store, dirs, &dest)?;
        daily.push((dest.clone(), now));
        made = Some(dest);
    }
    while daily.len() > KEEP_DAILY {
        let (old, _) = daily.remove(0);
        let _ = fs::remove_file(old);
    }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tez_text::PageKind;

    fn temp_root(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("tez-test-{name}-{}", now_ms()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn export_and_restore_round_trip() {
        let root = temp_root("backup");
        let dirs = DataDirs::under(&root);
        dirs.create_all().unwrap();
        fs::write(dirs.attachments.join("a.pdf"), b"pdf").unwrap();

        let mut store = Store::open(&dirs.db_file).unwrap();
        let nb = store.create_notebook("İş").unwrap();
        store.create_page(nb, "Önemli", PageKind::Rich, "içerik").unwrap();

        let zip_path = root.join("export.zip");
        export_zip(&store, &dirs, &zip_path).unwrap();
        validate_zip(&zip_path).unwrap();

        // Change data, then restore the export.
        store.create_notebook("Sonradan").unwrap();
        fs::remove_file(dirs.attachments.join("a.pdf")).unwrap();
        let safety = restore_zip(&zip_path, &dirs, store).unwrap();
        assert!(safety.exists());

        let store = Store::open(&dirs.db_file).unwrap();
        let names: Vec<_> = store.notebooks().unwrap().into_iter().map(|n| n.name).collect();
        assert_eq!(names, vec!["İş"]);
        assert_eq!(fs::read(dirs.attachments.join("a.pdf")).unwrap(), b"pdf");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn newer_backups_are_not_restored() {
        let root = temp_root("newer");
        let dirs = DataDirs::under(&root);
        dirs.create_all().unwrap();
        let store = Store::open(&dirs.db_file).unwrap();
        store.create_notebook("Yeni sürüm").unwrap();
        // Pretend a newer Tez wrote this backup.
        store.connection().pragma_update(None, "user_version", crate::db::SCHEMA_VERSION + 1).unwrap();
        let zip_path = root.join("newer.zip");
        export_zip(&store, &dirs, &zip_path).unwrap();
        store.connection().pragma_update(None, "user_version", crate::db::SCHEMA_VERSION).unwrap();
        store.create_notebook("Şimdiki").unwrap();

        assert!(matches!(validate_zip(&zip_path), Err(Error::NewerSchema { .. })));
        assert!(matches!(restore_zip(&zip_path, &dirs, store), Err(Error::NewerSchema { .. })));
        // Nothing was replaced and no safety backup was needed.
        let store = Store::open(&dirs.db_file).unwrap();
        assert!(store.notebooks().unwrap().iter().any(|n| n.name == "Şimdiki"));
        assert!(fs::read_dir(&dirs.backups).unwrap().next().is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_other_zips() {
        let root = temp_root("bad");
        fs::create_dir_all(&root).unwrap();
        let p = root.join("other.zip");
        let mut z = ZipWriter::new(File::create(&p).unwrap());
        z.start_file("hello.txt", SimpleFileOptions::default()).unwrap();
        z.write_all(b"hi").unwrap();
        z.finish().unwrap();
        assert!(matches!(validate_zip(&p), Err(Error::InvalidBackup(_))));
        let _ = fs::remove_dir_all(&root);
    }
}

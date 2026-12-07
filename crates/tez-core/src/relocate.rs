//! Moving the database, attachments or backups to another folder
//! (Settings). Nothing is deleted until the copy is in place.

use std::fs;
use std::path::Path;

use crate::{Error, Result, Store};

/// Move every file in `from` to `to`. A file whose name already exists in
/// `to` is left where it is. `from` is removed if it ends up empty.
/// Returns how many files moved.
pub fn move_files(from: &Path, to: &Path) -> Result<usize> {
    fs::create_dir_all(to)?;
    if !from.is_dir() || same_dir(from, to) {
        return Ok(0);
    }
    let mut moved = 0;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let dest = to.join(entry.file_name());
        if dest.exists() {
            continue;
        }
        // rename fails across drives; then copy and delete.
        if fs::rename(entry.path(), &dest).is_err() {
            fs::copy(entry.path(), &dest)?;
            fs::remove_file(entry.path())?;
        }
        moved += 1;
    }
    let _ = fs::remove_dir(from);
    Ok(moved)
}

/// Copy the open database to `to`, open the copy and delete the old file.
/// On failure the old store comes back unchanged with the error.
pub fn move_database(store: Store, from: &Path, to: &Path) -> std::result::Result<Store, Box<(Store, Error)>> {
    if to.exists() {
        let e = std::io::Error::new(std::io::ErrorKind::AlreadyExists, to.display().to_string());
        return Err(Box::new((store, e.into())));
    }
    let copy = (|| -> Result<Store> {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        store.connection().execute("VACUUM INTO ?1", [to.to_string_lossy().as_ref()])?;
        Store::open(to)
    })();
    match copy {
        Ok(new) => {
            drop(store);
            for ext in ["db", "db-wal", "db-shm"] {
                let _ = fs::remove_file(from.with_extension(ext));
            }
            let _ = fs::remove_file(from);
            Ok(new)
        }
        Err(e) => {
            let _ = fs::remove_file(to);
            Err(Box::new((store, e)))
        }
    }
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("tez-relocate-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn files_move_and_existing_names_stay() {
        let root = temp("files");
        let (a, b) = (root.join("a"), root.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("1.pdf"), b"one").unwrap();
        fs::write(a.join("2.pdf"), b"two").unwrap();
        fs::write(b.join("2.pdf"), b"other").unwrap();
        assert_eq!(move_files(&a, &b).unwrap(), 1);
        assert_eq!(fs::read(b.join("1.pdf")).unwrap(), b"one");
        assert_eq!(fs::read(b.join("2.pdf")).unwrap(), b"other");
        assert!(a.join("2.pdf").exists());
        // Same folder: nothing happens.
        assert_eq!(move_files(&b, &b).unwrap(), 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn database_moves() {
        let root = temp("db");
        let from = root.join("old").join("tez.db");
        let to = root.join("new").join("tez.db");
        fs::create_dir_all(from.parent().unwrap()).unwrap();
        let store = Store::open(&from).unwrap();
        let nb = store.create_notebook("Defter").unwrap();
        store.set_setting("lang", "tr").unwrap();
        let store = move_database(store, &from, &to).map_err(|b| b.1).unwrap();
        assert!(!from.exists());
        assert_eq!(store.setting("lang").unwrap().as_deref(), Some("tr"));
        assert!(store.notebooks().unwrap().iter().any(|n| n.id == nb));
        // A file already at the target: refused, old store kept.
        let other = root.join("other.db");
        fs::write(&other, b"x").unwrap();
        let (back, _) = *move_database(store, &to, &other).err().unwrap();
        assert!(back.setting("lang").unwrap().is_some());
        let _ = fs::remove_dir_all(&root);
    }
}

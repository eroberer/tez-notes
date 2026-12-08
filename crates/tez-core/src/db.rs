//! Opening the database and running migrations.

use std::path::Path;

use rusqlite::Connection;

use crate::{Error, Result};

/// Migrations in order. Index + 1 is the schema version stored in
/// `PRAGMA user_version`. Never edit a shipped migration; add a new one.
const MIGRATIONS: &[&str] = &[include_str!("schema.sql")];

/// The newest schema this build knows.
pub const SCHEMA_VERSION: i64 = MIGRATIONS.len() as i64;

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    // Data from a newer Tez is left exactly as it is: checked before any
    // setting or migration writes to the file.
    check_version(schema_version(&conn)?)?;
    configure(&conn)?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    configure(&conn)?;
    migrate(&conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> Result<()> {
    // WAL keeps the last writes safe on power loss and lets reads run
    // alongside writes. NORMAL sync is the usual pairing with WAL.
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "busy_timeout", 3000)?;
    Ok(())
}

/// `Error::NewerSchema` if `found` was written by a newer Tez.
pub fn check_version(found: i64) -> Result<()> {
    if found > SCHEMA_VERSION {
        return Err(Error::NewerSchema { found, supported: SCHEMA_VERSION });
    }
    Ok(())
}

fn migrate(conn: &Connection) -> Result<()> {
    let found = schema_version(conn)?;
    check_version(found)?;
    let current = found.max(0) as usize;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        conn.execute_batch(&format!("BEGIN;\n{sql}\nPRAGMA user_version = {};\nCOMMIT;", i + 1))?;
    }
    Ok(())
}

pub fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_schema_is_refused_and_left_alone() {
        let root = std::env::temp_dir().join(format!("tez-db-newer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("tez.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch("CREATE TABLE future(x); PRAGMA user_version = 99;").unwrap();
        }
        let before = std::fs::read(&path).unwrap();
        let err = open(&path).unwrap_err();
        assert!(matches!(err, Error::NewerSchema { found: 99, supported: SCHEMA_VERSION }));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        // Still rollback-journal mode: no WAL switch was written.
        assert!(!root.join("tez.db-wal").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn current_schema_opens() {
        let conn = open_in_memory().unwrap();
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }
}

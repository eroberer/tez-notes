//! All reads and writes go through `Store`.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};
use tez_text::{fold, key_between, link_context, parse_wiki_links, PageKind};

use crate::db;
use crate::model::*;
use crate::time::{now_ms, Millis, DAY};
use crate::{Error, Result};

/// Trash keeps deleted items this long before purging them.
pub const TRASH_RETENTION: Millis = 30 * DAY;

/// Default columns of a new board. Kept in English on purpose (common usage);
/// users can rename them.
pub const DEFAULT_COLUMNS: [&str; 3] = ["To Do", "In Progress", "Done"];

pub struct Store {
    conn: Connection,
}

fn clean_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() {
        Err(Error::EmptyName)
    } else {
        Ok(n.to_string())
    }
}

fn kind_to_str(k: PageKind) -> &'static str {
    match k {
        PageKind::Rich => "rich",
        PageKind::Plain => "plain",
    }
}

fn kind_from_str(s: &str) -> PageKind {
    if s == "plain" {
        PageKind::Plain
    } else {
        PageKind::Rich
    }
}

fn card_from_row(r: &Row) -> rusqlite::Result<Card> {
    Ok(Card {
        id: r.get("id")?,
        column_id: r.get("column_id")?,
        title: r.get("title")?,
        description: r.get("description")?,
        alarm_at: r.get("alarm_at")?,
        alarm_ack_at: r.get("alarm_ack_at")?,
        position: r.get("position")?,
        archived_at: r.get("archived_at")?,
        created_at: r.get("created_at")?,
        page_count: r.get("page_count")?,
    })
}

const CARD_COLUMNS: &str = "c.id, c.column_id, c.title, c.description, c.alarm_at, c.alarm_ack_at, \
     c.position, c.archived_at, c.created_at, \
     (SELECT COUNT(*) FROM card_pages cp WHERE cp.card_id = c.id) AS page_count";

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self { conn: db::open(path)? })
    }

    pub fn open_in_memory() -> Result<Self> {
        Ok(Self { conn: db::open_in_memory()? })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    // ---------- settings ----------

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---------- ordering helper ----------

    fn last_position(&self, sql: &str, parent: Option<Id>) -> Result<Option<String>> {
        let v: Option<String> = match parent {
            Some(p) => self.conn.query_row(sql, [p], |r| r.get(0))?,
            None => self.conn.query_row(sql, [], |r| r.get(0))?,
        };
        Ok(v)
    }

    // ---------- notebooks ----------

    pub fn create_notebook(&self, name: &str) -> Result<Id> {
        let name = clean_name(name)?;
        let last = self.last_position("SELECT MAX(position) FROM notebooks WHERE deleted_at IS NULL", None)?;
        let pos = key_between(last.as_deref(), None);
        self.conn.execute(
            "INSERT INTO notebooks(name, position, created_at) VALUES (?1, ?2, ?3)",
            params![name, pos, now_ms()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Notebooks for the sidebar: pinned first (A–Z), then in saved order.
    pub fn notebooks(&self) -> Result<Vec<Notebook>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, pinned, collapsed, position FROM notebooks WHERE deleted_at IS NULL",
        )?;
        let mut items = stmt
            .query_map([], |r| {
                Ok(Notebook {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    pinned: r.get::<_, i64>(2)? != 0,
                    collapsed: r.get::<_, i64>(3)? != 0,
                    position: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        sort_pinned_first(&mut items, |n| n.pinned, |n| n.name.as_str(), |n| n.position.as_str());
        Ok(items)
    }

    pub fn rename_notebook(&self, id: Id, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        self.conn.execute("UPDATE notebooks SET name = ?2 WHERE id = ?1", params![id, name])?;
        Ok(())
    }

    pub fn set_notebook_pinned(&self, id: Id, pinned: bool) -> Result<()> {
        self.conn.execute("UPDATE notebooks SET pinned = ?2 WHERE id = ?1", params![id, pinned as i64])?;
        Ok(())
    }

    pub fn set_notebook_collapsed(&self, id: Id, collapsed: bool) -> Result<()> {
        self.conn.execute("UPDATE notebooks SET collapsed = ?2 WHERE id = ?1", params![id, collapsed as i64])?;
        Ok(())
    }

    pub fn trash_notebook(&self, id: Id) -> Result<()> {
        self.conn.execute("UPDATE notebooks SET deleted_at = ?2 WHERE id = ?1", params![id, now_ms()])?;
        Ok(())
    }

    // ---------- pages ----------

    pub fn create_page(&mut self, notebook_id: Id, title: &str, kind: PageKind, body: &str) -> Result<Id> {
        let title = clean_name(title)?;
        let last = self.last_position(
            "SELECT MAX(position) FROM pages WHERE notebook_id = ?1 AND deleted_at IS NULL",
            Some(notebook_id),
        )?;
        let pos = key_between(last.as_deref(), None);
        let now = now_ms();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO pages(notebook_id, title, kind, body, position, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![notebook_id, title, kind_to_str(kind), body, pos, now],
        )?;
        let id = tx.last_insert_rowid();
        index_page(&tx, id, &title, body)?;
        update_links(&tx, id, body)?;
        // Links written earlier to this title (before the page existed) now resolve.
        resolve_dangling_links(&tx, id, &title)?;
        tx.commit()?;
        Ok(id)
    }

    /// Pages of a notebook for the sidebar: pinned first (A–Z), then saved order.
    pub fn pages(&self, notebook_id: Id) -> Result<Vec<PageSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, notebook_id, title, pinned, position FROM pages \
             WHERE notebook_id = ?1 AND deleted_at IS NULL",
        )?;
        let mut items = stmt
            .query_map([notebook_id], |r| {
                Ok(PageSummary {
                    id: r.get(0)?,
                    notebook_id: r.get(1)?,
                    title: r.get(2)?,
                    pinned: r.get::<_, i64>(3)? != 0,
                    position: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        sort_pinned_first(&mut items, |p| p.pinned, |p| p.title.as_str(), |p| p.position.as_str());
        Ok(items)
    }

    pub fn page(&self, id: Id) -> Result<Page> {
        self.conn
            .query_row(
                "SELECT id, notebook_id, title, kind, body, pinned, created_at, updated_at \
                 FROM pages WHERE id = ?1 AND deleted_at IS NULL",
                [id],
                |r| {
                    Ok(Page {
                        id: r.get(0)?,
                        notebook_id: r.get(1)?,
                        title: r.get(2)?,
                        kind: kind_from_str(&r.get::<_, String>(3)?),
                        body: r.get(4)?,
                        pinned: r.get::<_, i64>(5)? != 0,
                        created_at: r.get(6)?,
                        updated_at: r.get(7)?,
                    })
                },
            )
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// Save a page's text. Updates the search index and `[[links]]` in the
    /// same transaction, so they never drift apart.
    pub fn save_page_body(&mut self, id: Id, body: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let title: String = tx.query_row("SELECT title FROM pages WHERE id = ?1", [id], |r| r.get(0))?;
        tx.execute("UPDATE pages SET body = ?2, updated_at = ?3 WHERE id = ?1", params![id, body, now_ms()])?;
        index_page(&tx, id, &title, body)?;
        update_links(&tx, id, body)?;
        tx.commit()?;
        Ok(())
    }

    pub fn rename_page(&mut self, id: Id, title: &str) -> Result<()> {
        let title = clean_name(title)?;
        let tx = self.conn.transaction()?;
        let body: String = tx.query_row("SELECT body FROM pages WHERE id = ?1", [id], |r| r.get(0))?;
        tx.execute("UPDATE pages SET title = ?2, updated_at = ?3 WHERE id = ?1", params![id, title, now_ms()])?;
        index_page(&tx, id, &title, &body)?;
        resolve_dangling_links(&tx, id, &title)?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_page_pinned(&self, id: Id, pinned: bool) -> Result<()> {
        self.conn.execute("UPDATE pages SET pinned = ?2 WHERE id = ?1", params![id, pinned as i64])?;
        Ok(())
    }

    pub fn move_page(&self, id: Id, notebook_id: Id) -> Result<()> {
        let last = self.last_position(
            "SELECT MAX(position) FROM pages WHERE notebook_id = ?1 AND deleted_at IS NULL",
            Some(notebook_id),
        )?;
        let pos = key_between(last.as_deref(), None);
        self.conn.execute(
            "UPDATE pages SET notebook_id = ?2, position = ?3 WHERE id = ?1",
            params![id, notebook_id, pos],
        )?;
        Ok(())
    }

    pub fn duplicate_page(&mut self, id: Id, copy_suffix: &str) -> Result<Id> {
        let p = self.page(id)?;
        self.create_page(p.notebook_id, &format!("{} {}", p.title, copy_suffix), p.kind, &p.body)
    }

    pub fn trash_page(&self, id: Id) -> Result<()> {
        self.conn.execute("UPDATE pages SET deleted_at = ?2 WHERE id = ?1", params![id, now_ms()])?;
        self.conn.execute("DELETE FROM search_index WHERE kind = 'page' AND ref_id = ?1", [id])?;
        Ok(())
    }

    pub fn restore_page(&mut self, id: Id) -> Result<()> {
        self.conn.execute("UPDATE pages SET deleted_at = NULL WHERE id = ?1", [id])?;
        let p = self.page(id)?;
        let tx = self.conn.transaction()?;
        index_page(&tx, id, &p.title, &p.body)?;
        tx.commit()?;
        Ok(())
    }

    /// Permanently remove items that have been in the trash longer than
    /// `TRASH_RETENTION`.
    pub fn purge_trash(&self, now: Millis) -> Result<usize> {
        let cutoff = now - TRASH_RETENTION;
        let mut n = self.conn.execute("DELETE FROM pages WHERE deleted_at IS NOT NULL AND deleted_at < ?1", [cutoff])?;
        n += self.conn.execute("DELETE FROM notebooks WHERE deleted_at IS NOT NULL AND deleted_at < ?1", [cutoff])?;
        n += self.conn.execute("DELETE FROM boards WHERE deleted_at IS NOT NULL AND deleted_at < ?1", [cutoff])?;
        Ok(n)
    }

    pub fn backlinks(&self, page_id: Id) -> Result<Vec<Backlink>> {
        let mut stmt = self.conn.prepare(
            "SELECT l.source_page_id, p.title, l.context FROM links l \
             JOIN pages p ON p.id = l.source_page_id \
             WHERE l.target_page_id = ?1 AND l.source_page_id <> ?1 AND p.deleted_at IS NULL \
             ORDER BY p.updated_at DESC",
        )?;
        let rows = stmt
            .query_map([page_id], |r| {
                Ok(Backlink { source_page_id: r.get(0)?, source_title: r.get(1)?, context: r.get(2)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// The page a `[[target]]` link points to: same title, ignoring case and
    /// accents. If several match, the most recently edited one.
    pub fn page_id_by_title(&self, title: &str) -> Result<Option<Id>> {
        let wanted = fold(title.trim());
        if wanted.is_empty() {
            return Ok(None);
        }
        let mut stmt = self.conn.prepare("SELECT id, title FROM pages WHERE deleted_at IS NULL ORDER BY updated_at DESC")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (id, t) = row?;
            if fold(&t) == wanted {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    /// Pages whose title matches `prefix`, for the `[[` suggestion list.
    /// Most recently edited first.
    pub fn page_suggestions(&self, prefix: &str, limit: usize) -> Result<Vec<PageSummary>> {
        let needle = fold(prefix.trim());
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.notebook_id, p.title, p.pinned, p.position FROM pages p \
             JOIN notebooks n ON n.id = p.notebook_id \
             WHERE p.deleted_at IS NULL AND n.deleted_at IS NULL ORDER BY p.updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(PageSummary {
                id: r.get(0)?,
                notebook_id: r.get(1)?,
                title: r.get(2)?,
                pinned: r.get::<_, i64>(3)? != 0,
                position: r.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for p in rows {
            let p = p?;
            if needle.is_empty() || fold(&p.title).contains(&needle) {
                out.push(p);
                if out.len() == limit {
                    break;
                }
            }
        }
        Ok(out)
    }

    // ---------- boards and columns ----------

    pub fn create_board(&mut self, name: &str) -> Result<Id> {
        let name = clean_name(name)?;
        let last = self.last_position("SELECT MAX(position) FROM boards WHERE deleted_at IS NULL", None)?;
        let pos = key_between(last.as_deref(), None);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO boards(name, position, created_at) VALUES (?1, ?2, ?3)",
            params![name, pos, now_ms()],
        )?;
        let board_id = tx.last_insert_rowid();
        let mut prev: Option<String> = None;
        for col in DEFAULT_COLUMNS {
            let p = key_between(prev.as_deref(), None);
            tx.execute("INSERT INTO columns(board_id, name, position) VALUES (?1, ?2, ?3)", params![board_id, col, p])?;
            prev = Some(p);
        }
        tx.commit()?;
        Ok(board_id)
    }

    pub fn boards(&self) -> Result<Vec<Board>> {
        let mut stmt = self.conn.prepare("SELECT id, name, pinned, position FROM boards WHERE deleted_at IS NULL")?;
        let mut items = stmt
            .query_map([], |r| {
                Ok(Board { id: r.get(0)?, name: r.get(1)?, pinned: r.get::<_, i64>(2)? != 0, position: r.get(3)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        sort_pinned_first(&mut items, |b| b.pinned, |b| b.name.as_str(), |b| b.position.as_str());
        Ok(items)
    }

    pub fn rename_board(&self, id: Id, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        self.conn.execute("UPDATE boards SET name = ?2 WHERE id = ?1", params![id, name])?;
        Ok(())
    }

    pub fn set_board_pinned(&self, id: Id, pinned: bool) -> Result<()> {
        self.conn.execute("UPDATE boards SET pinned = ?2 WHERE id = ?1", params![id, pinned as i64])?;
        Ok(())
    }

    pub fn trash_board(&self, id: Id) -> Result<()> {
        self.conn.execute("UPDATE boards SET deleted_at = ?2 WHERE id = ?1", params![id, now_ms()])?;
        Ok(())
    }

    pub fn columns(&self, board_id: Id) -> Result<Vec<Column>> {
        let mut stmt =
            self.conn.prepare("SELECT id, board_id, name, position FROM columns WHERE board_id = ?1 ORDER BY position")?;
        let rows = stmt
            .query_map([board_id], |r| {
                Ok(Column { id: r.get(0)?, board_id: r.get(1)?, name: r.get(2)?, position: r.get(3)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn add_column(&self, board_id: Id, name: &str) -> Result<Id> {
        let name = clean_name(name)?;
        let last = self.last_position("SELECT MAX(position) FROM columns WHERE board_id = ?1", Some(board_id))?;
        let pos = key_between(last.as_deref(), None);
        self.conn.execute("INSERT INTO columns(board_id, name, position) VALUES (?1, ?2, ?3)", params![board_id, name, pos])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn rename_column(&self, id: Id, name: &str) -> Result<()> {
        let name = clean_name(name)?;
        self.conn.execute("UPDATE columns SET name = ?2 WHERE id = ?1", params![id, name])?;
        Ok(())
    }

    /// Move a column between two neighbours (by their positions).
    pub fn move_column(&self, id: Id, after: Option<&str>, before: Option<&str>) -> Result<()> {
        let pos = key_between(after, before);
        self.conn.execute("UPDATE columns SET position = ?2 WHERE id = ?1", params![id, pos])?;
        Ok(())
    }

    /// Delete a column. Its cards are deleted too, so the UI asks first.
    pub fn delete_column(&mut self, id: Id) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM search_index WHERE kind = 'card' AND ref_id IN (SELECT id FROM cards WHERE column_id = ?1)",
            [id],
        )?;
        tx.execute("DELETE FROM columns WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    // ---------- cards ----------

    pub fn create_card(&mut self, column_id: Id, title: &str) -> Result<Id> {
        let title = clean_name(title)?;
        let last = self.last_position(
            "SELECT MAX(position) FROM cards WHERE column_id = ?1 AND archived_at IS NULL",
            Some(column_id),
        )?;
        let pos = key_between(last.as_deref(), None);
        let now = now_ms();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO cards(column_id, title, position, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![column_id, title, pos, now],
        )?;
        let id = tx.last_insert_rowid();
        index_card(&tx, id, &title, "")?;
        tx.commit()?;
        Ok(id)
    }

    /// Cards in a column, in board order. Archived cards are excluded.
    pub fn cards(&self, column_id: Id) -> Result<Vec<Card>> {
        let sql = format!(
            "SELECT {CARD_COLUMNS} FROM cards c WHERE c.column_id = ?1 AND c.archived_at IS NULL ORDER BY c.position"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([column_id], card_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn card(&self, id: Id) -> Result<Card> {
        let sql = format!("SELECT {CARD_COLUMNS} FROM cards c WHERE c.id = ?1");
        self.conn.query_row(&sql, [id], card_from_row).optional()?.ok_or(Error::NotFound)
    }

    pub fn update_card_text(&mut self, id: Id, title: &str, description: &str) -> Result<()> {
        let title = clean_name(title)?;
        let description: String = description.chars().take(280).collect();
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE cards SET title = ?2, description = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, title, description, now_ms()],
        )?;
        index_card(&tx, id, &title, &description)?;
        tx.commit()?;
        Ok(())
    }

    /// Move a card into `column_id`, between the cards at `after` and `before`
    /// (their positions; `None` = top / bottom of the column).
    pub fn move_card(&self, id: Id, column_id: Id, after: Option<&str>, before: Option<&str>) -> Result<()> {
        let pos = match (after, before) {
            (None, None) => {
                let last = self.last_position(
                    "SELECT MAX(position) FROM cards WHERE column_id = ?1 AND archived_at IS NULL",
                    Some(column_id),
                )?;
                key_between(last.as_deref(), None)
            }
            _ => key_between(after, before),
        };
        self.conn.execute(
            "UPDATE cards SET column_id = ?2, position = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, column_id, pos, now_ms()],
        )?;
        Ok(())
    }

    /// Set or clear a card's alarm. Setting a new time re-arms it.
    pub fn set_alarm(&self, id: Id, at: Option<Millis>) -> Result<()> {
        self.conn.execute(
            "UPDATE cards SET alarm_at = ?2, alarm_ack_at = NULL, updated_at = ?3 WHERE id = ?1",
            params![id, at, now_ms()],
        )?;
        Ok(())
    }

    /// The user has seen the alarm (Done in the missed-alarms list, or the
    /// notification was acted on).
    pub fn ack_alarm(&self, id: Id) -> Result<()> {
        self.conn.execute("UPDATE cards SET alarm_ack_at = ?2 WHERE id = ?1", params![id, now_ms()])?;
        Ok(())
    }

    /// Alarms whose time has passed and that nobody has dealt with. Used for
    /// notifications while running and for the missed list at startup.
    pub fn due_alarms(&self, now: Millis) -> Result<Vec<Card>> {
        let sql = format!(
            "SELECT {CARD_COLUMNS} FROM cards c \
             JOIN columns col ON col.id = c.column_id JOIN boards b ON b.id = col.board_id \
             WHERE c.alarm_at IS NOT NULL AND c.alarm_at <= ?1 AND c.alarm_ack_at IS NULL \
               AND c.archived_at IS NULL AND b.deleted_at IS NULL \
             ORDER BY c.alarm_at"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([now], card_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// When the next alarm will go off, so the app can sleep until then.
    pub fn next_alarm_at(&self, now: Millis) -> Result<Option<Millis>> {
        Ok(self.conn.query_row(
            "SELECT MIN(alarm_at) FROM cards WHERE alarm_at > ?1 AND alarm_ack_at IS NULL AND archived_at IS NULL",
            [now],
            |r| r.get(0),
        )?)
    }

    pub fn archive_card(&self, id: Id) -> Result<()> {
        self.conn.execute(
            "UPDATE cards SET archived_at = ?2, archived_from_column = column_id WHERE id = ?1",
            params![id, now_ms()],
        )?;
        Ok(())
    }

    pub fn archive_column(&self, column_id: Id) -> Result<usize> {
        Ok(self.conn.execute(
            "UPDATE cards SET archived_at = ?2, archived_from_column = column_id \
             WHERE column_id = ?1 AND archived_at IS NULL",
            params![column_id, now_ms()],
        )?)
    }

    /// Archived cards of a board, newest first.
    pub fn archived_cards(&self, board_id: Id) -> Result<Vec<Card>> {
        let sql = format!(
            "SELECT {CARD_COLUMNS} FROM cards c JOIN columns col ON col.id = c.column_id \
             WHERE col.board_id = ?1 AND c.archived_at IS NOT NULL ORDER BY c.archived_at DESC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([board_id], card_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Bring a card back to the bottom of the column it was archived from.
    pub fn restore_card(&self, id: Id) -> Result<()> {
        let column_id: Id = self.conn.query_row(
            "SELECT COALESCE(archived_from_column, column_id) FROM cards WHERE id = ?1",
            [id],
            |r| r.get(0),
        )?;
        let last = self.last_position(
            "SELECT MAX(position) FROM cards WHERE column_id = ?1 AND archived_at IS NULL",
            Some(column_id),
        )?;
        let pos = key_between(last.as_deref(), None);
        self.conn.execute(
            "UPDATE cards SET archived_at = NULL, archived_from_column = NULL, column_id = ?2, position = ?3 WHERE id = ?1",
            params![id, column_id, pos],
        )?;
        Ok(())
    }

    pub fn delete_card(&self, id: Id) -> Result<()> {
        self.conn.execute("DELETE FROM search_index WHERE kind = 'card' AND ref_id = ?1", [id])?;
        self.conn.execute("DELETE FROM cards WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn link_card_page(&self, card_id: Id, page_id: Id) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO card_pages(card_id, page_id) VALUES (?1, ?2)",
            params![card_id, page_id],
        )?;
        Ok(())
    }

    pub fn unlink_card_page(&self, card_id: Id, page_id: Id) -> Result<()> {
        self.conn.execute("DELETE FROM card_pages WHERE card_id = ?1 AND page_id = ?2", params![card_id, page_id])?;
        Ok(())
    }

    pub fn card_pages(&self, card_id: Id) -> Result<Vec<PageSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.notebook_id, p.title, p.pinned, p.position FROM card_pages cp \
             JOIN pages p ON p.id = cp.page_id WHERE cp.card_id = ?1 AND p.deleted_at IS NULL ORDER BY p.title",
        )?;
        let rows = stmt
            .query_map([card_id], |r| {
                Ok(PageSummary {
                    id: r.get(0)?,
                    notebook_id: r.get(1)?,
                    title: r.get(2)?,
                    pinned: r.get::<_, i64>(3)? != 0,
                    position: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Cards that link to a page (shown on the page as "linked card").
    pub fn cards_for_page(&self, page_id: Id) -> Result<Vec<Card>> {
        let sql = format!(
            "SELECT {CARD_COLUMNS} FROM card_pages cp JOIN cards c ON c.id = cp.card_id \
             WHERE cp.page_id = ?1 AND c.archived_at IS NULL ORDER BY c.updated_at DESC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([page_id], card_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    // ---------- attachments ----------

    pub fn add_attachment(&self, page_id: Id, file_name: &str, stored_name: &str, size: i64) -> Result<Id> {
        self.conn.execute(
            "INSERT INTO attachments(page_id, file_name, stored_name, size, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![page_id, file_name, stored_name, size, now_ms()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Forget an attachment; returns its stored file name so the caller can
    /// delete the file.
    pub fn remove_attachment(&self, id: Id) -> Result<Option<String>> {
        let stored: Option<String> =
            self.conn.query_row("SELECT stored_name FROM attachments WHERE id = ?1", [id], |r| r.get(0)).optional()?;
        self.conn.execute("DELETE FROM attachments WHERE id = ?1", [id])?;
        Ok(stored)
    }

    pub fn attachments(&self, page_id: Id) -> Result<Vec<Attachment>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, file_name, stored_name, size FROM attachments WHERE page_id = ?1 ORDER BY created_at",
        )?;
        let rows = stmt
            .query_map([page_id], |r| {
                Ok(Attachment { id: r.get(0)?, file_name: r.get(1)?, stored_name: r.get(2)?, size: r.get(3)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    // ---------- search ----------

    /// Search pages and cards. Every word must match (prefix match), Turkish
    /// letters and case are ignored.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        let words: Vec<String> = fold(query)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| format!("\"{w}\"*"))
            .collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let fts_query = words.join(" ");
        let mut stmt = self.conn.prepare(
            "SELECT kind, ref_id FROM search_index WHERE search_index MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let refs = stmt
            .query_map(params![fts_query, limit as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Id>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let first_word = fold(query).split_whitespace().next().unwrap_or("").to_string();
        let mut hits = Vec::with_capacity(refs.len());
        for (kind, id) in refs {
            if kind == "page" {
                if !self.page_visible(id)? {
                    continue;
                }
                if let Ok(p) = self.page(id) {
                    hits.push(SearchHit { kind: HitKind::Page, id, title: p.title, snippet: matching_line(&p.body, &first_word) });
                }
            } else if let Ok(c) = self.card(id) {
                if c.archived_at.is_some() || self.card_place(id).is_err() {
                    continue;
                }
                hits.push(SearchHit {
                    kind: HitKind::Card,
                    id,
                    title: c.title,
                    snippet: matching_line(&c.description, &first_word),
                });
            }
        }
        Ok(hits)
    }

    /// A page exists, isn't in the trash and neither is its notebook.
    fn page_visible(&self, id: Id) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM pages p JOIN notebooks n ON n.id = p.notebook_id \
                 WHERE p.id = ?1 AND p.deleted_at IS NULL AND n.deleted_at IS NULL",
                [id],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    // ---------- views ----------

    /// Board, column and their names for a card on a board that isn't in the trash.
    pub fn card_place(&self, card_id: Id) -> Result<CardPlace> {
        self.conn
            .query_row(
                "SELECT b.id, b.name, col.id, col.name FROM cards c JOIN columns col ON col.id = c.column_id \
                 JOIN boards b ON b.id = col.board_id WHERE c.id = ?1 AND b.deleted_at IS NULL",
                [card_id],
                |r| Ok(CardPlace { board_id: r.get(0)?, board_name: r.get(1)?, column_id: r.get(2)?, column_name: r.get(3)? }),
            )
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// Cards on a board, archived ones excluded.
    pub fn board_card_count(&self, board_id: Id) -> Result<usize> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM cards c JOIN columns col ON col.id = c.column_id \
             WHERE col.board_id = ?1 AND c.archived_at IS NULL",
            [board_id],
            |r| r.get(0),
        )?;
        Ok(n as usize)
    }

    /// Cards with an alarm in `[from, to)` that nobody has dealt with, on
    /// boards that aren't in the trash. For the Today list.
    pub fn alarms_between(&self, from: Millis, to: Millis) -> Result<Vec<Card>> {
        let sql = format!(
            "SELECT {CARD_COLUMNS} FROM cards c \
             JOIN columns col ON col.id = c.column_id JOIN boards b ON b.id = col.board_id \
             WHERE c.alarm_at >= ?1 AND c.alarm_at < ?2 AND c.alarm_ack_at IS NULL \
               AND c.archived_at IS NULL AND b.deleted_at IS NULL \
             ORDER BY c.alarm_at"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([from, to], card_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    // ---------- trash ----------

    /// Everything in the trash, newest first. Pages of a trashed notebook are
    /// listed under the notebook, not one by one.
    pub fn trash(&self) -> Result<Vec<TrashItem>> {
        let mut items = Vec::new();
        let mut stmt = self.conn.prepare("SELECT id, name, deleted_at FROM notebooks WHERE deleted_at IS NOT NULL")?;
        for r in stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?, r.get::<_, Millis>(2)?)))? {
            let (id, title, at) = r?;
            items.push(TrashItem { kind: TrashKind::Notebook, id, title, parent: String::new(), deleted_at: at });
        }
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.title, n.name, p.deleted_at FROM pages p JOIN notebooks n ON n.id = p.notebook_id \
             WHERE p.deleted_at IS NOT NULL AND n.deleted_at IS NULL",
        )?;
        for r in stmt.query_map([], |r| {
            Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Millis>(3)?))
        })? {
            let (id, title, parent, at) = r?;
            items.push(TrashItem { kind: TrashKind::Page, id, title, parent, deleted_at: at });
        }
        let mut stmt = self.conn.prepare("SELECT id, name, deleted_at FROM boards WHERE deleted_at IS NOT NULL")?;
        for r in stmt.query_map([], |r| Ok((r.get::<_, Id>(0)?, r.get::<_, String>(1)?, r.get::<_, Millis>(2)?)))? {
            let (id, title, at) = r?;
            items.push(TrashItem { kind: TrashKind::Board, id, title, parent: String::new(), deleted_at: at });
        }
        items.sort_by_key(|i| std::cmp::Reverse(i.deleted_at));
        Ok(items)
    }

    pub fn restore_notebook(&self, id: Id) -> Result<()> {
        self.conn.execute("UPDATE notebooks SET deleted_at = NULL WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn restore_board(&self, id: Id) -> Result<()> {
        self.conn.execute("UPDATE boards SET deleted_at = NULL WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Restore any trashed item.
    pub fn restore(&mut self, kind: TrashKind, id: Id) -> Result<()> {
        match kind {
            TrashKind::Notebook => self.restore_notebook(id),
            TrashKind::Page => self.restore_page(id),
            TrashKind::Board => self.restore_board(id),
        }
    }

    /// Remove a trashed item for good.
    pub fn delete_forever(&self, kind: TrashKind, id: Id) -> Result<()> {
        match kind {
            TrashKind::Notebook => {
                self.conn.execute(
                    "DELETE FROM search_index WHERE kind = 'page' AND ref_id IN (SELECT id FROM pages WHERE notebook_id = ?1)",
                    [id],
                )?;
                self.conn.execute("DELETE FROM notebooks WHERE id = ?1 AND deleted_at IS NOT NULL", [id])?;
            }
            TrashKind::Page => {
                self.conn.execute("DELETE FROM pages WHERE id = ?1 AND deleted_at IS NOT NULL", [id])?;
            }
            TrashKind::Board => {
                self.conn.execute(
                    "DELETE FROM search_index WHERE kind = 'card' AND ref_id IN \
                     (SELECT c.id FROM cards c JOIN columns col ON col.id = c.column_id WHERE col.board_id = ?1)",
                    [id],
                )?;
                self.conn.execute("DELETE FROM boards WHERE id = ?1 AND deleted_at IS NOT NULL", [id])?;
            }
        }
        Ok(())
    }

    /// Remove everything in the trash for good.
    pub fn empty_trash(&self) -> Result<usize> {
        let items = self.trash()?;
        for it in &items {
            self.delete_forever(it.kind, it.id)?;
        }
        Ok(items.len())
    }

    /// Recently edited pages, for an empty Ctrl+P.
    pub fn recent_pages(&self, limit: usize) -> Result<Vec<PageSummary>> {
        self.page_suggestions("", limit)
    }
}

fn matching_line(body: &str, folded_word: &str) -> Option<String> {
    if folded_word.is_empty() {
        return None;
    }
    body.lines()
        .find(|l| fold(l).contains(folded_word))
        .map(|l| {
            let l = l.trim();
            if l.chars().count() > 120 {
                format!("{}…", l.chars().take(120).collect::<String>())
            } else {
                l.to_string()
            }
        })
}

fn index_page(conn: &Connection, id: Id, title: &str, body: &str) -> Result<()> {
    conn.execute("DELETE FROM search_index WHERE kind = 'page' AND ref_id = ?1", [id])?;
    conn.execute(
        "INSERT INTO search_index(kind, ref_id, title, body) VALUES ('page', ?1, ?2, ?3)",
        params![id, fold(title), fold(body)],
    )?;
    Ok(())
}

fn index_card(conn: &Connection, id: Id, title: &str, description: &str) -> Result<()> {
    conn.execute("DELETE FROM search_index WHERE kind = 'card' AND ref_id = ?1", [id])?;
    conn.execute(
        "INSERT INTO search_index(kind, ref_id, title, body) VALUES ('card', ?1, ?2, ?3)",
        params![id, fold(title), fold(description)],
    )?;
    Ok(())
}

/// Rewrite the outgoing links of a page from its text.
fn update_links(conn: &Connection, page_id: Id, body: &str) -> Result<()> {
    conn.execute("DELETE FROM links WHERE source_page_id = ?1", [page_id])?;
    let links = parse_wiki_links(body);
    if links.is_empty() {
        return Ok(());
    }
    let mut find = conn.prepare("SELECT id, title FROM pages WHERE deleted_at IS NULL")?;
    let titles = find
        .query_map([], |r| Ok((r.get::<_, Id>(0)?, fold(&r.get::<_, String>(1)?))))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut insert = conn.prepare(
        "INSERT INTO links(source_page_id, target_page_id, target_title, context) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for l in links {
        let wanted = fold(&l.target);
        let target = titles.iter().find(|(_, t)| *t == wanted).map(|(id, _)| *id);
        insert.execute(params![page_id, target, l.target, link_context(body, l.range.clone(), 140)])?;
    }
    Ok(())
}

/// Point links that were written before a page existed (or before it was
/// renamed) at that page.
fn resolve_dangling_links(conn: &Connection, page_id: Id, title: &str) -> Result<()> {
    let wanted = fold(title);
    let mut stmt = conn.prepare("SELECT rowid, target_title FROM links WHERE target_page_id IS NULL")?;
    let dangling = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (rowid, t) in dangling {
        if fold(&t) == wanted {
            conn.execute("UPDATE links SET target_page_id = ?2 WHERE rowid = ?1", params![rowid, page_id])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with_notebook() -> (Store, Id) {
        let s = Store::open_in_memory().unwrap();
        let nb = s.create_notebook("İş").unwrap();
        (s, nb)
    }

    #[test]
    fn pinned_pages_come_first_alphabetically() {
        let (mut s, nb) = store_with_notebook();
        let a = s.create_page(nb, "Proje fikirleri", PageKind::Rich, "").unwrap();
        let b = s.create_page(nb, "Toplantı notları", PageKind::Rich, "").unwrap();
        let c = s.create_page(nb, "Müşteri talepleri", PageKind::Rich, "").unwrap();
        s.set_page_pinned(b, true).unwrap();
        s.set_page_pinned(c, true).unwrap();
        let titles: Vec<_> = s.pages(nb).unwrap().into_iter().map(|p| p.id).collect();
        assert_eq!(titles, vec![c, b, a]);
    }

    #[test]
    fn search_ignores_turkish_case_and_accents() {
        let (mut s, nb) = store_with_notebook();
        s.create_page(nb, "Toplantı notları", PageKind::Rich, "Müşteri İSTANBUL ofisinde").unwrap();
        let hits = s.search("istanbul", 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Toplantı notları");
        assert_eq!(hits[0].snippet.as_deref(), Some("Müşteri İSTANBUL ofisinde"));
        assert_eq!(s.search("TOPLANTI", 10).unwrap().len(), 1);
        assert_eq!(s.search("topl", 10).unwrap().len(), 1);
    }

    #[test]
    fn finds_link_targets_by_title() {
        let (mut s, nb) = store_with_notebook();
        let a = s.create_page(nb, "Kısayollar", PageKind::Rich, "").unwrap();
        assert_eq!(s.page_id_by_title("KISAYOLLAR").unwrap(), Some(a));
        assert_eq!(s.page_id_by_title(" kisayollar ").unwrap(), Some(a));
        assert_eq!(s.page_id_by_title("Kısa").unwrap(), None);
        s.trash_page(a).unwrap();
        assert_eq!(s.page_id_by_title("Kısayollar").unwrap(), None);
    }

    #[test]
    fn backlinks_follow_page_text_and_late_pages() {
        let (mut s, nb) = store_with_notebook();
        let a = s.create_page(nb, "Toplantı", PageKind::Rich, "Demo için [[Hızlı not]] hedefleri.").unwrap();
        // Target created after the link was written.
        let b = s.create_page(nb, "Hızlı not", PageKind::Rich, "").unwrap();
        let bl = s.backlinks(b).unwrap();
        assert_eq!(bl.len(), 1);
        assert_eq!(bl[0].source_page_id, a);
        assert_eq!(bl[0].context, "Demo için [[Hızlı not]] hedefleri.");
        s.save_page_body(a, "No links now").unwrap();
        assert!(s.backlinks(b).unwrap().is_empty());
    }

    #[test]
    fn board_has_default_columns_and_cards_move() {
        let mut s = Store::open_in_memory().unwrap();
        let board = s.create_board("İlk panom").unwrap();
        let cols = s.columns(board).unwrap();
        assert_eq!(cols.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), DEFAULT_COLUMNS);
        let c1 = s.create_card(cols[0].id, "Bir").unwrap();
        let c2 = s.create_card(cols[0].id, "İki").unwrap();
        // Move "İki" above "Bir".
        let first = s.card(c1).unwrap().position;
        s.move_card(c2, cols[0].id, None, Some(&first)).unwrap();
        let order: Vec<_> = s.cards(cols[0].id).unwrap().into_iter().map(|c| c.id).collect();
        assert_eq!(order, vec![c2, c1]);
        // Move "Bir" to Done.
        s.move_card(c1, cols[2].id, None, None).unwrap();
        assert_eq!(s.cards(cols[2].id).unwrap().len(), 1);
    }

    #[test]
    fn alarms_and_archive() {
        let mut s = Store::open_in_memory().unwrap();
        let board = s.create_board("Pano").unwrap();
        let col = s.columns(board).unwrap()[0].id;
        let card = s.create_card(col, "Teklif").unwrap();
        let now = now_ms();
        s.set_alarm(card, Some(now - 1000)).unwrap();
        assert_eq!(s.due_alarms(now).unwrap().len(), 1);
        s.ack_alarm(card).unwrap();
        assert!(s.due_alarms(now).unwrap().is_empty());
        s.set_alarm(card, Some(now + DAY)).unwrap();
        assert_eq!(s.next_alarm_at(now).unwrap(), Some(now + DAY));

        s.archive_card(card).unwrap();
        assert!(s.cards(col).unwrap().is_empty());
        assert_eq!(s.archived_cards(board).unwrap().len(), 1);
        s.restore_card(card).unwrap();
        assert_eq!(s.cards(col).unwrap().len(), 1);
    }

    #[test]
    fn card_description_is_capped_and_pages_link() {
        let (mut s, nb) = store_with_notebook();
        let page = s.create_page(nb, "Hızlı not", PageKind::Rich, "").unwrap();
        let board = s.create_board("Pano").unwrap();
        let col = s.columns(board).unwrap()[0].id;
        let card = s.create_card(col, "Kart").unwrap();
        s.update_card_text(card, "Kart", &"x".repeat(400)).unwrap();
        assert_eq!(s.card(card).unwrap().description.len(), 280);
        s.link_card_page(card, page).unwrap();
        assert_eq!(s.card(card).unwrap().page_count, 1);
        assert_eq!(s.cards_for_page(page).unwrap().len(), 1);
    }

    #[test]
    fn empty_names_are_rejected() {
        let s = Store::open_in_memory().unwrap();
        assert!(matches!(s.create_notebook("   "), Err(Error::EmptyName)));
    }

    #[test]
    fn trash_lists_restores_and_deletes() {
        let (mut s, nb) = store_with_notebook();
        let p = s.create_page(nb, "Silinecek", PageKind::Rich, "metin").unwrap();
        let b = s.create_board("Pano").unwrap();
        s.trash_page(p).unwrap();
        s.trash_board(b).unwrap();
        let t = s.trash().unwrap();
        assert_eq!(t.len(), 2);
        assert!(t.iter().any(|i| i.kind == TrashKind::Page && i.parent == "İş"));
        s.restore(TrashKind::Page, p).unwrap();
        assert_eq!(s.search("metin", 10).unwrap().len(), 1);
        s.delete_forever(TrashKind::Board, b).unwrap();
        assert!(s.trash().unwrap().is_empty());
        assert!(s.boards().unwrap().is_empty());
    }

    #[test]
    fn trashed_notebook_hides_its_pages_from_search() {
        let (mut s, nb) = store_with_notebook();
        s.create_page(nb, "Gizli", PageKind::Rich, "aranan").unwrap();
        s.trash_notebook(nb).unwrap();
        assert!(s.search("aranan", 10).unwrap().is_empty());
        assert!(s.recent_pages(10).unwrap().is_empty());
        assert_eq!(s.empty_trash().unwrap(), 1);
    }

    #[test]
    fn card_place_count_and_today() {
        let mut s = Store::open_in_memory().unwrap();
        let b = s.create_board("Pano").unwrap();
        let cols = s.columns(b).unwrap();
        let c = s.create_card(cols[1].id, "Kart").unwrap();
        s.create_card(cols[0].id, "Diğer").unwrap();
        let place = s.card_place(c).unwrap();
        assert_eq!((place.board_name.as_str(), place.column_name.as_str()), ("Pano", "In Progress"));
        assert_eq!(s.board_card_count(b).unwrap(), 2);
        s.set_alarm(c, Some(5_000)).unwrap();
        assert_eq!(s.alarms_between(0, 10_000).unwrap().len(), 1);
        assert!(s.alarms_between(6_000, 10_000).unwrap().is_empty());
        s.archive_card(c).unwrap();
        assert_eq!(s.board_card_count(b).unwrap(), 1);
    }

    #[test]
    fn attachments_can_be_removed() {
        let (mut s, nb) = store_with_notebook();
        let p = s.create_page(nb, "Ek", PageKind::Rich, "").unwrap();
        let a = s.add_attachment(p, "a.pdf", "1-a.pdf", 10).unwrap();
        assert_eq!(s.remove_attachment(a).unwrap().as_deref(), Some("1-a.pdf"));
        assert!(s.attachments(p).unwrap().is_empty());
    }
}

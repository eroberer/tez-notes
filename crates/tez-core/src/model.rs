use tez_text::PageKind;

use crate::time::Millis;

pub type Id = i64;

#[derive(Debug, Clone, PartialEq)]
pub struct Notebook {
    pub id: Id,
    pub name: String,
    pub pinned: bool,
    pub collapsed: bool,
    pub position: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageSummary {
    pub id: Id,
    pub notebook_id: Id,
    pub title: String,
    pub pinned: bool,
    pub position: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub id: Id,
    pub notebook_id: Id,
    pub title: String,
    pub kind: PageKind,
    pub body: String,
    pub pinned: bool,
    pub created_at: Millis,
    pub updated_at: Millis,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    pub id: Id,
    pub name: String,
    pub pinned: bool,
    pub position: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub id: Id,
    pub board_id: Id,
    pub name: String,
    pub position: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub id: Id,
    pub column_id: Id,
    pub title: String,
    pub description: String,
    pub alarm_at: Option<Millis>,
    pub alarm_ack_at: Option<Millis>,
    pub position: String,
    pub archived_at: Option<Millis>,
    pub created_at: Millis,
    /// Number of pages this card links to (filled by list queries).
    pub page_count: i64,
}

impl Card {
    /// The alarm time has passed and nobody has dealt with it yet.
    pub fn alarm_overdue(&self, now: Millis) -> bool {
        matches!(self.alarm_at, Some(t) if t <= now) && self.alarm_ack_at.is_none()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Backlink {
    pub source_page_id: Id,
    pub source_title: String,
    pub context: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    Page,
    Card,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub kind: HitKind,
    pub id: Id,
    pub title: String,
    /// A line from the body that matched, if any.
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub id: Id,
    pub file_name: String,
    pub stored_name: String,
    pub size: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrashKind {
    Notebook,
    Page,
    Board,
}

/// Something in the trash.
#[derive(Debug, Clone, PartialEq)]
pub struct TrashItem {
    pub kind: TrashKind,
    pub id: Id,
    pub title: String,
    /// Notebook name for pages; empty otherwise.
    pub parent: String,
    pub deleted_at: Millis,
}

/// Where a card lives.
#[derive(Debug, Clone, PartialEq)]
pub struct CardPlace {
    pub board_id: Id,
    pub board_name: String,
    pub column_id: Id,
    pub column_name: String,
}

/// Sort helper: pinned items first in Turkish alphabetical order, the rest in
/// their saved (drag-and-drop) order.
pub fn sort_pinned_first<T>(items: &mut [T], pinned: impl Fn(&T) -> bool, name: impl Fn(&T) -> &str, position: impl Fn(&T) -> &str) {
    items.sort_by(|a, b| match (pinned(a), pinned(b)) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        (true, true) => tez_text::cmp_tr(name(a), name(b)),
        (false, false) => position(a).cmp(position(b)),
    });
}

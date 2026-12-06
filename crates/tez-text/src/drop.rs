//! What to do with a file dropped onto Tez.
//!
//! `.md` files become rich pages, common text files become plain pages,
//! everything else (PDF, DOCX, images…) is attached to the page. Text files
//! bigger than `TEXT_IMPORT_LIMIT` ask before importing, since they would make
//! a huge page.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageKind {
    /// Formatted page (Markdown).
    Rich,
    /// Monospace page without formatting.
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropAction {
    NewPage(PageKind),
    Attachment,
    /// A text file that is too large to import comfortably: offer to attach it.
    AskAttachment,
}

pub const TEXT_IMPORT_LIMIT: u64 = 20 * 1024 * 1024;

const PLAIN_EXTS: &[&str] = &[
    "txt", "log", "csv", "tsv", "json", "xml", "ini", "cfg", "conf", "toml", "yaml", "yml", "sql",
];

pub fn classify_drop(file_name: &str, size: u64) -> DropAction {
    let ext = file_name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let kind = match ext.as_str() {
        "md" | "markdown" => Some(PageKind::Rich),
        e if PLAIN_EXTS.contains(&e) => Some(PageKind::Plain),
        _ => None,
    };
    match kind {
        Some(_) if size > TEXT_IMPORT_LIMIT => DropAction::AskAttachment,
        Some(k) => DropAction::NewPage(k),
        None => DropAction::Attachment,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_files() {
        assert_eq!(classify_drop("Notlar.MD", 10), DropAction::NewPage(PageKind::Rich));
        assert_eq!(classify_drop("server.log", 10), DropAction::NewPage(PageKind::Plain));
        assert_eq!(classify_drop("Teklif.pdf", 10), DropAction::Attachment);
        assert_eq!(classify_drop("README", 10), DropAction::Attachment);
        assert_eq!(classify_drop("huge.log", TEXT_IMPORT_LIMIT + 1), DropAction::AskAttachment);
    }
}

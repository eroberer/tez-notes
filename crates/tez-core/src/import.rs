//! Reading dropped text files.

use std::path::Path;

use encoding_rs::Encoding;
use tez_text::{classify_drop, DropAction};

use crate::Result;

/// Decode file bytes to text. Handles UTF-8 (with or without BOM), UTF-16
/// with BOM, and legacy encodings such as Windows-1254 (old Turkish files).
pub fn decode_text(bytes: &[u8]) -> String {
    if let Some((enc, bom_len)) = Encoding::for_bom(bytes) {
        return enc.decode_without_bom_handling(&bytes[bom_len..]).0.into_owned();
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    let mut det = chardetng::EncodingDetector::new();
    det.feed(bytes, true);
    let enc = det.guess(Some(b"tr"), true);
    enc.decode_without_bom_handling(bytes).0.into_owned()
}

/// What a dropped file becomes, plus the decoded text for new pages.
pub enum Dropped {
    /// Title (file name without extension) and text.
    Page { title: String, kind: tez_text::PageKind, text: String },
    Attachment,
    AskAttachment,
}

pub fn read_dropped(path: &Path) -> Result<Dropped> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let size = std::fs::metadata(path)?.len();
    Ok(match classify_drop(&name, size) {
        DropAction::NewPage(kind) => {
            let text = decode_text(&std::fs::read(path)?);
            let title = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(name);
            Dropped::Page { title, kind, text }
        }
        DropAction::Attachment => Dropped::Attachment,
        DropAction::AskAttachment => Dropped::AskAttachment,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_windows_1254() {
        // "Şeker ığdır" in Windows-1254.
        let (bytes, _, _) = encoding_rs::WINDOWS_1254.encode("Şeker ığdır, çay ve börek için güzel bir gün");
        assert_eq!(decode_text(&bytes), "Şeker ığdır, çay ve börek için güzel bir gün");
    }

    #[test]
    fn decodes_utf8_with_bom() {
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend("Merhaba".as_bytes());
        assert_eq!(decode_text(&b), "Merhaba");
    }
}

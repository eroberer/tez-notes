//! `[[Page title]]` links inside page text.
//!
//! A link is `[[target]]` or `[[target|label]]` on a single line. Targets are
//! matched to page titles case-insensitively (with `fold`) by the data layer.

use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiLink {
    /// The page title the link points to, trimmed.
    pub target: String,
    /// Text to show instead of the title, if given with `|`.
    pub label: Option<String>,
    /// Byte range of the whole `[[...]]` in the source text.
    pub range: Range<usize>,
}

/// Find all `[[...]]` links in `text`.
pub fn parse_wiki_links(text: &str) -> Vec<WikiLink> {
    let mut links = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'[' && bytes[i + 1] == b'[' {
            let inner_start = i + 2;
            let mut j = inner_start;
            let mut found = None;
            while j + 1 < bytes.len() {
                match bytes[j] {
                    b'\n' => break,
                    b'[' if bytes[j + 1] == b'[' => break,
                    b']' if bytes[j + 1] == b']' => {
                        found = Some(j);
                        break;
                    }
                    _ => j += 1,
                }
            }
            if let Some(end) = found {
                let inner = &text[inner_start..end];
                let (target, label) = match inner.split_once('|') {
                    Some((t, l)) => (t.trim(), Some(l.trim().to_string()).filter(|l| !l.is_empty())),
                    None => (inner.trim(), None),
                };
                if !target.is_empty() {
                    links.push(WikiLink { target: target.to_string(), label, range: i..end + 2 });
                }
                i = end + 2;
                continue;
            }
            i = inner_start;
            continue;
        }
        i += 1;
    }
    links
}

/// The line around a link, shortened to about `max` characters, for the
/// backlinks panel.
pub fn link_context(text: &str, range: Range<usize>, max: usize) -> String {
    let line_start = text[..range.start].rfind('\n').map_or(0, |p| p + 1);
    let line_end = text[range.end..].find('\n').map_or(text.len(), |p| range.end + p);
    let line = text[line_start..line_end].trim();
    if line.chars().count() <= max {
        return line.to_string();
    }
    // Keep the link visible: center the window on it.
    let link_pos = text[line_start..range.start].trim_start().chars().count();
    let total = line.chars().count();
    let start = link_pos.saturating_sub(max / 3).min(total.saturating_sub(max));
    let mut s: String = line.chars().skip(start).take(max).collect();
    if start > 0 {
        s.insert(0, '…');
    }
    if start + max < total {
        s.push('…');
    }
    s
}

/// A block that is only an image: `![alt](src)`. Returns (alt, src).
pub fn image_ref(text: &str) -> Option<(&str, &str)> {
    let t = text.trim();
    let rest = t.strip_prefix("![")?;
    let close = rest.find("](")?;
    let (alt, src) = (&rest[..close], &rest[close + 2..]);
    let src = src.strip_suffix(')')?;
    (!src.is_empty() && !src.contains(['(', ')', '\n']) && !alt.contains('\n')).then_some((alt, src.trim()))
}

/// Markdown for an image: brackets in the alt text and spaces in the path
/// are escaped so the line parses back.
pub fn image_markdown(alt: &str, src: &str) -> String {
    let alt: String = alt.chars().filter(|c| !matches!(c, '[' | ']' | '\n')).collect();
    format!("![{alt}]({})", src.replace(' ', "%20"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_links_and_labels() {
        let t = "See [[Kanban veri modeli]] and [[Toplantı notları|dünkü toplantı]].";
        let links = parse_wiki_links(t);
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].target, "Kanban veri modeli");
        assert_eq!(links[0].label, None);
        assert_eq!(&t[links[0].range.clone()], "[[Kanban veri modeli]]");
        assert_eq!(links[1].target, "Toplantı notları");
        assert_eq!(links[1].label.as_deref(), Some("dünkü toplantı"));
    }

    #[test]
    fn ignores_broken_and_empty_links() {
        assert!(parse_wiki_links("[[open only").is_empty());
        assert!(parse_wiki_links("[[  ]]").is_empty());
        assert!(parse_wiki_links("[[line\nbreak]]").is_empty());
        let l = parse_wiki_links("[[a [[b]]");
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].target, "b");
    }

    #[test]
    fn context_is_the_line() {
        let t = "First line\nUse [[Hızlı not]] for the demo.\nLast";
        let l = &parse_wiki_links(t)[0];
        assert_eq!(link_context(t, l.range.clone(), 120), "Use [[Hızlı not]] for the demo.");
    }

    #[test]
    fn long_context_is_shortened_around_link() {
        let t = format!("{} [[Hedef]] {}", "a".repeat(200), "b".repeat(200));
        let l = &parse_wiki_links(&t)[0];
        let c = link_context(&t, l.range.clone(), 60);
        assert!(c.contains("[[Hedef]]"));
        assert!(c.starts_with('…') && c.ends_with('…'));
    }

    #[test]
    fn images() {
        assert_eq!(image_ref("![Ekran](attachments/1-a.png)"), Some(("Ekran", "attachments/1-a.png")));
        assert_eq!(image_ref("  ![](x.png) "), Some(("", "x.png")));
        assert_eq!(image_ref("metin ![a](x.png)"), None);
        assert_eq!(image_ref("![a](x.png) sonra"), None);
        assert_eq!(image_ref("![a]()"), None);
        let md = image_markdown("a [b]", "attachments/1 x.png");
        assert_eq!(md, "![a b](attachments/1%20x.png)");
        assert!(image_ref(&md).is_some());
    }
}

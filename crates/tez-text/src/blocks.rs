//! Page bodies as a list of blocks, read from and written back to Markdown.
//!
//! The editor works on blocks; the database stores Markdown. `parse` and
//! `to_markdown` convert between the two. Anything the editor has no block
//! for (tables, rules, HTML) is kept as a `Raw` block and written back as is,
//! so opening and saving a page never loses text.

/// What kind of block a piece of text is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    /// Heading level 1–3.
    Heading(u8),
    Bullet,
    Numbered,
    /// A to-do item; `true` when checked.
    Todo(bool),
    Quote,
    /// Fenced code; the string is the language after the fence (may be empty).
    Code(String),
    /// Markdown the editor shows as plain text and writes back unchanged.
    Raw,
}

impl BlockKind {
    /// Bullet, numbered and to-do items.
    pub fn is_list(&self) -> bool {
        matches!(self, BlockKind::Bullet | BlockKind::Numbered | BlockKind::Todo(_))
    }

    /// Whether the text of this block may contain line breaks.
    pub fn allows_newlines(&self) -> bool {
        matches!(self, BlockKind::Paragraph | BlockKind::Quote | BlockKind::Code(_) | BlockKind::Raw)
    }

    /// Code and raw blocks: text typed into them is never turned into
    /// formatting.
    pub fn is_literal(&self) -> bool {
        matches!(self, BlockKind::Code(_) | BlockKind::Raw)
    }
}

/// One block of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    /// Nesting depth of list items (0 = top level). Always 0 for other kinds.
    pub indent: u8,
    /// The block's text without its Markdown marker (`# `, `- [ ] `, ...).
    pub text: String,
}

/// Deepest list nesting the editor creates.
pub const MAX_INDENT: u8 = 6;

impl Block {
    pub fn new(kind: BlockKind, text: impl Into<String>) -> Self {
        Self { kind, indent: 0, text: text.into() }
    }

    pub fn paragraph(text: impl Into<String>) -> Self {
        Self::new(BlockKind::Paragraph, text)
    }
}

/// Split Markdown into blocks. Always returns at least one block.
pub fn parse(md: &str) -> Vec<Block> {
    let lines: Vec<&str> = md.lines().collect();
    let mut blocks: Vec<Block> = Vec::new();
    // True when the previous line was blank, so a paragraph line starts a
    // new block instead of continuing the last one.
    let mut after_blank = true;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.trim().is_empty() {
            after_blank = true;
            i += 1;
            continue;
        }

        // Fenced code: ``` or longer, up to a closing fence of the same length.
        if let Some((fence, lang)) = code_fence(line) {
            let mut body = Vec::new();
            i += 1;
            while i < lines.len() && !is_closing_fence(lines[i], fence) {
                body.push(lines[i]);
                i += 1;
            }
            i += 1; // the closing fence (or past the end)
            blocks.push(Block::new(BlockKind::Code(lang.to_string()), body.join("\n")));
            after_blank = false;
            continue;
        }

        // Tables and other line-based Markdown the editor doesn't model.
        if is_raw_line(line) {
            let mut body = vec![line];
            i += 1;
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                body.push(lines[i]);
                i += 1;
            }
            blocks.push(Block::new(BlockKind::Raw, body.join("\n")));
            after_blank = false;
            continue;
        }

        if let Some(b) = block_from_line(line) {
            if b.kind == BlockKind::Quote {
                if let Some(prev) = blocks.last_mut() {
                    if prev.kind == BlockKind::Quote && !after_blank {
                        prev.text.push('\n');
                        prev.text.push_str(&b.text);
                        i += 1;
                        continue;
                    }
                }
            }
            blocks.push(b);
            after_blank = false;
            i += 1;
            continue;
        }

        // Paragraph text; consecutive lines form one paragraph.
        let text = unescape_line(line);
        match blocks.last_mut() {
            Some(prev) if prev.kind == BlockKind::Paragraph && !after_blank => {
                prev.text.push('\n');
                prev.text.push_str(&text);
            }
            _ => blocks.push(Block::paragraph(text)),
        }
        after_blank = false;
        i += 1;
    }
    if blocks.is_empty() {
        blocks.push(Block::paragraph(""));
    }
    blocks
}

/// Write blocks back as Markdown. Empty paragraphs are dropped (Markdown has
/// no way to keep them); a document of only empty paragraphs becomes "".
pub fn to_markdown(blocks: &[Block]) -> String {
    let mut out = String::new();
    let mut prev: Option<&Block> = None;
    // Numbering per indent level for the current run of numbered items.
    let mut numbers: Vec<usize> = Vec::new();
    for b in blocks {
        if b.kind == BlockKind::Paragraph && b.text.trim().is_empty() {
            continue;
        }
        if let Some(p) = prev {
            let tight = p.kind.is_list() && b.kind.is_list();
            out.push_str(if tight { "\n" } else { "\n\n" });
        }
        if !b.kind.is_list() {
            numbers.clear();
        }
        let pad = "  ".repeat(b.indent as usize);
        match &b.kind {
            BlockKind::Paragraph => {
                let lines: Vec<String> = b.text.split('\n').map(escape_line).collect();
                out.push_str(&lines.join("\n"));
            }
            BlockKind::Heading(level) => {
                out.push_str(&"#".repeat((*level).clamp(1, 3) as usize));
                out.push(' ');
                out.push_str(&b.text);
            }
            BlockKind::Bullet => {
                out.push_str(&pad);
                out.push_str("- ");
                out.push_str(&b.text);
            }
            BlockKind::Todo(done) => {
                out.push_str(&pad);
                out.push_str(if *done { "- [x] " } else { "- [ ] " });
                out.push_str(&b.text);
            }
            BlockKind::Numbered => {
                let depth = b.indent as usize;
                numbers.truncate(depth + 1);
                while numbers.len() <= depth {
                    numbers.push(0);
                }
                numbers[depth] += 1;
                out.push_str(&pad);
                out.push_str(&format!("{}. ", numbers[depth]));
                out.push_str(&b.text);
            }
            BlockKind::Quote => {
                let lines: Vec<String> =
                    b.text.split('\n').map(|l| if l.is_empty() { ">".to_string() } else { format!("> {l}") }).collect();
                out.push_str(&lines.join("\n"));
            }
            BlockKind::Code(lang) => {
                let fence = "`".repeat(longest_backtick_run(&b.text).max(2) + 1);
                out.push_str(&fence);
                out.push_str(lang);
                out.push('\n');
                if !b.text.is_empty() {
                    out.push_str(&b.text);
                    out.push('\n');
                }
                out.push_str(&fence);
            }
            BlockKind::Raw => out.push_str(&b.text),
        }
        // Keep numbering going across a nested bullet inside a numbered list,
        // reset deeper levels when a shallower item follows.
        if b.kind.is_list() && b.kind != BlockKind::Numbered {
            numbers.truncate(b.indent as usize);
        }
        prev = Some(b);
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// The number shown before each numbered item (`None` for other blocks).
/// Same rules as `to_markdown`: runs restart after any non-list block, and
/// each nesting level counts on its own.
pub fn list_numbers(blocks: &[Block]) -> Vec<Option<usize>> {
    let mut numbers: Vec<usize> = Vec::new();
    let mut out = Vec::with_capacity(blocks.len());
    for b in blocks {
        if b.kind == BlockKind::Paragraph && b.text.trim().is_empty() {
            // Dropped when saving, so it doesn't break the run either.
            out.push(None);
            continue;
        }
        if !b.kind.is_list() {
            numbers.clear();
            out.push(None);
            continue;
        }
        let depth = b.indent as usize;
        if b.kind == BlockKind::Numbered {
            numbers.truncate(depth + 1);
            while numbers.len() <= depth {
                numbers.push(0);
            }
            numbers[depth] += 1;
            out.push(Some(numbers[depth]));
        } else {
            numbers.truncate(depth);
            out.push(None);
        }
    }
    out
}

/// Parse a single line as a heading, list item or quote. Used by `parse` and
/// by paste.
fn block_from_line(line: &str) -> Option<Block> {
    let spaces = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[spaces..];
    let indent = ((spaces / 2) as u8).min(MAX_INDENT);

    if spaces == 0 {
        for level in (1..=3u8).rev() {
            let marker = "#".repeat(level as usize);
            if let Some(t) = rest.strip_prefix(&marker) {
                if let Some(t) = t.strip_prefix(' ') {
                    return Some(Block::new(BlockKind::Heading(level), t.trim_end()));
                }
                if t.is_empty() {
                    return Some(Block::new(BlockKind::Heading(level), ""));
                }
            }
        }
        if let Some(t) = rest.strip_prefix("> ") {
            return Some(Block::new(BlockKind::Quote, t));
        }
        if rest == ">" {
            return Some(Block::new(BlockKind::Quote, ""));
        }
    }

    for bullet in ["- ", "* ", "+ "] {
        if let Some(t) = rest.strip_prefix(bullet) {
            let (kind, t) = if let Some(t) = t.strip_prefix("[ ] ") {
                (BlockKind::Todo(false), t)
            } else if let Some(t) = t.strip_prefix("[x] ").or_else(|| t.strip_prefix("[X] ")) {
                (BlockKind::Todo(true), t)
            } else if t == "[ ]" {
                (BlockKind::Todo(false), "")
            } else if t == "[x]" || t == "[X]" {
                (BlockKind::Todo(true), "")
            } else {
                (BlockKind::Bullet, t)
            };
            return Some(Block { kind, indent, text: t.to_string() });
        }
    }
    if rest == "-" || rest == "*" {
        return Some(Block { kind: BlockKind::Bullet, indent, text: String::new() });
    }

    let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if (1..=9).contains(&digits) {
        let after = &rest[digits..];
        if let Some(t) = after.strip_prefix(". ").or_else(|| after.strip_prefix(") ")) {
            return Some(Block { kind: BlockKind::Numbered, indent, text: t.to_string() });
        }
    }
    None
}

fn code_fence(line: &str) -> Option<(usize, &str)> {
    let t = line.trim_start();
    if line.len() - t.len() > 3 {
        return None;
    }
    let n = t.bytes().take_while(|&b| b == b'`').count();
    if n < 3 {
        return None;
    }
    let lang = t[n..].trim();
    if lang.contains('`') {
        return None;
    }
    Some((n, lang))
}

fn is_closing_fence(line: &str, open: usize) -> bool {
    let t = line.trim();
    let n = t.bytes().take_while(|&b| b == b'`').count();
    n >= open && n == t.len()
}

fn longest_backtick_run(s: &str) -> usize {
    let mut best = 0;
    let mut run = 0;
    for b in s.bytes() {
        if b == b'`' {
            run += 1;
            best = best.max(run);
        } else {
            run = 0;
        }
    }
    best
}

/// Lines kept verbatim: tables, thematic breaks.
fn is_raw_line(line: &str) -> bool {
    let t = line.trim();
    if t.starts_with('|') {
        return true;
    }
    let compact: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    compact.len() >= 3
        && (compact.chars().all(|c| c == '-') || compact.chars().all(|c| c == '*') || compact.chars().all(|c| c == '_'))
}

/// A paragraph line that would otherwise be read back as a heading, list
/// item, quote, fence or table gets a leading backslash.
fn escape_line(line: &str) -> String {
    let needs = block_from_line(line).is_some() || code_fence(line).is_some() || is_raw_line(line) || line.starts_with('\\');
    if needs && !line.trim().is_empty() {
        format!("\\{line}")
    } else {
        line.to_string()
    }
}

fn unescape_line(line: &str) -> String {
    match line.strip_prefix('\\') {
        Some(rest) if block_from_line(rest).is_some() || code_fence(rest).is_some() || is_raw_line(rest) || rest.starts_with('\\') => {
            rest.to_string()
        }
        _ => line.to_string(),
    }
}

/// Markdown typed at the start of a paragraph that turns it into another
/// kind of block: returns the new kind and how many bytes of marker to remove.
/// `before_cursor` is the paragraph text up to the cursor, just after a space
/// was typed.
pub fn shortcut(before_cursor: &str) -> Option<(BlockKind, usize)> {
    let kind = match before_cursor {
        "# " => BlockKind::Heading(1),
        "## " => BlockKind::Heading(2),
        "### " => BlockKind::Heading(3),
        "- " | "* " | "+ " => BlockKind::Bullet,
        "1. " | "1) " => BlockKind::Numbered,
        "[] " | "[ ] " | "- [ ] " | "- [] " => BlockKind::Todo(false),
        "[x] " | "- [x] " => BlockKind::Todo(true),
        "> " => BlockKind::Quote,
        _ => return None,
    };
    Some((kind, before_cursor.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(md: &str) {
        let blocks = parse(md);
        assert_eq!(to_markdown(&blocks), md, "blocks: {blocks:#?}");
    }

    #[test]
    fn parses_block_kinds() {
        let md = "# Title\n\nSome text\nsecond line\n\n- one\n- [ ] todo\n- [x] done\n  - nested\n1. first\n2. second\n\n> quote\n> more\n\n```rust\nfn main() {}\n```\n";
        let b = parse(md);
        let kinds: Vec<_> = b.iter().map(|b| (b.kind.clone(), b.indent)).collect();
        assert_eq!(
            kinds,
            vec![
                (BlockKind::Heading(1), 0),
                (BlockKind::Paragraph, 0),
                (BlockKind::Bullet, 0),
                (BlockKind::Todo(false), 0),
                (BlockKind::Todo(true), 0),
                (BlockKind::Bullet, 1),
                (BlockKind::Numbered, 0),
                (BlockKind::Numbered, 0),
                (BlockKind::Quote, 0),
                (BlockKind::Code("rust".into()), 0),
            ]
        );
        assert_eq!(b[1].text, "Some text\nsecond line");
        assert_eq!(b[8].text, "quote\nmore");
        assert_eq!(b[9].text, "fn main() {}");
        round_trip(md);
    }

    #[test]
    fn keeps_tables_and_rules_verbatim() {
        let md = "| a | b |\n| --- | --- |\n| 1 | 2 |\n\n---\n\nafter\n";
        let b = parse(md);
        assert_eq!(b[0].kind, BlockKind::Raw);
        assert_eq!(b[1].kind, BlockKind::Raw);
        round_trip(md);
    }

    #[test]
    fn seed_pages_round_trip() {
        round_trip("This notebook is a sample.\n\n- [ ] Create a page (Ctrl N)\n- [ ] Link: [[Shortcuts]]\n");
        round_trip("| Shortcut | Action |\n| --- | --- |\n| Ctrl N | New page |\n");
    }

    #[test]
    fn escapes_paragraph_lines_that_look_like_markup() {
        let blocks = vec![Block::paragraph("# not a heading\n- not a list\n\\ backslash")];
        let md = to_markdown(&blocks);
        assert_eq!(md, "\\# not a heading\n\\- not a list\n\\\\ backslash\n");
        assert_eq!(parse(&md), blocks);
    }

    #[test]
    fn code_with_backticks_gets_longer_fence() {
        let blocks = vec![Block::new(BlockKind::Code(String::new()), "```\ninner\n```")];
        let md = to_markdown(&blocks);
        assert!(md.starts_with("````\n"));
        assert_eq!(parse(&md), blocks);
    }

    #[test]
    fn renumbers_lists() {
        let md = "3. a\n7. b\n";
        assert_eq!(to_markdown(&parse(md)), "1. a\n2. b\n");
        let nested = vec![
            Block { kind: BlockKind::Numbered, indent: 0, text: "a".into() },
            Block { kind: BlockKind::Numbered, indent: 1, text: "a1".into() },
            Block { kind: BlockKind::Numbered, indent: 1, text: "a2".into() },
            Block { kind: BlockKind::Numbered, indent: 0, text: "b".into() },
            Block { kind: BlockKind::Numbered, indent: 1, text: "b1".into() },
        ];
        assert_eq!(to_markdown(&nested), "1. a\n  1. a1\n  2. a2\n2. b\n  1. b1\n");
    }

    #[test]
    fn list_numbers_match_markdown() {
        let b = parse("1. a\n  1. a1\n  2. a2\n2. b\n- x\n1. c\n\npara\n\n1. d\n");
        let n = list_numbers(&b);
        assert_eq!(n, vec![Some(1), Some(1), Some(2), Some(2), None, Some(1), None, Some(1)]);
    }

    #[test]
    fn empty_documents() {
        assert_eq!(parse(""), vec![Block::paragraph("")]);
        assert_eq!(to_markdown(&[Block::paragraph(""), Block::paragraph("  ")]), "");
    }

    #[test]
    fn shortcuts() {
        assert_eq!(shortcut("## "), Some((BlockKind::Heading(2), 3)));
        assert_eq!(shortcut("[] "), Some((BlockKind::Todo(false), 3)));
        assert_eq!(shortcut("1. "), Some((BlockKind::Numbered, 3)));
        assert_eq!(shortcut("#"), None);
        assert_eq!(shortcut("a "), None);
    }
}

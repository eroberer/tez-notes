//! Inline Markdown inside a block, for display: `**bold**`, `*italic*`,
//! `~~strike~~`, `==highlight==`, `` `code` ``, `[[page]]` and
//! `[label](url)`. The editor shows the markers (dimmed) and styles the text
//! between them, so cursor offsets stay equal to offsets in the Markdown.

use std::ops::Range;

use crate::links::parse_wiki_links;

/// Styles that apply to a stretch of text. Several can be on at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InlineStyle {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub highlight: bool,
    pub code: bool,
    /// A `[[page]]` link target.
    pub wiki_link: bool,
    /// The label of a `[label](url)` link.
    pub link: bool,
    /// Markdown syntax characters (`**`, `[[`, `](url)` ...).
    pub marker: bool,
    /// `<u>underlined</u>` text (HTML tags are allowed in Markdown).
    pub underline: bool,
}

const BOLD: u16 = 1;
const ITALIC: u16 = 2;
const STRIKE: u16 = 4;
const HIGHLIGHT: u16 = 8;
const CODE: u16 = 16;
const WIKI: u16 = 32;
const LINK: u16 = 64;
const MARKER: u16 = 128;
const UNDERLINE: u16 = 256;

/// Split `text` into consecutive runs with their styles. The runs cover the
/// whole text and break only on char boundaries.
pub fn inline_runs(text: &str) -> Vec<(Range<usize>, InlineStyle)> {
    let bytes = text.as_bytes();
    let mut flags = vec![0u16; bytes.len()];
    // Bytes that belong to code spans or links and are not scanned for
    // emphasis.
    let mut taken = vec![false; bytes.len()];

    // `code`
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            if let Some(len) = text[i + 1..].find(['`', '\n']) {
                let close = i + 1 + len;
                if bytes[close] == b'`' && close > i + 1 {
                    mark(&mut flags, i..i + 1, MARKER);
                    mark(&mut flags, i + 1..close, CODE);
                    mark(&mut flags, close..close + 1, MARKER);
                    taken[i..=close].iter_mut().for_each(|t| *t = true);
                    i = close + 1;
                    continue;
                }
            }
        }
        i += 1;
    }

    // [[page]]
    for l in parse_wiki_links(text) {
        if taken[l.range.start] {
            continue;
        }
        let r = l.range.clone();
        mark(&mut flags, r.start..r.start + 2, MARKER);
        mark(&mut flags, r.start + 2..r.end - 2, WIKI);
        mark(&mut flags, r.end - 2..r.end, MARKER);
        taken[r].iter_mut().for_each(|t| *t = true);
    }

    // [label](url)
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' && !taken[i] {
            if let Some(close) = text[i + 1..].find(']').map(|n| i + 1 + n) {
                let label_ok = close > i + 1 && !text[i + 1..close].contains(['\n', '[']);
                if label_ok && bytes.get(close + 1) == Some(&b'(') {
                    if let Some(end) = text[close + 2..].find(')').map(|n| close + 2 + n) {
                        if !text[close + 2..end].contains([' ', '\n']) && end > close + 2 {
                            // `![alt](src)`: the `!` is syntax too.
                            let start = if i > 0 && bytes[i - 1] == b'!' && !taken[i - 1] { i - 1 } else { i };
                            mark(&mut flags, start..i + 1, MARKER);
                            mark(&mut flags, i + 1..close, LINK);
                            mark(&mut flags, close..end + 1, MARKER);
                            // The label can still be bold etc.; the URL can't.
                            taken[close..=end].iter_mut().for_each(|t| *t = true);
                            taken[i] = true;
                            i = end + 1;
                            continue;
                        }
                    }
                }
            }
        }
        i += 1;
    }

    // <u>underline</u>, on one line.
    let mut i = 0;
    while let Some(open) = text[i..].find("<u>").map(|n| i + n) {
        if taken[open] {
            i = open + 3;
            continue;
        }
        let Some(close) = text[open + 3..].find("</u>").map(|n| open + 3 + n) else { break };
        if text[open + 3..close].contains('\n') {
            i = open + 3;
            continue;
        }
        mark(&mut flags, open..open + 3, MARKER);
        mark(&mut flags, open + 3..close, UNDERLINE);
        mark(&mut flags, close..close + 4, MARKER);
        taken[open..open + 3].iter_mut().for_each(|t| *t = true);
        taken[close..close + 4].iter_mut().for_each(|t| *t = true);
        i = close + 4;
    }

    for (delim, style) in [("**", BOLD), ("__", BOLD), ("~~", STRIKE), ("==", HIGHLIGHT)] {
        pair(text, &mut flags, &mut taken, delim, style);
    }
    for (delim, style) in [("*", ITALIC), ("_", ITALIC)] {
        pair(text, &mut flags, &mut taken, delim, style);
    }

    // Group equal flags into runs.
    let mut runs: Vec<(Range<usize>, InlineStyle)> = Vec::new();
    for (i, c) in text.char_indices() {
        let f = flags[i];
        let end = i + c.len_utf8();
        match runs.last_mut() {
            Some((r, s)) if *s == style_of(f) => r.end = end,
            _ => runs.push((i..end, style_of(f))),
        }
    }
    runs
}

fn style_of(f: u16) -> InlineStyle {
    InlineStyle {
        bold: f & BOLD != 0,
        italic: f & ITALIC != 0,
        strike: f & STRIKE != 0,
        highlight: f & HIGHLIGHT != 0,
        code: f & CODE != 0,
        wiki_link: f & WIKI != 0,
        link: f & LINK != 0,
        marker: f & MARKER != 0,
        underline: f & UNDERLINE != 0,
    }
}

fn mark(flags: &mut [u16], r: Range<usize>, f: u16) {
    flags[r].iter_mut().for_each(|x| *x |= f);
}

/// Pair up `delim` occurrences on the same line: an opener is followed by a
/// non-space, a closer is preceded by one.
fn pair(text: &str, flags: &mut [u16], taken: &mut [bool], delim: &str, style: u16) {
    let bytes = text.as_bytes();
    let d = delim.len();
    let single = d == 1;
    let db = delim.as_bytes()[0];
    // A single `*` that is part of a run like `**` isn't an italic marker.
    let free_at = |i: usize, taken: &[bool]| -> bool {
        if i + d > bytes.len() || &bytes[i..i + d] != delim.as_bytes() || taken[i..i + d].iter().any(|&t| t) {
            return false;
        }
        if single {
            let before = i > 0 && bytes[i - 1] == db && !taken[i - 1];
            let after = i + 1 < bytes.len() && bytes[i + 1] == db && !taken[i + 1];
            if before || after {
                return false;
            }
        }
        true
    };
    let mut i = 0;
    while i < bytes.len() {
        if !free_at(i, taken) {
            i += 1;
            continue;
        }
        let next = text[i + d..].chars().next();
        if next.is_none_or(|c| c.is_whitespace()) {
            i += d;
            continue;
        }
        // `_` inside a word (snake_case) is not emphasis.
        if db == b'_' && i > 0 && text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric()) {
            i += d;
            continue;
        }
        let mut j = i + d;
        let mut found = None;
        while j < bytes.len() && bytes[j] != b'\n' {
            if free_at(j, taken) && j > i + d {
                let prev = text[..j].chars().next_back();
                let after_ok = db != b'_' || text[j + d..].chars().next().is_none_or(|c| !c.is_alphanumeric());
                if prev.is_some_and(|c| !c.is_whitespace()) && after_ok {
                    found = Some(j);
                    break;
                }
            }
            j += 1;
        }
        match found {
            Some(close) => {
                mark(flags, i..i + d, MARKER);
                mark(flags, i + d..close, style);
                mark(flags, close..close + d, MARKER);
                taken[i..i + d].iter_mut().for_each(|t| *t = true);
                taken[close..close + d].iter_mut().for_each(|t| *t = true);
                i = close + d;
            }
            None => i += d,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Render runs as a compact string: styled text in brackets with a
    /// style letter, markers dropped.
    fn show(text: &str) -> String {
        let mut out = String::new();
        for (r, s) in inline_runs(text) {
            if s.marker {
                continue;
            }
            let mut tag = String::new();
            for (on, c) in [
                (s.bold, 'b'),
                (s.italic, 'i'),
                (s.strike, 's'),
                (s.highlight, 'h'),
                (s.code, 'c'),
                (s.wiki_link, 'w'),
                (s.link, 'l'),
                (s.underline, 'u'),
            ] {
                if on {
                    tag.push(c);
                }
            }
            if tag.is_empty() {
                out.push_str(&text[r]);
            } else {
                out.push_str(&format!("<{tag}:{}>", &text[r]));
            }
        }
        out
    }

    #[test]
    fn emphasis() {
        assert_eq!(show("a **bold** and *it* b"), "a <b:bold> and <i:it> b");
        assert_eq!(show("**bold *both* x**"), "<b:bold ><bi:both><b: x>");
        assert_eq!(show("~~gone~~ ==hi=="), "<s:gone> <h:hi>");
        assert_eq!(show("2 * 3 * 4"), "2 * 3 * 4");
        assert_eq!(show("snake_case_name"), "snake_case_name");
        assert_eq!(show("**unclosed"), "**unclosed");
    }

    #[test]
    fn code_and_links() {
        assert_eq!(show("run `a **b**` now"), "run <c:a **b**> now");
        assert_eq!(show("see [[Kısayollar]] and [site](https://x.y)"), "see <w:Kısayollar> and <l:site>");
        assert_eq!(show("![resim](a.png)"), "<l:resim>");
        assert_eq!(show("[not a link] (x)"), "[not a link] (x)");
    }

    #[test]
    fn runs_cover_text() {
        let t = "ışık **çok** _güzel_ [[Ö]]";
        let runs = inline_runs(t);
        assert_eq!(runs.first().unwrap().0.start, 0);
        assert_eq!(runs.last().unwrap().0.end, t.len());
        for w in runs.windows(2) {
            assert_eq!(w[0].0.end, w[1].0.start);
        }
    }

    #[test]
    fn underline_tags() {
        assert_eq!(show("a <u>b</u> c"), "a <u:b> c");
        assert_eq!(show("<u>no close"), "<u>no close");
    }
}

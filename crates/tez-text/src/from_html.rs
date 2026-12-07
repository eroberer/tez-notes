//! HTML from the clipboard (Word, Outlook, browsers) to Markdown, so pasted
//! text keeps its headings, lists, bold/italic/underline, links and tables.
//! Not a full HTML parser: unknown tags are dropped and their text kept.

/// Convert an HTML fragment (or a Windows "HTML Format" clipboard payload)
/// to Markdown. Returns an empty string when there is no text.
pub fn html_to_markdown(html: &str) -> String {
    let html = fragment(html);
    let mut c = Converter::default();
    let mut i = 0;
    let b = html.as_bytes();
    while i < b.len() {
        if b[i] == b'<' {
            if html[i..].starts_with("<!--") {
                i = html[i..].find("-->").map(|e| i + e + 3).unwrap_or(b.len());
                continue;
            }
            let end = tag_end(b, i);
            c.tag(&html[i + 1..end.saturating_sub(1).max(i + 1)]);
            i = end;
        } else {
            let end = html[i..].find('<').map(|e| i + e).unwrap_or(b.len());
            c.text(&decode_entities(&html[i..end]));
            i = end;
        }
    }
    c.finish()
}

/// True if the HTML has formatting worth keeping (headings, lists, bold,
/// tables, links). Code editors put colored `<span>`s on the clipboard;
/// those paste better as plain text.
pub fn has_formatting(html: &str) -> bool {
    let h = fragment(html).to_ascii_lowercase().replace(' ', "");
    [
        "<h1", "<h2", "<h3", "<h4", "<ul", "<ol", "<li", "<table", "<b>", "<bstyle", "<bclass", "<strong", "<i>", "<em", "<u>", "mso-list",
        "font-weight:bold", "font-weight:700", "font-style:italic", "<ahref", "<blockquote",
    ]
    .iter()
    .any(|t| h.contains(t))
}

/// Windows puts a header before the HTML and marks the copied part.
fn fragment(html: &str) -> &str {
    if let (Some(s), Some(e)) = (html.find("<!--StartFragment-->"), html.find("<!--EndFragment-->")) {
        if s < e {
            return &html[s + "<!--StartFragment-->".len()..e];
        }
    }
    match html.find('<') {
        Some(s) if html.starts_with("Version:") => &html[s..],
        _ => html,
    }
}

/// Index just past the `>` that closes the tag at `start`, skipping `>`
/// inside quoted attribute values.
fn tag_end(b: &[u8], start: usize) -> usize {
    let mut quote = None;
    let mut i = start + 1;
    while i < b.len() {
        match (quote, b[i]) {
            (None, b'"' | b'\'') => quote = Some(b[i]),
            (Some(q), c) if c == q => quote = None,
            (None, b'>') => return i + 1,
            _ => {}
        }
        i += 1;
    }
    b.len()
}

pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let semi = rest[..rest.len().min(12)].find(';');
        let decoded = semi.and_then(|semi| {
            let name = &rest[1..semi];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "ndash" => Some('–'),
                "mdash" => Some('—'),
                "hellip" => Some('…'),
                "lsquo" => Some('‘'),
                "rsquo" => Some('’'),
                "ldquo" => Some('“'),
                "rdquo" => Some('”'),
                "bull" | "middot" => Some('·'),
                _ => {
                    let n = name.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code).map(|c| if c == '\u{a0}' { ' ' } else { c })
                }
            }?;
            Some((ch, semi + 1))
        });
        match decoded {
            Some((ch, len)) => {
                out.push(ch);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.replace('\u{a0}', " ")
}

fn attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let lower = attrs.to_ascii_lowercase();
    let mut from = 0;
    while let Some(p) = lower[from..].find(name) {
        let at = from + p;
        let before_ok = at == 0 || !lower.as_bytes()[at - 1].is_ascii_alphanumeric() && lower.as_bytes()[at - 1] != b'-';
        let after = lower[at + name.len()..].trim_start();
        if before_ok && after.starts_with('=') {
            let v_start = attrs.len() - after.len() + 1;
            let v = attrs[v_start..].trim_start();
            return Some(match v.as_bytes().first() {
                Some(&q @ (b'"' | b'\'')) => v[1..].split(q as char).next().unwrap_or(""),
                _ => v.split(|c: char| c.is_whitespace() || c == '>').next().unwrap_or(""),
            });
        }
        from = at + name.len();
    }
    None
}

#[derive(Default)]
struct Converter {
    /// Finished blocks: (markdown, is a list item or table row).
    blocks: Vec<(String, bool)>,
    /// Text of the block being built.
    line: String,
    /// Prefix of the block being built (`# `, `- `, `> `...).
    prefix: String,
    line_is_list: bool,
    /// Open inline elements: (tag, opening marker, closing marker).
    inline: Vec<(String, String, String)>,
    /// Lists: ordered?, next number.
    lists: Vec<(bool, usize)>,
    quote: usize,
    pre: bool,
    /// Inside <head>, <style>, <script>...: depth.
    skip: usize,
    /// Inside a Word `mso-list:Ignore` span (the bullet text): depth.
    ignore: usize,
    ignored_text: String,
    /// Word list paragraph: level (1-based), waiting for its bullet text.
    word_item: Option<usize>,
    table: Option<Table>,
    href: Vec<Option<String>>,
}

#[derive(Default)]
struct Table {
    rows: Vec<Vec<String>>,
    cell: Option<String>,
}

const SKIP: &[&str] = &["head", "style", "script", "title", "xml", "template", "noscript"];
const BLOCKS: &[&str] = &["p", "div", "section", "article", "header", "footer", "dt", "dd", "address", "figure", "center"];

impl Converter {
    fn tag(&mut self, raw: &str) {
        let raw = raw.trim().trim_end_matches('/');
        let closing = raw.starts_with('/');
        let raw = raw.trim_start_matches('/');
        let name_end = raw.find(|c: char| c.is_whitespace()).unwrap_or(raw.len());
        let name = raw[..name_end].to_ascii_lowercase();
        let attrs = &raw[name_end..];
        if name.starts_with('!') || name.starts_with('?') {
            return;
        }
        if SKIP.contains(&name.as_str()) {
            if closing {
                self.skip = self.skip.saturating_sub(1);
            } else {
                self.skip += 1;
            }
            return;
        }
        if self.skip > 0 {
            return;
        }
        if closing {
            self.close(&name);
        } else {
            self.open(&name, attrs);
        }
    }

    fn open(&mut self, name: &str, attrs: &str) {
        let style = attr(attrs, "style").unwrap_or("").to_ascii_lowercase().replace(' ', "");
        if self.ignore > 0 {
            if name == "span" {
                self.ignore += 1;
            }
            return;
        }
        match name {
            "br" => {
                if self.table.is_some() {
                    self.text(" ");
                } else if self.pre || !self.line.trim().is_empty() {
                    self.line.push('\n');
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = name[1..].parse::<usize>().unwrap_or(1).min(3);
                self.start_block(format!("{} ", "#".repeat(level)), false);
            }
            "ul" | "ol" => {
                self.end_block();
                let start = attr(attrs, "start").and_then(|s| s.parse().ok()).unwrap_or(1);
                self.lists.push((name == "ol", start));
            }
            "li" => {
                let depth = self.lists.len().saturating_sub(1);
                let marker = match self.lists.last_mut() {
                    Some((true, n)) => {
                        *n += 1;
                        format!("{}. ", *n - 1)
                    }
                    _ => "- ".to_string(),
                };
                self.start_block(format!("{}{marker}", "  ".repeat(depth)), true);
            }
            "blockquote" => {
                self.end_block();
                self.quote += 1;
            }
            "pre" => {
                self.end_block();
                self.pre = true;
                self.line.push_str("```\n");
            }
            "table" => {
                self.end_block();
                self.table = Some(Table::default());
            }
            "tr" => {
                if let Some(t) = &mut self.table {
                    t.rows.push(Vec::new());
                }
            }
            "td" | "th" => {
                if let Some(t) = &mut self.table {
                    t.cell = Some(String::new());
                }
            }
            "a" => {
                let href = attr(attrs, "href").map(decode_entities).filter(|h| !h.is_empty() && !h.starts_with('#') && !h.starts_with("javascript:"));
                if href.is_some() && self.table.is_none() {
                    self.line.push('[');
                }
                self.href.push(href);
            }
            "b" | "strong" => self.open_inline(name, "**", "**"),
            "i" | "em" => self.open_inline(name, "*", "*"),
            "u" | "ins" => self.open_inline(name, "<u>", "</u>"),
            "s" | "strike" | "del" => self.open_inline(name, "~~", "~~"),
            "code" | "kbd" | "tt" if !self.pre => self.open_inline(name, "`", "`"),
            "mark" => self.open_inline(name, "==", "=="),
            "span" | "font" => {
                if style.contains("mso-list:ignore") {
                    self.ignore = 1;
                    self.ignored_text.clear();
                    return;
                }
                let (mut open, mut close) = (String::new(), String::new());
                if style.contains("font-weight:bold") || style.contains("font-weight:700") || style.contains("font-weight:600") {
                    open.push_str("**");
                    close.insert_str(0, "**");
                }
                if style.contains("font-style:italic") {
                    open.push('*');
                    close.insert(0, '*');
                }
                if style.contains("text-decoration:underline") || style.contains("text-underline:single") {
                    open.push_str("<u>");
                    close.insert_str(0, "</u>");
                }
                self.open_inline(name, &open, &close);
            }
            _ if BLOCKS.contains(&name) => {
                if self.table.is_some() {
                    self.text(" ");
                    return;
                }
                // Word list paragraphs carry their level in the style.
                let word_level = style.find("mso-list:").and_then(|p| {
                    let s = &style[p..];
                    let l = s.find("level")?;
                    s[l + 5..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<usize>().ok()
                });
                match word_level {
                    Some(level) if !style.contains("mso-list:none") => {
                        self.end_block();
                        self.word_item = Some(level.max(1));
                    }
                    _ => self.start_block(String::new(), false),
                }
            }
            _ => {}
        }
    }

    fn close(&mut self, name: &str) {
        if self.ignore > 0 {
            if name == "span" {
                self.ignore -= 1;
                if self.ignore == 0 {
                    self.start_word_item();
                }
            }
            return;
        }
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" => self.end_block(),
            "ul" | "ol" => {
                self.end_block();
                self.lists.pop();
                if self.lists.is_empty() {
                    // Ends the list: the next list is a new one.
                    self.blocks.push((String::new(), false));
                }
            }
            "blockquote" => {
                self.end_block();
                self.quote = self.quote.saturating_sub(1);
            }
            "pre" => {
                let code = self.line.trim_end().to_string();
                self.line = code;
                self.line.push_str("\n```");
                self.pre = false;
                self.end_block();
            }
            "td" | "th" => {
                if let Some(t) = &mut self.table {
                    if let (Some(cell), Some(row)) = (t.cell.take(), t.rows.last_mut()) {
                        row.push(collapse(&cell).replace('|', "\\|"));
                    }
                }
            }
            "table" => {
                if let Some(t) = self.table.take() {
                    self.push_table(t);
                }
            }
            "a" => {
                if let Some(Some(href)) = self.href.pop() {
                    if self.table.is_none() {
                        if self.line.ends_with('[') {
                            self.line.pop();
                        } else {
                            self.line.push_str(&format!("]({})", href.replace(' ', "%20")));
                        }
                    }
                }
            }
            _ if BLOCKS.contains(&name) => {
                if self.table.is_none() {
                    self.end_block();
                }
            }
            _ => {
                if let Some(pos) = self.inline.iter().rposition(|(t, _, _)| t == name) {
                    let (_, open, close) = self.inline.remove(pos);
                    self.close_marker(&open, &close);
                }
            }
        }
    }

    fn open_inline(&mut self, tag: &str, open: &str, close: &str) {
        let (open, close) = if self.table.is_some() || self.pre { ("", "") } else { (open, close) };
        self.line.push_str(open);
        self.inline.push((tag.to_string(), open.to_string(), close.to_string()));
    }

    fn close_marker(&mut self, open: &str, marker: &str) {
        if marker.is_empty() {
            return;
        }
        if self.line.ends_with(open) {
            // Nothing inside: drop the pair.
            self.line.truncate(self.line.len() - open.len());
            return;
        }
        // Markers must hug the text: `**a** b`, not `**a **b`.
        let trimmed = self.line.trim_end_matches(' ').len();
        let spaces = self.line.len() - trimmed;
        self.line.truncate(trimmed);
        self.line.push_str(marker);
        self.line.push_str(&" ".repeat(spaces));
    }

    fn text(&mut self, t: &str) {
        if self.skip > 0 {
            return;
        }
        if self.ignore > 0 {
            self.ignored_text.push_str(t);
            return;
        }
        if self.word_item.is_some() && !t.trim().is_empty() {
            // A Word list paragraph without a bullet span.
            self.start_word_item();
        }
        if let Some(t_) = &mut self.table {
            if let Some(cell) = &mut t_.cell {
                cell.push_str(t);
            }
            return;
        }
        if self.pre {
            self.line.push_str(t);
            return;
        }
        let mut collapsed = String::with_capacity(t.len());
        let mut space = self.line.is_empty() || self.line.ends_with([' ', '\n']);
        for ch in t.chars() {
            if ch.is_whitespace() {
                if !space {
                    collapsed.push(' ');
                    space = true;
                }
            } else {
                collapsed.push(ch);
                space = false;
            }
        }
        if self.line.trim().is_empty() && self.inline.iter().all(|(_, o, _)| o.is_empty()) {
            collapsed = collapsed.trim_start().to_string();
        }
        // `** a` doesn't parse: move a leading space before a just-opened marker.
        if collapsed.starts_with(' ') {
            if let Some((_, open, _)) = self.inline.last().filter(|(_, o, _)| !o.is_empty() && self.line.ends_with(o.as_str())) {
                let at = self.line.len() - open.len();
                let before_space = at == 0 || self.line[..at].ends_with([' ', '\n']);
                if !before_space {
                    self.line.insert(at, ' ');
                }
                collapsed.remove(0);
            }
        }
        self.line.push_str(&collapsed);
    }

    fn start_word_item(&mut self) {
        let Some(level) = self.word_item.take() else { return };
        let bullet = self.ignored_text.trim().to_string();
        self.ignored_text.clear();
        let ordered = bullet.trim_end_matches(['.', ')']).chars().all(|c| c.is_ascii_alphanumeric()) && !bullet.is_empty() && bullet != "o";
        let marker = if ordered { "1. " } else { "- " };
        self.start_block(format!("{}{marker}", "  ".repeat(level - 1)), true);
    }

    fn start_block(&mut self, prefix: String, list: bool) {
        self.end_block();
        self.prefix = prefix;
        self.line_is_list = list;
    }

    fn end_block(&mut self) {
        if self.pre {
            return;
        }
        // Close inline markers still open at a block end.
        let open: Vec<(String, String)> = self.inline.iter().rev().map(|(_, o, c)| (o.clone(), c.clone())).collect();
        for (o, c) in &open {
            self.close_marker(o, c);
        }
        for (_, o, c) in self.inline.iter_mut() {
            o.clear();
            c.clear();
        }
        let text = self.line.trim().to_string();
        let text = text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n");
        if !text.is_empty() {
            let quote = "> ".repeat(self.quote);
            let body = if text.starts_with("```") { text } else { format!("{quote}{}{text}", self.prefix) };
            self.blocks.push((body, self.line_is_list));
        }
        self.line.clear();
        self.prefix.clear();
        self.line_is_list = false;
    }

    fn push_table(&mut self, t: Table) {
        let rows: Vec<Vec<String>> = t.rows.into_iter().filter(|r| !r.is_empty()).collect();
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        let line = |r: &[String]| {
            let cells: Vec<&str> = (0..cols).map(|i| r.get(i).map(String::as_str).unwrap_or("")).collect();
            format!("| {} |", cells.join(" | "))
        };
        let mut out = vec![line(&rows[0]), format!("|{}", " --- |".repeat(cols))];
        out.extend(rows[1..].iter().map(|r| line(r)));
        self.blocks.push((out.join("\n"), false));
    }

    fn finish(mut self) -> String {
        self.end_block();
        if let Some(t) = self.table.take() {
            self.push_table(t);
        }
        let mut out = String::new();
        let mut prev_list = false;
        for (b, list) in &self.blocks {
            if b.is_empty() {
                prev_list = false;
                continue;
            }
            if !out.is_empty() {
                out.push_str(if prev_list && *list { "\n" } else { "\n\n" });
            }
            out.push_str(b);
            prev_list = *list;
        }
        out
    }
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_blocks_and_inline() {
        let md = html_to_markdown("<h1>Başlık</h1><p>Bir <b>kalın</b>, <i>italik </i>ve <u>altı çizili</u> <a href=\"https://x.org\">bağlantı</a>.</p><p>&nbsp;</p><p>İkinci&amp;son</p>");
        assert_eq!(md, "# Başlık\n\nBir **kalın**, *italik* ve <u>altı çizili</u> [bağlantı](https://x.org).\n\nİkinci&son");
    }

    #[test]
    fn lists_nested_and_ordered() {
        let md = html_to_markdown("<ul><li>a</li><li>b<ul><li>c</li></ul></li></ul><ol><li>bir</li><li>iki</li></ol>");
        assert_eq!(md, "- a\n- b\n  - c\n\n1. bir\n2. iki");
    }

    #[test]
    fn word_lists_and_styles() {
        let html = r#"Version:0.9
StartHTML:0000000105
<html><head><style>p {margin:0}</style></head><body>
<!--StartFragment-->
<p class=MsoListParagraphCxSpFirst style='text-indent:-18.0pt;mso-list:l0 level1 lfo1'><span style='font-family:Symbol;mso-fareast-font-family:Symbol'><span style='mso-list:Ignore'>·<span style='font:7.0pt "Times New Roman"'>&nbsp;&nbsp;&nbsp; </span></span></span>Birinci <span style='font-weight:bold'>madde</span><o:p></o:p></p>
<p class=MsoListParagraphCxSpLast style='margin-left:72.0pt;mso-list:l0 level2 lfo1'><span style='mso-list:Ignore'>o<span>&nbsp; </span></span>Alt madde<o:p></o:p></p>
<p class=MsoListParagraph style='mso-list:l1 level1 lfo2'><span style='mso-list:Ignore'>1.<span>&nbsp; </span></span>Sıralı</p>
<p class=MsoNormal>Normal paragraf</p>
<!--EndFragment-->
</body></html>"#;
        assert_eq!(html_to_markdown(html), "- Birinci **madde**\n  - Alt madde\n1. Sıralı\n\nNormal paragraf");
    }

    #[test]
    fn tables_pre_and_breaks() {
        let md = html_to_markdown("<table><tr><th>Ad</th><th>Not</th></tr><tr><td><p>Ali</p></td><td>a|b</td></tr></table><pre>let x = 1;\n  y</pre><p>satır<br>alt</p>");
        assert_eq!(md, "| Ad | Not |\n| --- | --- |\n| Ali | a\\|b |\n\n```\nlet x = 1;\n  y\n```\n\nsatır\nalt");
    }

    #[test]
    fn formatting_detection() {
        assert!(has_formatting("<p>a <b>b</b></p>"));
        assert!(has_formatting("<p class=MsoListParagraph style='mso-list:l0 level1'>x</p>"));
        assert!(!has_formatting("<div style=\"color: #d4d4d4\"><span style=\"color: #569cd6\">let</span> x</div>"));
    }

    #[test]
    fn entities_and_empty() {
        assert_eq!(decode_entities("&lt;a&gt; &#305;&#x15F; &unknown; &"), "<a> ış &unknown; &");
        assert_eq!(html_to_markdown("<p> </p><script>x</script>"), "");
    }
}

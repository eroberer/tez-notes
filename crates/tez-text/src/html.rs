//! Page export: Markdown blocks to HTML (for "Export as HTML") and to clean
//! plain text without Markdown markers (for pasting into mail or Word).

use crate::blocks::{list_numbers, Block, BlockKind};
use crate::inline::inline_runs;
use crate::links::image_ref;

/// Escape text for HTML.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// A block's inline text as HTML: markers dropped, styles as tags.
fn inline_html(text: &str) -> String {
    let mut out = String::new();
    for (r, s) in inline_runs(text) {
        if s.marker {
            continue;
        }
        let mut t = escape(&text[r]).replace('\n', "<br>");
        if s.code {
            t = format!("<code>{t}</code>");
        }
        if s.bold {
            t = format!("<strong>{t}</strong>");
        }
        if s.italic {
            t = format!("<em>{t}</em>");
        }
        if s.underline {
            t = format!("<u>{t}</u>");
        }
        if s.strike {
            t = format!("<s>{t}</s>");
        }
        if s.highlight {
            t = format!("<mark>{t}</mark>");
        }
        if s.wiki_link || s.link {
            t = format!("<span style=\"color:#D9531E\">{t}</span>");
        }
        out.push_str(&t);
    }
    out
}

fn list_tag(kind: &BlockKind) -> Option<&'static str> {
    match kind {
        BlockKind::Bullet => Some("ul"),
        BlockKind::Numbered => Some("ol"),
        BlockKind::Todo(_) => Some("ul class=\"todo\""),
        _ => None,
    }
}

/// The blocks as an HTML fragment.
pub fn blocks_to_html(blocks: &[Block]) -> String {
    blocks_to_html_with(blocks, &|src| Some(src.to_string()))
}

/// Like `blocks_to_html`; `image_src` turns an image path from the page
/// into the `src` to write (e.g. a `data:` URL). `None` keeps the alt text.
pub fn blocks_to_html_with(blocks: &[Block], image_src: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut open_list: Option<&'static str> = None;
    for b in blocks {
        let tag = list_tag(&b.kind);
        if open_list != tag {
            if let Some(t) = open_list {
                out.push_str(&format!("</{}>\n", &t[..2]));
            }
            if let Some(t) = tag {
                let style = if matches!(b.kind, BlockKind::Todo(_)) { " style=\"list-style:none;padding-left:0\"" } else { "" };
                out.push_str(&format!("<{}{style}>\n", &t[..2]));
            }
            open_list = tag;
        }
        let indent = if b.indent > 0 { format!(" style=\"margin-left:{}px\"", b.indent as u32 * 24) } else { String::new() };
        match &b.kind {
            BlockKind::Heading(l) => out.push_str(&format!("<h{l}>{}</h{l}>\n", inline_html(&b.text))),
            BlockKind::Paragraph => {
                if let Some((alt, src)) = image_ref(&b.text) {
                    match image_src(src) {
                        Some(url) => out.push_str(&format!(
                            "<p><img src=\"{}\" alt=\"{}\" style=\"max-width:100%\"></p>\n",
                            escape(&url),
                            escape(alt)
                        )),
                        None => out.push_str(&format!("<p>{}</p>\n", escape(alt))),
                    }
                } else if !b.text.is_empty() {
                    out.push_str(&format!("<p>{}</p>\n", inline_html(&b.text)));
                }
            }
            BlockKind::Bullet | BlockKind::Numbered => out.push_str(&format!("<li{indent}>{}</li>\n", inline_html(&b.text))),
            BlockKind::Todo(done) => {
                let mark = if *done { "&#9745;" } else { "&#9744;" };
                let text = if *done { format!("<s>{}</s>", inline_html(&b.text)) } else { inline_html(&b.text) };
                out.push_str(&format!("<li{indent}>{mark} {text}</li>\n"));
            }
            BlockKind::Quote => out.push_str(&format!("<blockquote>{}</blockquote>\n", inline_html(&b.text))),
            BlockKind::Code(_) | BlockKind::Raw => out.push_str(&format!("<pre><code>{}</code></pre>\n", escape(&b.text))),
        }
    }
    if let Some(t) = open_list {
        out.push_str(&format!("</{}>\n", &t[..2]));
    }
    out
}

/// A complete HTML document for a page.
pub fn page_to_html(title: &str, blocks: &[Block]) -> String {
    page_to_html_with(title, blocks, &|src| Some(src.to_string()))
}

/// `page_to_html` with an image `src` mapping (see `blocks_to_html_with`).
pub fn page_to_html_with(title: &str, blocks: &[Block], image_src: &dyn Fn(&str) -> Option<String>) -> String {
    format!(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title>{t}</title>\n\
         <style>body{{font-family:Segoe UI,Helvetica,Arial,sans-serif;max-width:760px;margin:40px auto;line-height:1.6;color:#222}}\
         pre{{background:#f4f4f6;padding:12px;border-radius:6px}}blockquote{{border-left:3px solid #ddd;margin:0;padding-left:12px;color:#555}}</style>\n\
         </head>\n<body>\n<h1>{t}</h1>\n{body}</body>\n</html>\n",
        t = escape(title),
        body = blocks_to_html_with(blocks, image_src)
    )
}

/// `data:` URL for an image file's bytes, so exported HTML and mail need no
/// other files.
pub fn data_url(file_name: &str, bytes: &[u8]) -> String {
    let ext = file_name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        _ => "image/png",
    };
    format!("data:{mime};base64,{}", base64(bytes))
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// The blocks as readable plain text: no Markdown markers, list bullets as
/// characters.
pub fn blocks_to_plain(blocks: &[Block]) -> String {
    let numbers = list_numbers(blocks);
    let mut out = String::new();
    for (b, n) in blocks.iter().zip(numbers) {
        let text: String = if b.kind.is_literal() {
            b.text.clone()
        } else {
            inline_runs(&b.text).into_iter().filter(|(_, s)| !s.marker).map(|(r, _)| &b.text[r]).collect()
        };
        let pad = "    ".repeat(b.indent as usize);
        let line = match &b.kind {
            BlockKind::Bullet => format!("{pad}• {text}"),
            BlockKind::Numbered => format!("{pad}{}. {text}", n.unwrap_or(1)),
            BlockKind::Todo(true) => format!("{pad}☑ {text}"),
            BlockKind::Todo(false) => format!("{pad}☐ {text}"),
            _ => text,
        };
        out.push_str(&line);
        out.push('\n');
        if matches!(b.kind, BlockKind::Heading(_)) {
            out.push('\n');
        }
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::parse;

    #[test]
    fn images_and_base64() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(data_url("a.JPG", b"M"), "data:image/jpeg;base64,TQ==");
        let blocks = parse("![Plan](attachments/p.png)\n");
        assert_eq!(blocks_to_html(&blocks), "<p><img src=\"attachments/p.png\" alt=\"Plan\" style=\"max-width:100%\"></p>\n");
        assert_eq!(blocks_to_html_with(&blocks, &|_| None), "<p>Plan</p>\n");
    }

    #[test]
    fn html_lists_and_inline() {
        let blocks = parse("# Başlık\n\n**kalın** ve <u>altı</u> [[Sayfa]]\n\n- a\n- b\n\n- [x] bitti\n");
        let h = blocks_to_html(&blocks);
        assert!(h.contains("<h1>Başlık</h1>"));
        assert!(h.contains("<strong>kalın</strong> ve <u>altı</u> <span style=\"color:#D9531E\">Sayfa</span>"));
        assert!(h.contains("<ul>\n<li>a</li>\n<li>b</li>\n</ul>"));
        assert!(h.contains("&#9745; <s>bitti</s>"));
    }

    #[test]
    fn html_escapes() {
        assert_eq!(escape("a<b & \"c\""), "a&lt;b &amp; &quot;c&quot;");
        let h = page_to_html("x<y", &parse("```\n<tag>\n```\n"));
        assert!(h.contains("<title>x&lt;y</title>"));
        assert!(h.contains("<pre><code>&lt;tag&gt;</code></pre>"));
    }

    #[test]
    fn plain_text_drops_markers() {
        let blocks = parse("**Bold** _it_\n\n1. one\n2. two\n\n- [ ] todo\n");
        assert_eq!(blocks_to_plain(&blocks), "Bold it\n1. one\n2. two\n☐ todo");
    }
}

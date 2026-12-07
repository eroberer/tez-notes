//! Syntax colors for fenced code blocks. A small hand-written lexer per
//! language family (keywords, strings, comments, numbers, types) — enough
//! for notes, with no parser dependencies.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    Plain,
    Keyword,
    String,
    Comment,
    Number,
    /// Type names, HTML tags, JSON keys, YAML keys.
    Type,
}

struct Lang {
    keywords: &'static [&'static str],
    line_comments: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    /// `'` starts a string (not a Rust lifetime / char).
    single_quote_strings: bool,
    backtick_strings: bool,
    /// Keywords match case-insensitively (SQL, PowerShell).
    ignore_case: bool,
    /// Capitalized words are types.
    capital_types: bool,
}

const RUST: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in",
    "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true",
    "type", "unsafe", "use", "where", "while",
];
const JS: &[&str] = &[
    "async", "await", "break", "case", "catch", "class", "const", "continue", "default", "delete", "do", "else", "export", "extends",
    "false", "finally", "for", "from", "function", "if", "import", "in", "instanceof", "interface", "let", "new", "null", "of", "return",
    "static", "super", "switch", "this", "throw", "true", "try", "type", "typeof", "undefined", "var", "void", "while", "yield",
];
const PY: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "False", "finally",
    "for", "from", "global", "if", "import", "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return", "self",
    "True", "try", "while", "with", "yield",
];
const C_LIKE: &[&str] = &[
    "abstract", "auto", "bool", "break", "case", "catch", "char", "class", "const", "continue", "default", "delete", "do", "double",
    "else", "enum", "extends", "false", "final", "float", "for", "func", "go", "if", "implements", "import", "int", "interface", "long",
    "namespace", "new", "null", "nullptr", "package", "private", "protected", "public", "return", "short", "static", "string", "struct",
    "switch", "this", "throw", "true", "try", "using", "var", "virtual", "void", "while", "include", "define", "defer", "map", "chan",
];
const SQL: &[&str] = &[
    "select", "from", "where", "and", "or", "not", "insert", "into", "values", "update", "set", "delete", "create", "table", "index",
    "drop", "alter", "add", "join", "left", "right", "inner", "outer", "on", "group", "by", "order", "having", "limit", "offset", "as",
    "distinct", "union", "all", "null", "is", "in", "like", "between", "case", "when", "then", "else", "end", "primary", "key", "foreign",
    "references", "default", "integer", "text", "real", "blob", "varchar", "int", "exists", "with", "asc", "desc", "count", "true", "false",
];
const SHELL: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "case", "esac", "function", "return", "export", "local",
    "echo", "cd", "param", "foreach", "switch", "try", "catch", "true", "false",
];
const JSON: &[&str] = &["true", "false", "null"];
const CSS: &[&str] = &["important", "media", "import", "from", "to"];

fn lang(name: &str) -> Option<Lang> {
    let l = |keywords, line_comments, block_comment, sq, bt, ic, ct| Lang {
        keywords,
        line_comments,
        block_comment,
        single_quote_strings: sq,
        backtick_strings: bt,
        ignore_case: ic,
        capital_types: ct,
    };
    Some(match name.trim().to_lowercase().as_str() {
        "rust" | "rs" => l(RUST, &["//"], Some(("/*", "*/")), false, false, false, true),
        "js" | "javascript" | "ts" | "typescript" | "jsx" | "tsx" | "mjs" => l(JS, &["//"], Some(("/*", "*/")), true, true, false, true),
        "py" | "python" => l(PY, &["#"], None, true, false, false, true),
        "c" | "h" | "cpp" | "c++" | "cs" | "csharp" | "c#" | "java" | "kotlin" | "kt" | "go" | "swift" | "dart" => {
            l(C_LIKE, &["//"], Some(("/*", "*/")), true, false, false, true)
        }
        "sql" | "sqlite" => l(SQL, &["--"], Some(("/*", "*/")), true, false, true, false),
        "sh" | "bash" | "zsh" | "shell" | "console" | "ps" | "ps1" | "powershell" | "pwsh" | "bat" | "cmd" => {
            l(SHELL, &["#", "REM ", "::"], Some(("<#", "#>")), true, false, true, false)
        }
        "json" | "jsonc" => l(JSON, &["//"], Some(("/*", "*/")), false, false, false, false),
        "css" | "scss" | "less" => l(CSS, &["//"], Some(("/*", "*/")), true, false, false, false),
        "yaml" | "yml" | "toml" | "ini" => l(JSON, &["#", ";"], None, true, false, false, false),
        _ => return None,
    })
}

/// Languages offered by the code block picker: (label, name written after
/// the opening fence). An empty name is plain text.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("Bash / Shell", "bash"),
    ("C / C++", "cpp"),
    ("C#", "csharp"),
    ("CSS", "css"),
    ("Go", "go"),
    ("HTML / XML", "html"),
    ("Java", "java"),
    ("JavaScript", "javascript"),
    ("JSON", "json"),
    ("Kotlin", "kotlin"),
    ("PowerShell", "powershell"),
    ("Python", "python"),
    ("Rust", "rust"),
    ("SQL", "sql"),
    ("Swift", "swift"),
    ("TypeScript", "typescript"),
    ("YAML / TOML", "yaml"),
];

/// The `LANGUAGES` name a fence language stands for (`py` → `python`).
pub fn canonical_language(name: &str) -> Option<&'static str> {
    Some(match name.trim().to_lowercase().as_str() {
        "sh" | "bash" | "zsh" | "shell" | "console" => "bash",
        "c" | "h" | "cpp" | "c++" => "cpp",
        "cs" | "csharp" | "c#" => "csharp",
        "css" | "scss" | "less" => "css",
        "go" => "go",
        "html" | "xml" | "svg" | "vue" => "html",
        "java" => "java",
        "js" | "javascript" | "jsx" | "mjs" => "javascript",
        "json" | "jsonc" => "json",
        "kotlin" | "kt" => "kotlin",
        "ps" | "ps1" | "powershell" | "pwsh" | "bat" | "cmd" => "powershell",
        "py" | "python" => "python",
        "rust" | "rs" => "rust",
        "sql" | "sqlite" => "sql",
        "swift" => "swift",
        "ts" | "typescript" | "tsx" => "typescript",
        "yaml" | "yml" | "toml" | "ini" => "yaml",
        _ => return None,
    })
}

/// The picker label for a fence language, if it is one Tez knows.
pub fn language_label(name: &str) -> Option<&'static str> {
    let c = canonical_language(name)?;
    LANGUAGES.iter().find(|(_, n)| *n == c).map(|(l, _)| *l)
}

/// Token ranges covering `text` (code in language `lang`). Unknown
/// languages come back as one plain run.
pub fn highlight(lang_name: &str, text: &str) -> Vec<(Range<usize>, Token)> {
    let name = lang_name.trim().to_lowercase();
    let mut out = match name.as_str() {
        "html" | "xml" | "svg" | "vue" => markup(text),
        _ => match lang(&name) {
            Some(l) => {
                let mut v = lex(&l, text);
                if matches!(name.as_str(), "json" | "jsonc" | "yaml" | "yml" | "toml" | "ini") {
                    mark_keys(text, &mut v);
                }
                v
            }
            None => Vec::new(),
        },
    };
    fill_gaps(text.len(), &mut out);
    out
}

fn lex(l: &Lang, text: &str) -> Vec<(Range<usize>, Token)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line_start = true;
    while i < b.len() {
        let rest = &text[i..];
        // Comments.
        if let Some((open, close)) = l.block_comment {
            if let Some(body) = rest.strip_prefix(open) {
                let end = body.find(close).map(|e| i + open.len() + e + close.len()).unwrap_or(b.len());
                out.push((i..end, Token::Comment));
                i = end;
                continue;
            }
        }
        let comment = l.line_comments.iter().any(|c| {
            let at = if l.ignore_case {
                rest.len() >= c.len() && rest.is_char_boundary(c.len()) && rest[..c.len()].eq_ignore_ascii_case(c)
            } else {
                rest.starts_with(*c)
            };
            // `REM ` and `::` only at the start of a line.
            at && (c.len() <= 2 && *c != "::" || line_start)
        });
        if comment {
            let end = rest.find('\n').map(|e| i + e).unwrap_or(b.len());
            out.push((i..end, Token::Comment));
            i = end;
            continue;
        }
        let ch = b[i];
        // Strings.
        if ch == b'"' || (ch == b'\'' && l.single_quote_strings) || (ch == b'`' && l.backtick_strings) {
            let end = string_end(b, i);
            out.push((i..end, Token::String));
            i = end;
            line_start = false;
            continue;
        }
        // Numbers.
        if ch.is_ascii_digit() && (i == 0 || !is_word(b[i - 1])) {
            let mut e = i + 1;
            while e < b.len() && (b[e].is_ascii_alphanumeric() || b[e] == b'.' || b[e] == b'_') {
                e += 1;
            }
            out.push((i..e, Token::Number));
            i = e;
            line_start = false;
            continue;
        }
        // Words.
        if is_word(ch) && !ch.is_ascii_digit() {
            let mut e = i + 1;
            while e < b.len() && is_word(b[e]) {
                e += 1;
            }
            let w = &text[i..e];
            let kw = if l.ignore_case { l.keywords.iter().any(|k| k.eq_ignore_ascii_case(w)) } else { l.keywords.contains(&w) };
            if kw {
                out.push((i..e, Token::Keyword));
            } else if l.capital_types && w.as_bytes()[0].is_ascii_uppercase() && w.len() > 1 {
                out.push((i..e, Token::Type));
            }
            i = e;
            line_start = false;
            continue;
        }
        if ch == b'\n' {
            line_start = true;
        } else if !ch.is_ascii_whitespace() {
            line_start = false;
        }
        // Skip one whole char.
        i += text[i..].chars().next().map(char::len_utf8).unwrap_or(1);
    }
    out
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c >= 0x80
}

/// End of a string starting at `start` (its quote char), past the closing
/// quote; strings stop at the end of the line unless backtick-quoted.
fn string_end(b: &[u8], start: usize) -> usize {
    let q = b[start];
    let mut i = start + 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'\n' if q != b'`' => return i,
            c if c == q => return i + 1,
            _ => i += 1,
        }
    }
    b.len()
}

/// JSON/YAML keys: a string or word right before `:` becomes a Type.
fn mark_keys(text: &str, out: &mut Vec<(Range<usize>, Token)>) {
    let b = text.as_bytes();
    for (r, t) in out.iter_mut() {
        if *t == Token::String {
            let mut e = r.end;
            while e < b.len() && b[e] == b' ' {
                e += 1;
            }
            if e < b.len() && b[e] == b':' {
                *t = Token::Type;
            }
        }
    }
    // Bare YAML keys at line start.
    let mut line = 0;
    for l in text.split('\n') {
        let trimmed = l.trim_start();
        let indent = l.len() - trimmed.len();
        let key_end = trimmed.find(':').filter(|&k| k > 0 && trimmed[..k].bytes().all(|c| is_word(c) || c == b'-' || c == b' '));
        if let Some(k) = key_end {
            if !trimmed.starts_with('"') && !trimmed.starts_with('#') {
                let s = line + indent;
                if !out.iter().any(|(r, _)| r.start < s + k && s < r.end) {
                    out.push((s..s + k, Token::Type));
                }
            }
        }
        line += l.len() + 1;
    }
    out.sort_by_key(|(r, _)| r.start);
}

/// HTML/XML: tags, attribute values, comments.
fn markup(text: &str) -> Vec<(Range<usize>, Token)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if text[i..].starts_with("<!--") {
            let end = text[i..].find("-->").map(|e| i + e + 3).unwrap_or(b.len());
            out.push((i..end, Token::Comment));
            i = end;
        } else if b[i] == b'<' {
            let mut e = i + 1;
            if e < b.len() && (b[e] == b'/' || b[e] == b'!' || b[e] == b'?') {
                e += 1;
            }
            while e < b.len() && (b[e].is_ascii_alphanumeric() || b[e] == b'-' || b[e] == b':') {
                e += 1;
            }
            out.push((i..e, Token::Type));
            // Attribute values up to the closing '>'.
            while e < b.len() && b[e] != b'>' {
                if b[e] == b'"' || b[e] == b'\'' {
                    let s = string_end(b, e);
                    out.push((e..s, Token::String));
                    e = s;
                } else {
                    e += 1;
                }
            }
            i = e;
        } else {
            i += text[i..].chars().next().map(char::len_utf8).unwrap_or(1);
        }
    }
    out
}

/// Add Plain runs so the ranges cover `0..len` without gaps.
fn fill_gaps(len: usize, out: &mut Vec<(Range<usize>, Token)>) {
    let mut filled = Vec::with_capacity(out.len() * 2 + 1);
    let mut at = 0;
    for (r, t) in out.drain(..) {
        if r.start < at {
            continue;
        }
        if r.start > at {
            filled.push((at..r.start, Token::Plain));
        }
        at = r.end;
        filled.push((r, t));
    }
    if at < len {
        filled.push((at..len, Token::Plain));
    }
    *out = filled;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(lang: &str, text: &str) -> Vec<(String, Token)> {
        highlight(lang, text).into_iter().filter(|(_, t)| *t != Token::Plain).map(|(r, t)| (text[r].to_string(), t)).collect()
    }

    #[test]
    fn language_names() {
        assert_eq!(language_label("py"), Some("Python"));
        assert_eq!(language_label("TOML"), Some("YAML / TOML"));
        assert_eq!(language_label("cobol"), None);
        assert_eq!(language_label(""), None);
        // Every picker entry is a name the highlighter understands.
        for (label, name) in LANGUAGES {
            assert_eq!(language_label(name), Some(*label));
            assert!(*name == "html" || lang(name).is_some(), "{name}");
        }
    }

    #[test]
    fn rust() {
        let t = tokens("rust", "let s: String = \"hi\"; // note\nfn x() -> u8 { 42 }");
        assert_eq!(
            t,
            vec![
                ("let".into(), Token::Keyword),
                ("String".into(), Token::Type),
                ("\"hi\"".into(), Token::String),
                ("// note".into(), Token::Comment),
                ("fn".into(), Token::Keyword),
                ("42".into(), Token::Number),
            ]
        );
    }

    #[test]
    fn sql_python_json_html() {
        assert_eq!(tokens("sql", "SELECT 1 -- x")[0], ("SELECT".into(), Token::Keyword));
        assert_eq!(tokens("sql", "SELECT 1 -- x")[2], ("-- x".into(), Token::Comment));
        assert_eq!(tokens("python", "# yorum\ndef f(): return 'ş'")[3], ("'ş'".into(), Token::String));
        assert_eq!(tokens("json", "{\"a\": 1, \"b\": \"c\"}")[0], ("\"a\"".into(), Token::Type));
        assert_eq!(tokens("json", "{\"a\": 1, \"b\": \"c\"}")[3], ("\"c\"".into(), Token::String));
        assert_eq!(tokens("html", "<a href=\"x\">t</a>"), vec![
            ("<a".into(), Token::Type),
            ("\"x\"".into(), Token::String),
            ("</a".into(), Token::Type),
        ]);
    }

    #[test]
    fn covers_text_and_unknown_is_plain() {
        let text = "çok /* uzun\n yorum */ kod";
        let runs = highlight("c", text);
        assert_eq!(runs.first().unwrap().0.start, 0);
        assert_eq!(runs.last().unwrap().0.end, text.len());
        assert!(runs.windows(2).all(|w| w[0].0.end == w[1].0.start));
        assert_eq!(highlight("brainfuck", "+-"), vec![(0..2, Token::Plain)]);
        assert!(highlight("rust", "").is_empty());
    }
}

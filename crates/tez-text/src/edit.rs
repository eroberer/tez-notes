//! An editable page: blocks, a cursor/selection, and undo history.
//!
//! All editing rules live here (what Enter does in a list, what Backspace
//! does at the start of a heading, how pasted Markdown becomes blocks), so
//! they can be tested without a window. The UI only maps keys and mouse
//! positions to these calls.

use std::ops::Range;

use crate::blocks::{parse, shortcut, to_markdown, Block, BlockKind, MAX_INDENT};

/// A place in the document: a block and a byte offset in its text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos {
    pub block: usize,
    pub offset: usize,
}

impl Pos {
    pub fn new(block: usize, offset: usize) -> Self {
        Self { block, offset }
    }
}

/// Kinds of edits; consecutive edits of the same kind are undone together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditGroup {
    Typing,
    Deleting,
    Other,
}

/// Edits of the same kind closer together than this are one undo step.
const GROUP_MS: i64 = 1_000;
const HISTORY_LIMIT: usize = 500;

#[derive(Debug, Clone)]
struct Snapshot {
    blocks: Vec<Block>,
    anchor: Pos,
    head: Pos,
}

#[derive(Debug, Clone)]
pub struct Doc {
    blocks: Vec<Block>,
    /// Where the selection started; equals `head` when nothing is selected.
    pub anchor: Pos,
    /// The cursor end of the selection.
    pub head: Pos,
    /// Increases on every change to the text or block kinds.
    pub revision: u64,
    /// A plain-text page: one literal block, Enter always inserts a line break.
    plain: bool,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_group: Option<(EditGroup, i64)>,
}

impl Doc {
    pub fn new(blocks: Vec<Block>) -> Self {
        let blocks = if blocks.is_empty() { vec![Block::paragraph("")] } else { blocks };
        Self { blocks, anchor: Pos::default(), head: Pos::default(), revision: 0, plain: false, undo: Vec::new(), redo: Vec::new(), last_group: None }
    }

    pub fn from_markdown(md: &str) -> Self {
        Self::new(parse(md))
    }

    /// A plain-text page: the whole body is one literal block.
    pub fn plain(text: &str) -> Self {
        let mut d = Self::new(vec![Block::new(BlockKind::Raw, text.trim_end_matches('\n'))]);
        d.plain = true;
        d
    }

    pub fn is_plain(&self) -> bool {
        self.plain
    }

    pub fn markdown(&self) -> String {
        to_markdown(&self.blocks)
    }

    /// Text of a plain page (see `Doc::plain`).
    pub fn plain_text(&self) -> String {
        let mut s = self.blocks.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join("\n");
        if !s.is_empty() {
            s.push('\n');
        }
        s
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub fn block(&self, ix: usize) -> &Block {
        &self.blocks[ix]
    }

    // ---- selection -------------------------------------------------------

    /// The selection in document order.
    pub fn selection(&self) -> (Pos, Pos) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    pub fn has_selection(&self) -> bool {
        self.anchor != self.head
    }

    /// Selected byte range inside `block`, if the selection touches it.
    pub fn selection_in_block(&self, block: usize) -> Option<Range<usize>> {
        let (s, e) = self.selection();
        if s == e || block < s.block || block > e.block {
            return None;
        }
        let start = if block == s.block { s.offset } else { 0 };
        let end = if block == e.block { e.offset } else { self.blocks[block].text.len() };
        Some(start..end)
    }

    pub fn clamp(&self, p: Pos) -> Pos {
        let block = p.block.min(self.blocks.len() - 1);
        let text = &self.blocks[block].text;
        let mut offset = p.offset.min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        Pos { block, offset }
    }

    pub fn set_cursor(&mut self, p: Pos) {
        let p = self.clamp(p);
        self.anchor = p;
        self.head = p;
        self.last_group = None;
    }

    pub fn select_to(&mut self, p: Pos) {
        self.head = self.clamp(p);
        self.last_group = None;
    }

    pub fn select_all(&mut self) {
        self.anchor = Pos::default();
        let last = self.blocks.len() - 1;
        self.head = Pos::new(last, self.blocks[last].text.len());
    }

    pub fn doc_end(&self) -> Pos {
        let last = self.blocks.len() - 1;
        Pos::new(last, self.blocks[last].text.len())
    }

    /// One character left, crossing into the previous block.
    pub fn pos_left(&self, p: Pos) -> Pos {
        if p.offset > 0 {
            Pos::new(p.block, prev_char(&self.blocks[p.block].text, p.offset))
        } else if p.block > 0 {
            Pos::new(p.block - 1, self.blocks[p.block - 1].text.len())
        } else {
            p
        }
    }

    /// One character right, crossing into the next block.
    pub fn pos_right(&self, p: Pos) -> Pos {
        let text = &self.blocks[p.block].text;
        if p.offset < text.len() {
            Pos::new(p.block, next_char(text, p.offset))
        } else if p.block + 1 < self.blocks.len() {
            Pos::new(p.block + 1, 0)
        } else {
            p
        }
    }

    pub fn word_left(&self, p: Pos) -> Pos {
        if p.offset == 0 {
            return self.pos_left(p);
        }
        Pos::new(p.block, prev_word(&self.blocks[p.block].text, p.offset))
    }

    pub fn word_right(&self, p: Pos) -> Pos {
        if p.offset >= self.blocks[p.block].text.len() {
            return self.pos_right(p);
        }
        Pos::new(p.block, next_word(&self.blocks[p.block].text, p.offset))
    }

    /// The word around `p` (for double-click).
    pub fn word_at(&self, p: Pos) -> (Pos, Pos) {
        let text = &self.blocks[p.block].text;
        let class = |c: char| if c.is_alphanumeric() || c == '_' { 1 } else if c.is_whitespace() { 0 } else { 2 };
        let here = text[p.offset..].chars().next().or_else(|| text[..p.offset].chars().next_back());
        let Some(here) = here else { return (p, p) };
        let k = class(here);
        let mut start = p.offset;
        for (i, c) in text[..p.offset].char_indices().rev() {
            if class(c) != k {
                break;
            }
            start = i;
        }
        let mut end = p.offset;
        for (i, c) in text[p.offset..].char_indices() {
            if class(c) != k {
                break;
            }
            end = p.offset + i + c.len_utf8();
        }
        (Pos::new(p.block, start), Pos::new(p.block, end))
    }

    // ---- history ---------------------------------------------------------

    fn snapshot(&self) -> Snapshot {
        Snapshot { blocks: self.blocks.clone(), anchor: self.anchor, head: self.head }
    }

    /// Call before every change. Starts a new undo step unless this edit
    /// continues the previous one.
    fn begin(&mut self, group: EditGroup, now: i64) {
        let continues = matches!(self.last_group, Some((g, t)) if g == group && group != EditGroup::Other && now - t < GROUP_MS);
        if !continues {
            self.undo.push(self.snapshot());
            if self.undo.len() > HISTORY_LIMIT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last_group = Some((group, now));
        self.revision += 1;
    }

    /// End the current undo step, so the next edit starts a new one.
    pub fn break_undo_group(&mut self) {
        self.last_group = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(s) = self.undo.pop() else { return false };
        self.redo.push(self.snapshot());
        self.restore(s);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(s) = self.redo.pop() else { return false };
        self.undo.push(self.snapshot());
        self.restore(s);
        true
    }

    fn restore(&mut self, s: Snapshot) {
        self.blocks = s.blocks;
        self.anchor = self.clamp(s.anchor);
        self.head = self.clamp(s.head);
        self.last_group = None;
        self.revision += 1;
    }

    // ---- editing ---------------------------------------------------------

    /// Remove the selected text, joining blocks if it spans several.
    /// Does not record history; callers do.
    fn remove_selection(&mut self) {
        let (s, e) = self.selection();
        if s == e {
            return;
        }
        if s.block == e.block {
            self.blocks[s.block].text.replace_range(s.offset..e.offset, "");
        } else {
            let tail = self.blocks[e.block].text[e.offset..].to_string();
            let first = &mut self.blocks[s.block];
            first.text.truncate(s.offset);
            first.text.push_str(&tail);
            self.blocks.drain(s.block + 1..=e.block);
        }
        self.anchor = s;
        self.head = s;
    }

    pub fn delete_selection(&mut self, now: i64) {
        if self.has_selection() {
            self.begin(EditGroup::Deleting, now);
            self.remove_selection();
        }
    }

    /// Type or paste text at the cursor, replacing the selection.
    pub fn insert_text(&mut self, text: &str, now: i64) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if text.is_empty() {
            self.delete_selection(now);
            return;
        }
        let pasting = text.contains('\n');
        self.begin(if pasting { EditGroup::Other } else { EditGroup::Typing }, now);
        self.remove_selection();
        let p = self.head;
        let kind = self.blocks[p.block].kind.clone();

        if !pasting || kind.is_literal() {
            self.blocks[p.block].text.insert_str(p.offset, &text);
            let c = Pos::new(p.block, p.offset + text.len());
            self.anchor = c;
            self.head = c;
            if text == " " && kind == BlockKind::Paragraph {
                self.apply_shortcut(now);
            }
            return;
        }

        // Multi-line paste: read it as Markdown and splice the blocks in.
        let mut pasted = parse(&text);
        let tail = self.blocks[p.block].text.split_off(p.offset);
        let first = pasted.remove(0);
        let cur = &mut self.blocks[p.block];
        if cur.text.is_empty() && cur.kind == BlockKind::Paragraph {
            cur.kind = first.kind;
            cur.indent = first.indent;
        }
        cur.text.push_str(&first.text);
        let n = pasted.len();
        for (i, b) in pasted.into_iter().enumerate() {
            self.blocks.insert(p.block + 1 + i, b);
        }
        let last = p.block + n;
        let c = Pos::new(last, self.blocks[last].text.len());
        self.blocks[last].text.push_str(&tail);
        self.anchor = c;
        self.head = c;
        self.normalize();
    }

    /// Turn `# `, `- `, `[] ` ... typed at the start of a paragraph into a block.
    fn apply_shortcut(&mut self, now: i64) {
        let p = self.head;
        let b = &self.blocks[p.block];
        let Some((kind, len)) = shortcut(&b.text[..p.offset]) else { return };
        // Separate undo step: undo brings back the typed characters.
        self.last_group = None;
        self.begin(EditGroup::Other, now);
        let b = &mut self.blocks[p.block];
        b.text.replace_range(..len, "");
        b.kind = kind;
        self.set_cursor(Pos::new(p.block, 0));
    }

    /// Split blocks that hold line breaks their kind can't keep.
    fn normalize(&mut self) {
        let mut i = 0;
        while i < self.blocks.len() {
            if !self.blocks[i].kind.allows_newlines() {
                if let Some(nl) = self.blocks[i].text.find('\n') {
                    let rest = self.blocks[i].text[nl + 1..].to_string();
                    self.blocks[i].text.truncate(nl);
                    let kind = match &self.blocks[i].kind {
                        BlockKind::Heading(_) => BlockKind::Paragraph,
                        BlockKind::Todo(_) => BlockKind::Todo(false),
                        k => k.clone(),
                    };
                    let indent = self.blocks[i].indent;
                    self.blocks.insert(i + 1, Block { kind, indent, text: rest });
                    // Keep the cursor on the same text.
                    for p in [&mut self.anchor, &mut self.head] {
                        if p.block == i && p.offset > nl {
                            *p = Pos::new(i + 1, p.offset - nl - 1);
                        } else if p.block > i {
                            p.block += 1;
                        }
                    }
                }
            }
            i += 1;
        }
    }

    /// Enter: split the block, or leave an empty list item / code block.
    pub fn enter(&mut self, now: i64) {
        self.begin(EditGroup::Other, now);
        self.remove_selection();
        let p = self.head;
        let b = &self.blocks[p.block];

        match &b.kind {
            BlockKind::Code(_) | BlockKind::Raw => {
                // Enter on an empty last line leaves the block.
                if !self.plain && p.offset == b.text.len() && b.text.ends_with('\n') {
                    self.blocks[p.block].text.pop();
                    self.blocks.insert(p.block + 1, Block::paragraph(""));
                    self.set_cursor(Pos::new(p.block + 1, 0));
                } else {
                    self.blocks[p.block].text.insert(p.offset, '\n');
                    self.set_cursor(Pos::new(p.block, p.offset + 1));
                }
                return;
            }
            BlockKind::Paragraph if p.offset == b.text.len() && b.text.starts_with("```") && !b.text.contains('\n') => {
                let lang = b.text.trim_start_matches('`').trim().to_string();
                let b = &mut self.blocks[p.block];
                b.kind = BlockKind::Code(lang);
                b.text.clear();
                self.set_cursor(Pos::new(p.block, 0));
                return;
            }
            k if (k.is_list() || *k == BlockKind::Quote) && b.text.is_empty() => {
                let b = &mut self.blocks[p.block];
                if b.indent > 0 {
                    b.indent -= 1;
                } else {
                    b.kind = BlockKind::Paragraph;
                }
                return;
            }
            BlockKind::Heading(_) if p.offset == 0 && !b.text.is_empty() => {
                self.blocks.insert(p.block, Block::paragraph(""));
                self.set_cursor(Pos::new(p.block + 1, 0));
                return;
            }
            _ => {}
        }

        let b = &mut self.blocks[p.block];
        let tail = b.text.split_off(p.offset);
        let kind = match &b.kind {
            BlockKind::Todo(_) => BlockKind::Todo(false),
            k if k.is_list() || *k == BlockKind::Quote => k.clone(),
            _ => BlockKind::Paragraph,
        };
        let indent = if kind.is_list() { b.indent } else { 0 };
        self.blocks.insert(p.block + 1, Block { kind, indent, text: tail });
        self.set_cursor(Pos::new(p.block + 1, 0));
    }

    /// Shift+Enter: a line break inside the block where the kind allows it.
    pub fn soft_break(&mut self, now: i64) {
        let kind = self.blocks[self.selection().0.block].kind.clone();
        if !kind.allows_newlines() {
            self.enter(now);
            return;
        }
        self.begin(EditGroup::Other, now);
        self.remove_selection();
        let p = self.head;
        self.blocks[p.block].text.insert(p.offset, '\n');
        self.set_cursor(Pos::new(p.block, p.offset + 1));
    }

    /// Backspace. `to` is where a character delete should start (the
    /// previous grapheme boundary, from the UI); defaults to one `char`.
    pub fn backspace(&mut self, to: Option<usize>, now: i64) {
        if self.has_selection() {
            self.delete_selection(now);
            return;
        }
        let p = self.head;
        if p.offset > 0 {
            let start = to.filter(|&t| t < p.offset).unwrap_or_else(|| prev_char(&self.blocks[p.block].text, p.offset));
            self.begin(EditGroup::Deleting, now);
            self.blocks[p.block].text.replace_range(start..p.offset, "");
            self.set_cursor_keep_group(Pos::new(p.block, start));
            return;
        }

        // At the start of a block.
        let b = &self.blocks[p.block];
        match &b.kind {
            k if k.is_list() && b.indent > 0 => {
                self.begin(EditGroup::Other, now);
                self.blocks[p.block].indent -= 1;
                return;
            }
            k if k.is_literal() && !b.text.is_empty() => {
                if p.block > 0 && self.blocks[p.block - 1].text.is_empty() {
                    self.begin(EditGroup::Other, now);
                    self.blocks.remove(p.block - 1);
                    self.set_cursor(Pos::new(p.block - 1, 0));
                }
                return;
            }
            BlockKind::Paragraph => {}
            _ => {
                self.begin(EditGroup::Other, now);
                let b = &mut self.blocks[p.block];
                b.kind = BlockKind::Paragraph;
                b.indent = 0;
                self.normalize();
                return;
            }
        }
        if p.block == 0 {
            return;
        }
        self.begin(EditGroup::Other, now);
        self.join_with_previous(p.block);
    }

    /// Delete key. `to` is the next grapheme boundary, from the UI.
    pub fn delete_forward(&mut self, to: Option<usize>, now: i64) {
        if self.has_selection() {
            self.delete_selection(now);
            return;
        }
        let p = self.head;
        let len = self.blocks[p.block].text.len();
        if p.offset < len {
            let end = to.filter(|&t| t > p.offset && t <= len).unwrap_or_else(|| next_char(&self.blocks[p.block].text, p.offset));
            self.begin(EditGroup::Deleting, now);
            self.blocks[p.block].text.replace_range(p.offset..end, "");
            self.set_cursor_keep_group(p);
            return;
        }
        if p.block + 1 >= self.blocks.len() {
            return;
        }
        self.begin(EditGroup::Other, now);
        self.join_with_previous(p.block + 1);
    }

    /// Delete from the cursor to `to` (Ctrl+Backspace / Ctrl+Delete).
    pub fn delete_to(&mut self, to: Pos, now: i64) {
        if !self.has_selection() {
            self.head = self.clamp(to);
        }
        self.delete_selection(now);
    }

    /// Merge block `ix` into the one before it, cursor at the seam.
    fn join_with_previous(&mut self, ix: usize) {
        let prev_empty = self.blocks[ix - 1].text.is_empty();
        let kinds_differ = self.blocks[ix - 1].kind != self.blocks[ix].kind;
        if prev_empty && kinds_differ && !self.blocks[ix].text.is_empty() {
            // An empty block above: drop it and keep this block's formatting.
            self.blocks.remove(ix - 1);
            self.set_cursor(Pos::new(ix - 1, 0));
            return;
        }
        let b = self.blocks.remove(ix);
        let prev = &mut self.blocks[ix - 1];
        let seam = prev.text.len();
        prev.text.push_str(&b.text);
        self.set_cursor(Pos::new(ix - 1, seam));
        self.normalize();
    }

    fn set_cursor_keep_group(&mut self, p: Pos) {
        self.anchor = p;
        self.head = p;
    }

    /// Tab: indent list items in the selection one level.
    pub fn indent(&mut self, now: i64) {
        let (s, e) = self.selection();
        if self.blocks[s.block].kind.is_literal() {
            if s.block == e.block {
                self.insert_text("    ", now);
            }
            return;
        }
        let mut changed = false;
        for ix in s.block..=e.block {
            let can = ix > 0 && {
                let (prev, cur) = (&self.blocks[ix - 1], &self.blocks[ix]);
                cur.kind.is_list() && prev.kind.is_list() && prev.indent >= cur.indent && cur.indent < MAX_INDENT
            };
            if can {
                if !changed {
                    self.begin(EditGroup::Other, now);
                    changed = true;
                }
                self.blocks[ix].indent += 1;
            }
        }
    }

    /// Shift+Tab: outdent list items in the selection.
    pub fn outdent(&mut self, now: i64) {
        let (s, e) = self.selection();
        let mut changed = false;
        for ix in s.block..=e.block {
            if self.blocks[ix].indent > 0 {
                if !changed {
                    self.begin(EditGroup::Other, now);
                    changed = true;
                }
                self.blocks[ix].indent -= 1;
            }
        }
    }

    /// Change the kind of the blocks in the selection. If they all already
    /// have that kind, they go back to paragraphs.
    pub fn set_kind(&mut self, kind: BlockKind, now: i64) {
        let (s, e) = self.selection();
        let all_same = (s.block..=e.block).all(|ix| self.blocks[ix].kind == kind);
        self.begin(EditGroup::Other, now);
        for b in &mut self.blocks[s.block..=e.block] {
            b.kind = if all_same { BlockKind::Paragraph } else { kind.clone() };
            if !b.kind.is_list() {
                b.indent = 0;
            }
        }
        self.normalize();
    }

    /// Turn the selected blocks into one code block in language `lang`
    /// (empty = plain text), or code blocks back into paragraphs.
    pub fn toggle_code_block(&mut self, lang: &str, now: i64) {
        if self.plain {
            return;
        }
        let (s, e) = self.selection();
        self.begin(EditGroup::Other, now);
        if (s.block..=e.block).all(|ix| matches!(self.blocks[ix].kind, BlockKind::Code(_))) {
            for b in &mut self.blocks[s.block..=e.block] {
                b.kind = BlockKind::Paragraph;
            }
            self.normalize();
            return;
        }
        let mut text = String::new();
        let mut starts = Vec::new();
        for (i, b) in self.blocks[s.block..=e.block].iter().enumerate() {
            if i > 0 {
                text.push('\n');
            }
            starts.push(text.len());
            text.push_str(&b.text);
        }
        let map = |p: Pos| Pos::new(s.block, starts[p.block - s.block] + p.offset);
        let (anchor, head) = (map(self.anchor), map(self.head));
        self.blocks.drain(s.block + 1..=e.block);
        self.blocks[s.block] = Block::new(BlockKind::Code(lang.to_string()), text);
        self.anchor = anchor;
        self.head = head;
    }

    /// Set the language of the code block at `block` (empty = plain text).
    pub fn set_code_lang(&mut self, block: usize, lang: &str, now: i64) {
        match self.blocks.get(block).map(|b| &b.kind) {
            Some(BlockKind::Code(l)) if l != lang => {}
            _ => return,
        }
        self.begin(EditGroup::Other, now);
        self.blocks[block].kind = BlockKind::Code(lang.to_string());
    }

    /// Check or uncheck a to-do item.
    pub fn toggle_todo(&mut self, block: usize, now: i64) {
        if let BlockKind::Todo(done) = self.blocks[block].kind {
            self.begin(EditGroup::Other, now);
            self.blocks[block].kind = BlockKind::Todo(!done);
        }
    }

    /// Wrap the selection in `marker` (e.g. `**` for bold), or remove it if
    /// it is already wrapped. With no selection, inserts the pair and puts
    /// the cursor between.
    pub fn toggle_wrap(&mut self, marker: &str, now: i64) {
        self.toggle_wrap_pair(marker, marker, now);
    }

    /// Like `toggle_wrap` with different opening and closing markers
    /// (`<u>`/`</u>`, `[[`/`]]`).
    pub fn toggle_wrap_pair(&mut self, open: &str, close: &str, now: i64) {
        let (s, e) = self.selection();
        if s.block != e.block || self.blocks[s.block].kind.is_literal() {
            return;
        }
        self.begin(EditGroup::Other, now);
        let text = &mut self.blocks[s.block].text;
        let (o, c) = (open.len(), close.len());
        let wrapped = s.offset >= o && text[..s.offset].ends_with(open) && text[e.offset..].starts_with(close);
        if wrapped && s != e {
            text.replace_range(e.offset..e.offset + c, "");
            text.replace_range(s.offset - o..s.offset, "");
            self.anchor = Pos::new(s.block, s.offset - o);
            self.head = Pos::new(s.block, e.offset - o);
        } else {
            text.insert_str(e.offset, close);
            text.insert_str(s.offset, open);
            self.anchor = Pos::new(s.block, s.offset + o);
            self.head = Pos::new(s.block, e.offset + o);
        }
    }

    /// Replace byte ranges with `with` (find & replace). Ranges are
    /// `(block, range)` and must not overlap. One undo step.
    pub fn replace_ranges(&mut self, ranges: &[(usize, Range<usize>)], with: &str, now: i64) {
        if ranges.is_empty() {
            return;
        }
        self.begin(EditGroup::Other, now);
        let mut sorted = ranges.to_vec();
        sorted.sort_by_key(|(block, r)| (*block, r.start));
        for (block, r) in sorted.iter().rev() {
            if let Some(b) = self.blocks.get_mut(*block) {
                if r.end <= b.text.len() && b.text.is_char_boundary(r.start) && b.text.is_char_boundary(r.end) {
                    b.text.replace_range(r.clone(), with);
                }
            }
        }
        let (block, r) = &sorted[0];
        let c = self.clamp(Pos::new(*block, r.start + with.len()));
        self.anchor = c;
        self.head = c;
        self.normalize();
    }

    /// The selection as text for the clipboard: plain text inside one block,
    /// Markdown when it spans blocks.
    pub fn selected_text(&self) -> String {
        let (s, e) = self.selection();
        if s == e {
            return String::new();
        }
        if s.block == e.block {
            return self.blocks[s.block].text[s.offset..e.offset].to_string();
        }
        let mut out = Vec::new();
        for ix in s.block..=e.block {
            let mut b = self.blocks[ix].clone();
            let r = self.selection_in_block(ix).unwrap_or(0..0);
            b.text = b.text[r].to_string();
            out.push(b);
        }
        to_markdown(&out).trim_end_matches('\n').to_string()
    }

    // ---- [[ links --------------------------------------------------------

    /// If the cursor is inside an unfinished `[[...`, the byte offset of the
    /// `[[` and the text typed after it.
    pub fn link_query(&self) -> Option<(usize, String)> {
        if self.has_selection() {
            return None;
        }
        let p = self.head;
        let b = &self.blocks[p.block];
        if b.kind.is_literal() {
            return None;
        }
        let before = &b.text[..p.offset];
        let start = before.rfind("[[")?;
        let query = &before[start + 2..];
        if query.contains("]]") || query.contains('\n') || query.contains('[') || query.chars().count() > 80 {
            return None;
        }
        Some((start, query.to_string()))
    }

    /// Replace the unfinished `[[query` at the cursor with `[[title]]`.
    pub fn complete_link(&mut self, title: &str, now: i64) {
        let Some((start, _)) = self.link_query() else { return };
        self.begin(EditGroup::Other, now);
        let p = self.head;
        let text = &mut self.blocks[p.block].text;
        let end = if text[p.offset..].starts_with("]]") { p.offset + 2 } else { p.offset };
        let link = format!("[[{title}]]");
        text.replace_range(start..end, &link);
        self.set_cursor(Pos::new(p.block, start + link.len()));
    }
}

fn prev_char(s: &str, offset: usize) -> usize {
    s[..offset].char_indices().next_back().map(|(i, _)| i).unwrap_or(0)
}

fn next_char(s: &str, offset: usize) -> usize {
    s[offset..].chars().next().map(|c| offset + c.len_utf8()).unwrap_or(s.len())
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Start of the word before `offset` (skipping spaces first).
pub fn prev_word(s: &str, offset: usize) -> usize {
    let mut it = s[..offset].char_indices().rev().peekable();
    while let Some(&(_, c)) = it.peek() {
        if !c.is_whitespace() {
            break;
        }
        it.next();
    }
    let Some(&(i, first)) = it.peek() else { return 0 };
    let word = is_word(first);
    let mut start = i;
    for (i, c) in it {
        if c.is_whitespace() || is_word(c) != word {
            break;
        }
        start = i;
    }
    start
}

/// End of the word after `offset` (skipping spaces first).
pub fn next_word(s: &str, offset: usize) -> usize {
    let mut it = s[offset..].char_indices().map(|(i, c)| (offset + i, c)).peekable();
    while let Some(&(_, c)) = it.peek() {
        if !c.is_whitespace() {
            break;
        }
        it.next();
    }
    let Some(&(_, first)) = it.peek() else { return s.len() };
    let word = is_word(first);
    let mut end = s.len();
    for (i, c) in it {
        if c.is_whitespace() || is_word(c) != word {
            end = i;
            break;
        }
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(md: &str) -> Doc {
        Doc::from_markdown(md)
    }

    fn typed(d: &mut Doc, s: &str) {
        for ch in s.chars() {
            d.insert_text(&ch.to_string(), 0);
        }
    }

    #[test]
    fn typing_and_shortcuts() {
        let mut d = doc("");
        typed(&mut d, "## Title");
        assert_eq!(d.block(0).kind, BlockKind::Heading(2));
        assert_eq!(d.markdown(), "## Title\n");
        d.enter(0);
        typed(&mut d, "[] buy milk");
        assert_eq!(d.markdown(), "## Title\n\n- [ ] buy milk\n");
        // Shortcuts only work at the very start of a paragraph.
        d.enter(0);
        d.enter(0); // empty to-do -> paragraph
        typed(&mut d, "a - b");
        assert_eq!(d.block(2).kind, BlockKind::Paragraph);
        assert_eq!(d.block(2).text, "a - b");
    }

    #[test]
    fn undo_restores_typed_marker() {
        let mut d = doc("");
        typed(&mut d, "- ");
        assert_eq!(d.block(0).kind, BlockKind::Bullet);
        d.undo();
        assert_eq!(d.block(0).kind, BlockKind::Paragraph);
        assert_eq!(d.block(0).text, "- ");
    }

    #[test]
    fn enter_in_lists() {
        let mut d = doc("- one\n");
        d.set_cursor(Pos::new(0, 3));
        d.enter(0);
        assert_eq!(d.markdown(), "- one\n- \n");
        assert_eq!(d.blocks().len(), 2);
        assert_eq!(d.head, Pos::new(1, 0));
        // Enter on the empty item leaves the list.
        d.enter(0);
        assert_eq!(d.block(1).kind, BlockKind::Paragraph);
        // Nested empty item outdents first.
        let mut d = doc("- a\n  - \n");
        d.set_cursor(Pos::new(1, 0));
        d.enter(0);
        assert_eq!((d.block(1).kind.clone(), d.block(1).indent), (BlockKind::Bullet, 0));
    }

    #[test]
    fn enter_splits_and_todo_resets() {
        let mut d = doc("- [x] done item\n");
        d.set_cursor(Pos::new(0, 4));
        d.enter(0);
        assert_eq!(d.markdown(), "- [x] done\n- [ ]  item\n");
    }

    #[test]
    fn enter_at_heading_start_inserts_above() {
        let mut d = doc("# Title\n");
        d.enter(0);
        assert_eq!(d.blocks().len(), 2);
        assert_eq!(d.block(0).kind, BlockKind::Paragraph);
        assert_eq!(d.block(1).kind, BlockKind::Heading(1));
        assert_eq!(d.head, Pos::new(1, 0));
    }

    #[test]
    fn code_blocks() {
        let mut d = doc("");
        typed(&mut d, "```rust");
        d.enter(0);
        assert_eq!(d.block(0).kind, BlockKind::Code("rust".into()));
        typed(&mut d, "let a = 1;");
        d.enter(0);
        typed(&mut d, "- not a list");
        assert_eq!(d.block(0).text, "let a = 1;\n- not a list");
        d.enter(0);
        d.enter(0); // empty last line: leave the block
        assert_eq!(d.blocks().len(), 2);
        assert_eq!(d.markdown(), "```rust\nlet a = 1;\n- not a list\n```\n");
    }

    #[test]
    fn backspace_rules() {
        // Start of a heading: becomes a paragraph, text kept.
        let mut d = doc("# Title\n");
        d.backspace(None, 0);
        assert_eq!(d.block(0), &Block::paragraph("Title"));
        // Start of a paragraph: joins the previous block.
        let mut d = doc("one\n\ntwo\n");
        d.set_cursor(Pos::new(1, 0));
        d.backspace(None, 0);
        assert_eq!(d.blocks(), &[Block::paragraph("onetwo")]);
        assert_eq!(d.head, Pos::new(0, 3));
        // Nested item: outdents.
        let mut d = doc("- a\n  - b\n");
        d.set_cursor(Pos::new(1, 0));
        d.backspace(None, 0);
        assert_eq!(d.block(1).indent, 0);
        // Multi-byte characters.
        let mut d = doc("ışık\n");
        d.set_cursor(Pos::new(0, "ışık".len()));
        d.backspace(None, 0);
        assert_eq!(d.block(0).text, "ışı");
    }

    #[test]
    fn delete_joins_next() {
        let mut d = doc("one\n\ntwo\n");
        d.set_cursor(Pos::new(0, 3));
        d.delete_forward(None, 0);
        assert_eq!(d.blocks(), &[Block::paragraph("onetwo")]);
    }

    #[test]
    fn selection_across_blocks() {
        let mut d = doc("# Head\n\nmiddle\n\n- tail item\n");
        d.set_cursor(Pos::new(0, 2));
        d.select_to(Pos::new(2, 5));
        assert_eq!(d.selected_text(), "# ad\n\nmiddle\n\n- tail ");
        d.insert_text("X", 0);
        assert_eq!(d.markdown(), "# HeXitem\n");
    }

    #[test]
    fn paste_markdown() {
        let mut d = doc("before after\n");
        d.set_cursor(Pos::new(0, 7));
        d.insert_text("one\n\n- two\n- three", 0);
        assert_eq!(d.markdown(), "before one\n\n- two\n- threeafter\n");
        assert_eq!(d.head, Pos::new(2, 5));
        // Pasting lines into a list item makes more items.
        let mut d = doc("- a\n");
        d.set_cursor(Pos::new(0, 1));
        d.insert_text("b\nc", 0);
        assert_eq!(d.markdown(), "- ab\n- c\n");
        // Pasting into code keeps text as is.
        let mut d = doc("```\nx\n```\n");
        d.set_cursor(Pos::new(0, 1));
        d.insert_text("\n# y", 0);
        assert_eq!(d.block(0).text, "x\n# y");
    }

    #[test]
    fn undo_groups_typing() {
        let mut d = doc("");
        d.insert_text("a", 0);
        d.insert_text("b", 100);
        d.insert_text("c", 200);
        d.insert_text("d", 5_000); // after a pause: new step
        assert_eq!(d.block(0).text, "abcd");
        d.undo();
        assert_eq!(d.block(0).text, "abc");
        d.undo();
        assert_eq!(d.block(0).text, "");
        assert!(!d.undo());
        d.redo();
        d.redo();
        assert_eq!(d.block(0).text, "abcd");
    }

    #[test]
    fn indent_needs_a_parent() {
        let mut d = doc("- a\n- b\n");
        d.set_cursor(Pos::new(0, 0));
        d.indent(0);
        assert_eq!(d.block(0).indent, 0);
        d.set_cursor(Pos::new(1, 0));
        d.indent(0);
        d.indent(0);
        assert_eq!(d.block(1).indent, 1);
        d.outdent(0);
        assert_eq!(d.block(1).indent, 0);
    }

    #[test]
    fn set_kind_toggles() {
        let mut d = doc("text\n");
        d.set_kind(BlockKind::Heading(1), 0);
        assert_eq!(d.markdown(), "# text\n");
        d.set_kind(BlockKind::Heading(1), 0);
        assert_eq!(d.markdown(), "text\n");
    }

    #[test]
    fn wrap_bold() {
        let mut d = doc("make bold\n");
        d.set_cursor(Pos::new(0, 5));
        d.select_to(Pos::new(0, 9));
        d.toggle_wrap("**", 0);
        assert_eq!(d.block(0).text, "make **bold**");
        assert_eq!(d.selected_text(), "bold");
        d.toggle_wrap("**", 0);
        assert_eq!(d.block(0).text, "make bold");
    }

    #[test]
    fn link_completion() {
        let mut d = doc("see [[Kıs\n");
        d.set_cursor(Pos::new(0, "see [[Kıs".len()));
        assert_eq!(d.link_query(), Some((4, "Kıs".to_string())));
        d.complete_link("Kısayollar", 0);
        assert_eq!(d.block(0).text, "see [[Kısayollar]]");
        assert_eq!(d.link_query(), None);
        // A closed link is not a query.
        let mut d = doc("[[a]] b\n");
        d.set_cursor(Pos::new(0, 7));
        assert_eq!(d.link_query(), None);
    }

    #[test]
    fn words() {
        let s = "merhaba dünya, nasılsın";
        assert_eq!(prev_word(s, s.len()), "merhaba dünya, ".len());
        assert_eq!(next_word(s, 0), "merhaba".len());
        assert_eq!(next_word(s, "merhaba".len()), "merhaba dünya".len());
        let d = doc("merhaba dünya\n");
        let (a, b) = d.word_at(Pos::new(0, "merhaba d".len()));
        assert_eq!(&d.block(0).text[a.offset..b.offset], "dünya");
    }

    #[test]
    fn replace_ranges_is_one_step() {
        let mut d = doc("a x b x\n\nx\n");
        d.replace_ranges(&[(0, 2..3), (0, 6..7), (1, 0..1)], "yy", 0);
        assert_eq!(d.markdown(), "a yy b yy\n\nyy\n");
        d.undo();
        assert_eq!(d.markdown(), "a x b x\n\nx\n");
    }

    #[test]
    fn code_block_toggle() {
        let mut d = doc("let a = 1;\n\nlet b = 2;\n\nafter\n");
        d.set_cursor(Pos::new(0, 4));
        d.select_to(Pos::new(1, 3));
        d.toggle_code_block("", 0);
        assert_eq!(d.markdown(), "```\nlet a = 1;\nlet b = 2;\n```\n\nafter\n");
        assert_eq!(d.selection(), (Pos::new(0, 4), Pos::new(0, 14)));
        d.toggle_code_block("", 0);
        assert_eq!(d.block(0).kind, BlockKind::Paragraph);
        d.undo();
        d.undo();
        assert_eq!(d.markdown(), "let a = 1;\n\nlet b = 2;\n\nafter\n");
        // An empty line becomes an empty code block to type into.
        let mut d = doc("");
        d.toggle_code_block("sql", 0);
        typed(&mut d, "x");
        assert_eq!(d.markdown(), "```sql\nx\n```\n");
    }

    #[test]
    fn code_block_language() {
        let mut d = doc("```\nprint(1)\n```\n");
        d.set_code_lang(0, "python", 1000);
        assert_eq!(d.markdown(), "```python\nprint(1)\n```\n");
        d.set_code_lang(0, "", 2000);
        assert_eq!(d.markdown(), "```\nprint(1)\n```\n");
        d.undo();
        assert_eq!(d.markdown(), "```python\nprint(1)\n```\n");
        // Not a code block: nothing happens.
        let mut d = doc("text\n");
        d.set_code_lang(0, "rust", 0);
        assert_eq!(d.markdown(), "text\n");
    }

    #[test]
    fn plain_pages() {
        let mut d = Doc::plain("line 1\n# not heading\n");
        assert_eq!(d.blocks().len(), 1);
        d.set_cursor(d.doc_end());
        d.enter(0);
        d.enter(0);
        assert_eq!(d.blocks().len(), 1);
        d.undo();
        d.undo();
        assert_eq!(d.plain_text(), "line 1\n# not heading\n");
    }
}

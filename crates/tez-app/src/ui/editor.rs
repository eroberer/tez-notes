//! The block editor for a page.
//!
//! The document model (`tez_text::Doc`) owns the text and every editing
//! rule; this view draws the blocks, maps keys and mouse to `Doc` calls, and
//! saves the page as Markdown a moment after typing stops. Data access goes
//! through events to `TezApp`, which owns the store.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    actions, anchored, canvas, deferred, div, fill, font, img, point, prelude::*, px, size, App, Bounds, ClipboardItem, ObjectFit,
    Context, CursorStyle, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, Font, FontStyle,
    FontWeight, Hsla, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollHandle,
    SharedString, StrikethroughStyle, StyledText, Subscription, Task, TextLayout, TextRun, UTF16Selection, UnderlineStyle, Window,
};
use tez_core::seed::Lang;
use tez_core::Id;
use tez_text::from_html::{has_formatting, html_to_markdown};
use tez_text::highlight::{highlight, language_label, Token, LANGUAGES};
use tez_text::{find_all, fold, image_markdown, image_ref, inline_runs, list_numbers, parse_wiki_links, BlockKind, Doc, InlineStyle, PageKind, Pos};
use unicode_segmentation::UnicodeSegmentation;

use crate::i18n::labels;
use crate::theme::*;
use crate::ui::input::{utf16_to_utf8, utf8_to_utf16, InputEvent, TextInput};
use crate::ui::widgets::icon;

actions!(
    editor,
    [
        Enter,
        SoftBreak,
        Backspace,
        Delete,
        DeleteWordLeft,
        DeleteWordRight,
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        WordLeft,
        WordRight,
        SelectWordLeft,
        SelectWordRight,
        LineStart,
        LineEnd,
        SelectLineStart,
        SelectLineEnd,
        DocStart,
        DocEnd,
        SelectAll,
        Copy,
        Cut,
        Paste,
        Undo,
        Redo,
        Indent,
        Outdent,
        Bold,
        Italic,
        Strike,
        Underline,
        Heading1,
        Heading2,
        Heading3,
        Find,
        Escape,
    ]
);

const CONTEXT: &str = "Editor";

pub fn bind_keys(cx: &mut App) {
    let c = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("enter", Enter, c),
        KeyBinding::new("shift-enter", SoftBreak, c),
        KeyBinding::new("backspace", Backspace, c),
        KeyBinding::new("shift-backspace", Backspace, c),
        KeyBinding::new("delete", Delete, c),
        KeyBinding::new("ctrl-backspace", DeleteWordLeft, c),
        KeyBinding::new("alt-backspace", DeleteWordLeft, c),
        KeyBinding::new("ctrl-delete", DeleteWordRight, c),
        KeyBinding::new("alt-delete", DeleteWordRight, c),
        KeyBinding::new("left", Left, c),
        KeyBinding::new("right", Right, c),
        KeyBinding::new("up", Up, c),
        KeyBinding::new("down", Down, c),
        KeyBinding::new("shift-left", SelectLeft, c),
        KeyBinding::new("shift-right", SelectRight, c),
        KeyBinding::new("shift-up", SelectUp, c),
        KeyBinding::new("shift-down", SelectDown, c),
        KeyBinding::new("ctrl-left", WordLeft, c),
        KeyBinding::new("ctrl-right", WordRight, c),
        KeyBinding::new("alt-left", WordLeft, c),
        KeyBinding::new("alt-right", WordRight, c),
        KeyBinding::new("ctrl-shift-left", SelectWordLeft, c),
        KeyBinding::new("ctrl-shift-right", SelectWordRight, c),
        KeyBinding::new("alt-shift-left", SelectWordLeft, c),
        KeyBinding::new("alt-shift-right", SelectWordRight, c),
        KeyBinding::new("home", LineStart, c),
        KeyBinding::new("end", LineEnd, c),
        KeyBinding::new("cmd-left", LineStart, c),
        KeyBinding::new("cmd-right", LineEnd, c),
        KeyBinding::new("shift-home", SelectLineStart, c),
        KeyBinding::new("shift-end", SelectLineEnd, c),
        KeyBinding::new("cmd-shift-left", SelectLineStart, c),
        KeyBinding::new("cmd-shift-right", SelectLineEnd, c),
        KeyBinding::new("ctrl-home", DocStart, c),
        KeyBinding::new("ctrl-end", DocEnd, c),
        KeyBinding::new("cmd-up", DocStart, c),
        KeyBinding::new("cmd-down", DocEnd, c),
        KeyBinding::new("secondary-a", SelectAll, c),
        KeyBinding::new("secondary-c", Copy, c),
        KeyBinding::new("secondary-x", Cut, c),
        KeyBinding::new("secondary-v", Paste, c),
        KeyBinding::new("secondary-z", Undo, c),
        KeyBinding::new("secondary-shift-z", Redo, c),
        KeyBinding::new("ctrl-y", Redo, c),
        KeyBinding::new("tab", Indent, c),
        KeyBinding::new("shift-tab", Outdent, c),
        KeyBinding::new("secondary-b", Bold, c),
        KeyBinding::new("secondary-i", Italic, c),
        KeyBinding::new("secondary-shift-x", Strike, c),
        KeyBinding::new("secondary-u", Underline, c),
        KeyBinding::new("secondary-1", Heading1, c),
        KeyBinding::new("secondary-2", Heading2, c),
        KeyBinding::new("secondary-3", Heading3, c),
        KeyBinding::new("secondary-f", Find, c),
        KeyBinding::new("escape", Escape, c),
    ]);
}

/// Wait this long after the last change before saving.
const SAVE_DELAY: Duration = Duration::from_millis(500);
pub const SUGGESTION_LIMIT: usize = 8;

/// Formatting commands from the page toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Bold,
    Italic,
    Underline,
    Heading1,
    Heading2,
    Todo,
    Link,
    CodeBlock,
}

pub enum EditorEvent {
    /// The page body to store, as of `revision`. The app calls
    /// `mark_saved(revision)` once it is stored; until then the page stays
    /// unsaved and the next autosave or flush tries again.
    Save { revision: u64, body: String },
    /// The cursor is in an unfinished `[[...`: suggest pages for this text.
    LinkQuery(String),
    /// Open the page a `[[link]]` points to.
    OpenLink(String),
    /// An image was pasted: the app saves it as an attachment and calls
    /// `insert_image`.
    PasteImage(gpui::Image),
    /// A language was picked for a code block; new code blocks use it.
    CodeLang(String),
}

impl EventEmitter<EditorEvent> for PageEditor {}

struct FindBar {
    query: Entity<TextInput>,
    replace: Entity<TextInput>,
    matches: Vec<(usize, Range<usize>)>,
    current: Option<usize>,
    _subs: Vec<Subscription>,
}

/// The language list open on a code block's header.
struct LangMenu {
    block: usize,
    filter: Entity<TextInput>,
    ix: usize,
    scroll: ScrollHandle,
    _sub: Subscription,
}

pub struct PageEditor {
    pub page_id: Id,
    doc: Doc,
    lang: Lang,
    focus: FocusHandle,
    /// Layout of each block's text from the last frame (None until painted).
    layouts: Rc<RefCell<Vec<Option<TextLayout>>>>,
    /// Where the cursor was drawn, for the suggestion popup.
    cursor_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Where the editor was drawn: clicks inside it are its own.
    root_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Scroll the cursor into view on the next frame.
    autoscroll: Rc<Cell<bool>>,
    scroll: ScrollHandle,
    /// IME composition range in the cursor's block.
    marked: Option<Range<usize>>,
    selecting: bool,
    /// Column to keep when moving up and down.
    goal_x: Option<Pixels>,
    saved_revision: u64,
    save_task: Option<Task<()>>,
    link_query: Option<String>,
    suggestions: Vec<(Id, String)>,
    suggestion_ix: usize,
    find: Option<FindBar>,
    /// Where `attachments/...` image paths point.
    attachments_dir: PathBuf,
    lang_menu: Option<LangMenu>,
    /// The mouse is over a `[[page link]]` (pointer cursor).
    hover_link: bool,
    /// Language for new code blocks (the last one picked).
    code_lang: String,
}

impl PageEditor {
    pub fn new(page_id: Id, kind: PageKind, body: &str, lang: Lang, cx: &mut Context<Self>) -> Self {
        let doc = match kind {
            PageKind::Rich => Doc::from_markdown(body),
            PageKind::Plain => Doc::plain(body),
        };
        let saved_revision = doc.revision;
        Self {
            page_id,
            doc,
            lang,
            focus: cx.focus_handle(),
            layouts: Rc::default(),
            cursor_bounds: Rc::default(),
            root_bounds: Rc::default(),
            autoscroll: Rc::default(),
            scroll: ScrollHandle::new(),
            marked: None,
            selecting: false,
            goal_x: None,
            saved_revision,
            save_task: None,
            link_query: None,
            suggestions: Vec::new(),
            suggestion_ix: 0,
            find: None,
            attachments_dir: PathBuf::new(),
            lang_menu: None,
            hover_link: false,
            code_lang: String::new(),
        }
    }

    /// A click on the empty page around the text: the caret goes to the end
    /// of the nearest line, or to the end of the page below the last line.
    pub fn click_blank(&mut self, pt: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.root_bounds.get().is_some_and(|b| b.contains(&pt)) {
            return;
        }
        let Some(top) = self.layouts.borrow().iter().flatten().next().map(|l| l.bounds().top()) else { return };
        if pt.y < top {
            return;
        }
        let p = self.point_or_end(pt);
        window.focus(&self.focus);
        self.doc.set_cursor(p);
        self.goal_x = None;
        self.marked = None;
        self.refresh_link_query(cx);
        cx.notify();
    }

    /// The text position under `pt`; below the last line, the end of the page.
    fn point_or_end(&self, pt: Point<Pixels>) -> Pos {
        let bottom = self.layouts.borrow().iter().flatten().last().map(|l| l.bounds().bottom());
        if bottom.is_some_and(|b| pt.y > b) { self.doc.doc_end() } else { self.pos_for_point(pt) }
    }

    /// The caret at the end of the page, ready for typing (when a page opens).
    pub fn caret_to_end(&mut self) {
        self.doc.set_cursor(self.doc.doc_end());
        self.goal_x = None;
    }

    pub fn set_code_lang(&mut self, lang: String) {
        self.code_lang = lang;
    }

    /// Picker entries matching the filter: (label, fence name).
    fn lang_options(&self, cx: &App) -> Vec<(&'static str, &'static str)> {
        let plain = labels(self.lang).plain_text;
        let q = self.lang_menu.as_ref().map(|m| fold(m.filter.read(cx).text())).unwrap_or_default();
        std::iter::once((plain, ""))
            .chain(LANGUAGES.iter().copied())
            .filter(|(label, name)| q.is_empty() || fold(label).contains(&q) || name.starts_with(q.as_str()))
            .collect()
    }

    fn open_lang_menu(&mut self, block: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.lang_menu.as_ref().is_some_and(|m| m.block == block) {
            self.close_lang_menu(window, cx);
            return;
        }
        let filter = cx.new(|cx| TextInput::new(labels(self.lang).language, cx).with_size(13.));
        let sub = cx.subscribe_in(&filter, window, |this, _, ev: &InputEvent, window, cx| {
            let n = this.lang_options(cx).len();
            let Some(menu) = &mut this.lang_menu else { return };
            match ev {
                InputEvent::Changed => menu.ix = 0,
                InputEvent::Nav(d) if n > 0 => {
                    menu.ix = (menu.ix as i32 + d).rem_euclid(n as i32) as usize;
                    menu.scroll.scroll_to_item(menu.ix);
                }
                InputEvent::Submit { .. } => {
                    let ix = menu.ix;
                    this.pick_lang(ix, window, cx);
                    return;
                }
                InputEvent::Cancel => {
                    this.close_lang_menu(window, cx);
                    return;
                }
                _ => {}
            }
            cx.notify();
        });
        // Start on the block's current language.
        let current = match &self.doc.block(block).kind {
            BlockKind::Code(l) => tez_text::highlight::canonical_language(l).unwrap_or(""),
            _ => "",
        };
        self.lang_menu = Some(LangMenu { block, filter: filter.clone(), ix: 0, scroll: ScrollHandle::new(), _sub: sub });
        let ix = self.lang_options(cx).iter().position(|(_, n)| *n == current).unwrap_or(0);
        if let Some(m) = &mut self.lang_menu {
            m.ix = ix;
            m.scroll.scroll_to_item(ix);
        }
        window.focus(&filter.focus_handle(cx));
        cx.notify();
    }

    fn close_lang_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lang_menu = None;
        window.focus(&self.focus);
        cx.notify();
    }

    fn pick_lang(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(block) = self.lang_menu.as_ref().map(|m| m.block) else { return };
        let Some(&(_, name)) = self.lang_options(cx).get(ix) else { return };
        self.close_lang_menu(window, cx);
        if block >= self.doc.blocks().len() {
            return;
        }
        if self.doc.head.block != block {
            self.doc.set_cursor(Pos::new(block, self.doc.block(block).text.len()));
        }
        self.doc.set_code_lang(block, name, Self::now());
        self.code_lang = name.to_string();
        cx.emit(EditorEvent::CodeLang(self.code_lang.clone()));
        self.changed(cx);
    }

    fn render_lang_menu(&self, block: usize, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let menu = self.lang_menu.as_ref().filter(|m| m.block == block)?;
        let options = self.lang_options(cx);
        let current = match &self.doc.block(block).kind {
            BlockKind::Code(l) => tez_text::highlight::canonical_language(l).unwrap_or(""),
            _ => "",
        };
        let list = div()
            .id("lang-menu")
            .w(px(200.))
            .p_1()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(RAISED))
            .shadow_lg()
            .flex()
            .flex_col()
            .text_size(px(13.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close_lang_menu(window, cx)))
            .child(div().px_2().py_1().mb_1().border_b_1().border_color(rgb(BORDER)).child(menu.filter.clone()))
            .child(
                div()
                    .id("lang-list")
                    .max_h(px(280.))
                    .overflow_y_scroll()
                    .track_scroll(&menu.scroll)
                    .flex()
                    .flex_col()
                    .children(options.into_iter().enumerate().map(|(i, (label, name))| {
                        div()
                            .id(("lang", i))
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_2()
                            .py(px(5.))
                            .rounded(px(6.))
                            .text_color(rgb(TEXT))
                            .cursor(CursorStyle::PointingHand)
                            .when(i == menu.ix, |d| d.bg(rgb(SELECTED)))
                            .hover(|s| s.bg(rgb(SELECTED)))
                            .child(label)
                            .when(name == current, |d| d.child(div().text_color(rgb(MUTED)).child("✓")))
                            .on_click(cx.listener(move |this, _, window, cx| this.pick_lang(i, window, cx)))
                    })),
            );
        // Just under the language name; kept inside the window.
        Some(deferred(anchored().offset(point(px(0.), px(22.))).snap_to_window_with_margin(px(8.)).child(list)).with_priority(1))
    }

    pub fn set_attachments_dir(&mut self, dir: PathBuf) {
        self.attachments_dir = dir;
    }

    /// The file an image block shows: `attachments/name` (Tez's own
    /// attachments, wherever that folder is), an absolute path or a
    /// `file://` URL. Web images are not loaded (no network).
    fn image_path(&self, src: &str) -> Option<PathBuf> {
        let src = src.replace("%20", " ");
        if let Some(name) = src.strip_prefix("attachments/") {
            return Some(self.attachments_dir.join(name));
        }
        let path = PathBuf::from(src.strip_prefix("file://").unwrap_or(&src));
        path.is_absolute().then_some(path)
    }

    /// Put `![alt](src)` on its own line after the cursor's block.
    pub fn insert_image(&mut self, alt: &str, src: &str, cx: &mut Context<Self>) {
        if self.doc.is_plain() {
            return;
        }
        let now = Self::now();
        let head = self.doc.head;
        if !self.doc.block(head.block).text.is_empty() {
            let end = Pos::new(head.block, self.doc.block(head.block).text.len());
            self.doc.set_cursor(end);
            self.doc.enter(now);
        }
        self.doc.insert_text(&image_markdown(alt, src), now);
        self.doc.enter(now);
        self.doc.break_undo_group();
        self.changed(cx);
    }

    pub fn scroll_handle(&self) -> &ScrollHandle {
        &self.scroll
    }

    fn body(&self) -> String {
        if self.doc.is_plain() {
            self.doc.plain_text()
        } else {
            self.doc.markdown()
        }
    }

    /// The revision and body if the text changed since the last save. It
    /// counts as saved only after `mark_saved`.
    pub fn take_unsaved(&mut self) -> Option<(u64, String)> {
        self.save_task = None;
        if self.doc.revision == self.saved_revision {
            return None;
        }
        Some((self.doc.revision, self.body()))
    }

    /// The text as of `revision` is stored. Later edits stay unsaved.
    pub fn mark_saved(&mut self, revision: u64) {
        self.saved_revision = revision;
    }

    #[cfg(test)]
    pub fn is_dirty(&self) -> bool {
        self.doc.revision != self.saved_revision
    }

    fn flush(&mut self, cx: &mut Context<Self>) {
        if let Some((revision, body)) = self.take_unsaved() {
            cx.emit(EditorEvent::Save { revision, body });
        }
    }

    pub fn set_suggestions(&mut self, list: Vec<(Id, String)>, cx: &mut Context<Self>) {
        self.suggestions = list;
        self.suggestion_ix = 0;
        cx.notify();
    }

    fn now() -> i64 {
        tez_core::time::now_ms()
    }

    /// After any change to the text: save later, refresh find matches and
    /// link suggestions, keep the cursor visible.
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.goal_x = None;
        self.autoscroll.set(true);
        if self.doc.revision != self.saved_revision {
            self.save_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SAVE_DELAY).await;
                let _ = this.update(cx, |this, cx| this.flush(cx));
            }));
        }
        self.refresh_find(cx);
        self.refresh_link_query(cx);
        cx.notify();
    }

    /// After the cursor moved without a change.
    fn moved(&mut self, cx: &mut Context<Self>) {
        self.autoscroll.set(true);
        self.marked = None;
        self.refresh_link_query(cx);
        cx.notify();
    }

    fn refresh_link_query(&mut self, cx: &mut Context<Self>) {
        let q = self.doc.link_query().map(|(_, q)| q);
        if q != self.link_query {
            self.link_query = q.clone();
            match q {
                Some(q) => cx.emit(EditorEvent::LinkQuery(q)),
                None => self.suggestions.clear(),
            }
        }
    }

    fn suggesting(&self) -> bool {
        self.link_query.is_some() && !self.suggestions.is_empty()
    }

    fn accept_suggestion(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some((_, title)) = self.suggestions.get(ix).cloned() {
            self.doc.complete_link(&title, Self::now());
            self.suggestions.clear();
            self.changed(cx);
        }
    }

    // ---- positions from the last layout ----------------------------------

    fn layout(&self, block: usize) -> Option<TextLayout> {
        self.layouts.borrow().get(block).cloned().flatten()
    }

    fn point_for(&self, p: Pos) -> Option<Point<Pixels>> {
        self.layout(p.block)?.position_for_index(p.offset)
    }

    /// The document position under a window point.
    fn pos_for_point(&self, pt: Point<Pixels>) -> Pos {
        let layouts = self.layouts.borrow();
        let mut best: Option<(usize, TextLayout)> = None;
        for (ix, l) in layouts.iter().enumerate() {
            let Some(l) = l else { continue };
            let b = l.bounds();
            best = Some((ix, l.clone()));
            if pt.y <= b.bottom() {
                break;
            }
        }
        drop(layouts);
        let Some((block, l)) = best else { return self.doc.head };
        let b = l.bounds();
        let y = pt.y.clamp(b.top(), b.bottom() - px(1.));
        let offset = match l.index_for_position(point(pt.x, y)) {
            Ok(i) | Err(i) => i,
        };
        self.doc.clamp(Pos::new(block, offset))
    }

    /// One visual line up (`dir` = -1) or down (+1) from `p`.
    fn vertical(&mut self, p: Pos, dir: i32) -> Pos {
        let Some(l) = self.layout(p.block) else {
            return self.block_step(p, dir);
        };
        let Some(cur) = l.position_for_index(p.offset) else {
            return self.block_step(p, dir);
        };
        let lh = l.line_height();
        let x = *self.goal_x.get_or_insert(cur.x);
        let target_y = cur.y + lh / 2. + lh * dir as f32;
        let b = l.bounds();
        if target_y >= b.top() && target_y < b.bottom() {
            let ix = match l.index_for_position(point(x, target_y)) {
                Ok(i) | Err(i) => i,
            };
            return self.doc.clamp(Pos::new(p.block, ix));
        }
        let next = p.block as i64 + dir as i64;
        if next < 0 {
            return Pos::new(0, 0);
        }
        if next as usize >= self.doc.blocks().len() {
            return self.doc.doc_end();
        }
        let next = next as usize;
        let Some(nl) = self.layout(next) else { return self.block_step(p, dir) };
        let nb = nl.bounds();
        let y = if dir < 0 { nb.bottom() - nl.line_height() / 2. } else { nb.top() + nl.line_height() / 2. };
        let ix = match nl.index_for_position(point(x, y)) {
            Ok(i) | Err(i) => i,
        };
        self.doc.clamp(Pos::new(next, ix))
    }

    fn block_step(&self, p: Pos, dir: i32) -> Pos {
        if dir < 0 {
            if p.block == 0 {
                Pos::new(0, 0)
            } else {
                Pos::new(p.block - 1, 0)
            }
        } else if p.block + 1 < self.doc.blocks().len() {
            Pos::new(p.block + 1, 0)
        } else {
            self.doc.doc_end()
        }
    }

    /// Start or end of the visual line around `p`.
    fn line_edge(&self, p: Pos, end: bool) -> Pos {
        let text = &self.doc.block(p.block).text;
        let fallback = || {
            // The hard line (between line breaks) inside the block.
            if end {
                Pos::new(p.block, text[p.offset..].find('\n').map(|i| p.offset + i).unwrap_or(text.len()))
            } else {
                Pos::new(p.block, text[..p.offset].rfind('\n').map(|i| i + 1).unwrap_or(0))
            }
        };
        let (Some(l), Some(cur)) = (self.layout(p.block), self.point_for(p)) else { return fallback() };
        let b = l.bounds();
        let y = cur.y + l.line_height() / 2.;
        let x = if end { b.right() + px(1000.) } else { b.left() - px(1000.) };
        let ix = match l.index_for_position(point(x, y)) {
            Ok(i) | Err(i) => i,
        };
        // Don't step past a line break onto the next line.
        let hard = fallback();
        let ix = if end { ix.min(hard.offset) } else { ix.max(hard.offset) };
        self.doc.clamp(Pos::new(p.block, ix))
    }

    fn prev_grapheme(&self, p: Pos) -> Option<usize> {
        let t = &self.doc.block(p.block).text;
        t.grapheme_indices(true).rev().find_map(|(i, _)| (i < p.offset).then_some(i))
    }

    fn next_grapheme(&self, p: Pos) -> Option<usize> {
        let t = &self.doc.block(p.block).text;
        t.grapheme_indices(true).find_map(|(i, _)| (i > p.offset).then_some(i)).or(Some(t.len()))
    }

    // ---- actions -----------------------------------------------------------

    fn move_cursor(&mut self, to: Pos, extend: bool, cx: &mut Context<Self>) {
        let goal = self.goal_x;
        if extend {
            self.doc.select_to(to);
        } else {
            self.doc.set_cursor(to);
        }
        self.goal_x = goal;
        self.moved(cx);
    }

    fn enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        if self.suggesting() {
            self.accept_suggestion(self.suggestion_ix, cx);
            return;
        }
        self.doc.enter(Self::now());
        self.changed(cx);
    }

    fn soft_break(&mut self, _: &SoftBreak, _: &mut Window, cx: &mut Context<Self>) {
        self.doc.soft_break(Self::now());
        self.changed(cx);
    }

    fn backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.prev_grapheme(self.doc.head);
        self.doc.backspace(to, Self::now());
        self.changed(cx);
    }

    fn delete(&mut self, _: &Delete, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.next_grapheme(self.doc.head);
        self.doc.delete_forward(to, Self::now());
        self.changed(cx);
    }

    fn delete_word_left(&mut self, _: &DeleteWordLeft, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.doc.word_left(self.doc.head);
        self.doc.delete_to(to, Self::now());
        self.changed(cx);
    }

    fn delete_word_right(&mut self, _: &DeleteWordRight, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.doc.word_right(self.doc.head);
        self.doc.delete_to(to, Self::now());
        self.changed(cx);
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        let to = if self.doc.has_selection() {
            self.doc.selection().0
        } else {
            match self.prev_grapheme(self.doc.head) {
                Some(i) => Pos::new(self.doc.head.block, i),
                None => self.doc.pos_left(self.doc.head),
            }
        };
        self.move_cursor(to, false, cx);
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        let to = if self.doc.has_selection() { self.doc.selection().1 } else { self.grapheme_right(self.doc.head) };
        self.move_cursor(to, false, cx);
    }

    fn grapheme_right(&self, p: Pos) -> Pos {
        if p.offset < self.doc.block(p.block).text.len() {
            Pos::new(p.block, self.next_grapheme(p).unwrap_or(p.offset))
        } else {
            self.doc.pos_right(p)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        let h = self.doc.head;
        let to = match self.prev_grapheme(h) {
            Some(i) => Pos::new(h.block, i),
            None => self.doc.pos_left(h),
        };
        self.move_cursor(to, true, cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.grapheme_right(self.doc.head);
        self.move_cursor(to, true, cx);
    }

    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        if self.suggesting() {
            self.suggestion_ix = self.suggestion_ix.saturating_sub(1);
            cx.notify();
            return;
        }
        let to = if self.doc.has_selection() { self.doc.selection().0 } else { self.vertical(self.doc.head, -1) };
        self.move_cursor(to, false, cx);
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        if self.suggesting() {
            self.suggestion_ix = (self.suggestion_ix + 1).min(self.suggestions.len() - 1);
            cx.notify();
            return;
        }
        let to = if self.doc.has_selection() { self.doc.selection().1 } else { self.vertical(self.doc.head, 1) };
        self.move_cursor(to, false, cx);
    }

    fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.vertical(self.doc.head, -1);
        self.move_cursor(to, true, cx);
    }

    fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.vertical(self.doc.head, 1);
        self.move_cursor(to, true, cx);
    }

    fn word_left(&mut self, _: &WordLeft, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.doc.word_left(self.doc.head);
        self.move_cursor(to, false, cx);
    }

    fn word_right(&mut self, _: &WordRight, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.doc.word_right(self.doc.head);
        self.move_cursor(to, false, cx);
    }

    fn select_word_left(&mut self, _: &SelectWordLeft, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.doc.word_left(self.doc.head);
        self.move_cursor(to, true, cx);
    }

    fn select_word_right(&mut self, _: &SelectWordRight, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.doc.word_right(self.doc.head);
        self.move_cursor(to, true, cx);
    }

    fn line_start(&mut self, _: &LineStart, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_edge(self.doc.head, false);
        self.move_cursor(to, false, cx);
    }

    fn line_end(&mut self, _: &LineEnd, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_edge(self.doc.head, true);
        self.move_cursor(to, false, cx);
    }

    fn select_line_start(&mut self, _: &SelectLineStart, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_edge(self.doc.head, false);
        self.move_cursor(to, true, cx);
    }

    fn select_line_end(&mut self, _: &SelectLineEnd, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_edge(self.doc.head, true);
        self.move_cursor(to, true, cx);
    }

    fn doc_start(&mut self, _: &DocStart, _: &mut Window, cx: &mut Context<Self>) {
        self.move_cursor(Pos::default(), false, cx);
    }

    fn doc_end(&mut self, _: &DocEnd, _: &mut Window, cx: &mut Context<Self>) {
        let end = self.doc.doc_end();
        self.move_cursor(end, false, cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.doc.select_all();
        cx.notify();
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if self.doc.has_selection() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.doc.selected_text()));
        }
    }

    fn cut(&mut self, _: &Cut, _: &mut Window, cx: &mut Context<Self>) {
        if self.doc.has_selection() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.doc.selected_text()));
            self.doc.delete_selection(Self::now());
            self.changed(cx);
        }
    }

    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else { return };
        if !self.doc.is_plain() {
            let image = item.entries().iter().find_map(|e| match e {
                gpui::ClipboardEntry::Image(img) => Some(img.clone()),
                _ => None,
            });
            if let Some(img) = image {
                cx.emit(EditorEvent::PasteImage(img));
                return;
            }
            // Word, Outlook, web pages: keep headings, lists, bold, tables.
            if let Some(md) = clipboard_html().filter(|h| has_formatting(h)).map(|h| html_to_markdown(&h)).filter(|m| !m.is_empty()) {
                self.doc.insert_text(&md, Self::now());
                self.doc.break_undo_group();
                self.changed(cx);
                return;
            }
        }
        if let Some(text) = item.text() {
            self.doc.insert_text(&text, Self::now());
            self.doc.break_undo_group();
            self.changed(cx);
        }
    }

    fn undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        if self.doc.undo() {
            self.changed(cx);
        }
    }

    fn redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        if self.doc.redo() {
            self.changed(cx);
        }
    }

    fn indent(&mut self, _: &Indent, _: &mut Window, cx: &mut Context<Self>) {
        if self.suggesting() {
            self.accept_suggestion(self.suggestion_ix, cx);
            return;
        }
        self.doc.indent(Self::now());
        self.changed(cx);
    }

    fn outdent(&mut self, _: &Outdent, _: &mut Window, cx: &mut Context<Self>) {
        self.doc.outdent(Self::now());
        self.changed(cx);
    }

    fn wrap(&mut self, marker: &str, cx: &mut Context<Self>) {
        if !self.doc.is_plain() {
            self.doc.toggle_wrap(marker, Self::now());
            self.changed(cx);
        }
    }

    fn bold(&mut self, _: &Bold, _: &mut Window, cx: &mut Context<Self>) {
        self.wrap("**", cx);
    }

    fn italic(&mut self, _: &Italic, _: &mut Window, cx: &mut Context<Self>) {
        self.wrap("*", cx);
    }

    fn strike(&mut self, _: &Strike, _: &mut Window, cx: &mut Context<Self>) {
        self.wrap("~~", cx);
    }

    fn underline(&mut self, _: &Underline, _: &mut Window, cx: &mut Context<Self>) {
        self.format(Format::Underline, cx);
    }

    /// Apply a toolbar command to the selection.
    pub fn format(&mut self, f: Format, cx: &mut Context<Self>) {
        if self.doc.is_plain() {
            return;
        }
        match f {
            Format::Bold => self.wrap("**", cx),
            Format::Italic => self.wrap("*", cx),
            Format::Underline => {
                self.doc.toggle_wrap_pair("<u>", "</u>", Self::now());
                self.changed(cx);
            }
            Format::Heading1 => self.heading(1, cx),
            Format::Heading2 => self.heading(2, cx),
            Format::Todo => {
                self.doc.set_kind(BlockKind::Todo(false), Self::now());
                self.changed(cx);
            }
            Format::CodeBlock => {
                self.doc.toggle_code_block(&self.code_lang.clone(), Self::now());
                self.changed(cx);
            }
            Format::Link => {
                self.doc.toggle_wrap_pair("[[", "]]", Self::now());
                // Ask for suggestions even if the query text didn't change.
                self.link_query = None;
                self.changed(cx);
            }
        }
    }

    pub fn focus_editor(&self, window: &mut Window) {
        window.focus(&self.focus);
    }

    fn heading(&mut self, level: u8, cx: &mut Context<Self>) {
        if !self.doc.is_plain() {
            self.doc.set_kind(BlockKind::Heading(level), Self::now());
            self.changed(cx);
        }
    }

    fn heading1(&mut self, _: &Heading1, _: &mut Window, cx: &mut Context<Self>) {
        self.heading(1, cx);
    }

    fn heading2(&mut self, _: &Heading2, _: &mut Window, cx: &mut Context<Self>) {
        self.heading(2, cx);
    }

    fn heading3(&mut self, _: &Heading3, _: &mut Window, cx: &mut Context<Self>) {
        self.heading(3, cx);
    }

    fn escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<Self>) {
        if self.suggesting() {
            self.suggestions.clear();
        } else if self.doc.has_selection() {
            self.doc.set_cursor(self.doc.head);
        }
        cx.notify();
    }

    // ---- mouse -------------------------------------------------------------

    fn on_mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus);
        let p = self.point_or_end(ev.position);
        self.goal_x = None;

        // A click on a [[page link]] opens the page, unless the caret is
        // already inside that link (then the click edits it, like Shift+click).
        if ev.click_count == 1 && !ev.modifiers.shift {
            if let Some(l) = self.link_at(p) {
                let editing = self.doc.head.block == p.block && l.range.contains(&self.doc.head.offset) && !self.doc.has_selection();
                if !editing || ev.modifiers.secondary() {
                    self.hover_link = false;
                    cx.emit(EditorEvent::OpenLink(l.target));
                    return;
                }
            }
        }

        match ev.click_count {
            2 => {
                let (a, b) = self.doc.word_at(p);
                self.doc.set_cursor(a);
                self.doc.select_to(b);
            }
            n if n >= 3 => {
                self.doc.set_cursor(Pos::new(p.block, 0));
                self.doc.select_to(Pos::new(p.block, self.doc.block(p.block).text.len()));
            }
            _ if ev.modifiers.shift => self.doc.select_to(p),
            _ => {
                self.doc.set_cursor(p);
                self.selecting = true;
            }
        }
        self.marked = None;
        self.refresh_link_query(cx);
        cx.notify();
    }

    /// The `[[page link]]` under `p`, if any (strictly inside it).
    fn link_at(&self, p: Pos) -> Option<tez_text::WikiLink> {
        let text = &self.doc.block(p.block).text;
        parse_wiki_links(text).into_iter().find(|l| l.range.start < p.offset && p.offset < l.range.end)
    }

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if ev.pressed_button.is_none() && !self.layouts.borrow().is_empty() {
            let over = self.link_at(self.pos_for_point(ev.position)).is_some();
            if over != self.hover_link {
                self.hover_link = over;
                cx.notify();
            }
        }
        if self.selecting && ev.pressed_button == Some(MouseButton::Left) {
            let p = self.pos_for_point(ev.position);
            if p != self.doc.head {
                self.doc.select_to(p);
                cx.notify();
            }
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    // ---- find & replace ----------------------------------------------------

    fn open_find(&mut self, _: &Find, window: &mut Window, cx: &mut Context<Self>) {
        let t = labels(self.lang);
        let selected = {
            let s = self.doc.selected_text();
            (!s.is_empty() && !s.contains('\n')).then_some(s)
        };
        if self.find.is_none() {
            let query = cx.new(|cx| TextInput::new(t.find_in_page, cx));
            let replace = cx.new(|cx| TextInput::new(t.replace_with, cx));
            let subs = vec![
                cx.subscribe_in(&query, window, |this, _, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Changed => {
                        this.refresh_find(cx);
                        this.jump_to_match(0, cx);
                    }
                    InputEvent::Submit { back } => this.jump_to_match(if *back { -1 } else { 1 }, cx),
                    InputEvent::Cancel => this.close_find(window, cx),
                    _ => {}
                }),
                cx.subscribe_in(&replace, window, |this, _, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Submit { .. } => this.replace_current(cx),
                    InputEvent::Cancel => this.close_find(window, cx),
                    _ => {}
                }),
            ];
            self.find = Some(FindBar { query, replace, matches: Vec::new(), current: None, _subs: subs });
        }
        let find = self.find.as_ref().expect("just set");
        let query = find.query.clone();
        if let Some(s) = selected {
            query.update(cx, |q, cx| q.set_text(s, cx));
        } else {
            let text = query.read(cx).text().to_string();
            query.update(cx, |q, cx| q.set_text(text, cx));
        }
        window.focus(&query.focus_handle(cx));
        cx.notify();
    }

    fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find = None;
        window.focus(&self.focus);
        cx.notify();
    }

    fn refresh_find(&mut self, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else { return };
        let q = find.query.read(cx).text().to_string();
        find.matches = if q.is_empty() { Vec::new() } else { find_all(self.doc.blocks(), &q) };
        find.current = find.current.filter(|&c| c < find.matches.len());
    }

    /// Select a match: `dir` 0 = first at or after the cursor, ±1 = next/previous.
    fn jump_to_match(&mut self, dir: i32, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else { return };
        let n = find.matches.len();
        if n == 0 {
            find.current = None;
            cx.notify();
            return;
        }
        let ix = match (dir, find.current) {
            (0, _) | (_, None) => {
                let (from, _) = self.doc.selection();
                find.matches.iter().position(|(b, r)| Pos::new(*b, r.start) >= from).unwrap_or(0)
            }
            (d, Some(c)) if d > 0 => (c + 1) % n,
            (_, Some(c)) => (c + n - 1) % n,
        };
        find.current = Some(ix);
        let (block, r) = find.matches[ix].clone();
        self.doc.set_cursor(Pos::new(block, r.start));
        self.doc.select_to(Pos::new(block, r.end));
        self.autoscroll.set(true);
        cx.notify();
    }

    fn replace_current(&mut self, cx: &mut Context<Self>) {
        let Some(find) = &self.find else { return };
        let Some(c) = find.current else {
            self.jump_to_match(0, cx);
            return;
        };
        let with = find.replace.read(cx).text().to_string();
        let m = find.matches[c].clone();
        self.doc.replace_ranges(&[m], &with, Self::now());
        self.changed(cx);
        self.jump_to_match(0, cx);
    }

    fn replace_all(&mut self, cx: &mut Context<Self>) {
        let Some(find) = &self.find else { return };
        let with = find.replace.read(cx).text().to_string();
        let matches = find.matches.clone();
        self.doc.replace_ranges(&matches, &with, Self::now());
        self.changed(cx);
    }

    // ---- drawing -----------------------------------------------------------

    /// Text runs for one block: inline Markdown styles, find matches, IME.
    fn runs_for(&self, ix: usize, base: &Font, mono: &Font, color: Hsla, done: bool) -> Vec<TextRun> {
        let b = self.doc.block(ix);
        let text = &b.text;
        if text.is_empty() {
            return Vec::new();
        }
        let literal = b.kind.is_literal();
        let styles: Vec<(Range<usize>, InlineStyle)> =
            if literal { vec![(0..text.len(), InlineStyle::default())] } else { inline_runs(text) };
        let (matches, current): (Vec<Range<usize>>, Option<Range<usize>>) = match &self.find {
            Some(f) => (
                f.matches.iter().filter(|(bi, _)| *bi == ix).map(|(_, r)| r.clone()).collect(),
                f.current.and_then(|c| f.matches.get(c)).filter(|(bi, _)| *bi == ix).map(|(_, r)| r.clone()),
            ),
            None => (Vec::new(), None),
        };
        let marked = if self.doc.head.block == ix { self.marked.clone() } else { None };
        let syntax = match &b.kind {
            BlockKind::Code(lang) if !self.doc.is_plain() => highlight(lang, text),
            _ => Vec::new(),
        };

        // `[[page links]]`, brackets included, get one shaded chip.
        let wiki: Vec<Range<usize>> = if literal { Vec::new() } else { parse_wiki_links(text).into_iter().map(|l| l.range).collect() };
        let in_wiki = |p: usize| wiki.iter().any(|r| r.start <= p && p < r.end);

        // All places where some style changes.
        let mut cuts: Vec<usize> = vec![0, text.len()];
        cuts.extend(styles.iter().map(|(r, _)| r.start));
        cuts.extend(syntax.iter().map(|(r, _)| r.start));
        for r in matches.iter().chain(marked.iter()) {
            cuts.push(r.start);
            cuts.push(r.end);
        }
        cuts.retain(|&c| c <= text.len() && text.is_char_boundary(c));
        cuts.sort_unstable();
        cuts.dedup();

        let mut runs = Vec::new();
        let (mut si, mut ti) = (0, 0);
        for w in cuts.windows(2) {
            let (start, end) = (w[0], w[1]);
            if start == end {
                continue;
            }
            while si + 1 < styles.len() && styles[si].0.end <= start {
                si += 1;
            }
            let s = styles[si].1;
            let mut f = if s.code || literal { mono.clone() } else { base.clone() };
            if s.bold {
                f.weight = FontWeight::BOLD;
            }
            if s.italic {
                f.style = FontStyle::Italic;
            }
            let mut c = color;
            while ti < syntax.len() && syntax[ti].0.end <= start {
                ti += 1;
            }
            if let Some((_, tok)) = syntax.get(ti).filter(|(r, _)| r.start <= start) {
                let col = match tok {
                    Token::Keyword => Some(SYN_KEYWORD),
                    Token::String => Some(SYN_STRING),
                    Token::Comment => Some(SYN_COMMENT),
                    Token::Number => Some(SYN_NUMBER),
                    Token::Type => Some(SYN_TYPE),
                    Token::Plain => None,
                };
                if let Some(col) = col {
                    c = rgb(col).into();
                }
                if *tok == Token::Comment {
                    f.style = FontStyle::Italic;
                }
            }
            if s.marker {
                c = rgb(MARKER).into();
            } else if s.wiki_link {
                // Page links look like a tag, not like a web address.
                c = rgb(ACCENT_TEXT).into();
                f.weight = FontWeight::MEDIUM;
            } else if s.link {
                c = rgb(ACCENT_TEXT).into();
            } else if s.code {
                c = rgb(TEXT).into();
            }
            let mut bg = if s.highlight {
                Some(rgb(HIGHLIGHT).into())
            } else if s.code {
                Some(rgb(RAISED).into())
            } else if s.wiki_link || (s.marker && in_wiki(start)) {
                Some(rgb(TINT).into())
            } else {
                None
            };
            let is_current = current.as_ref().is_some_and(|r| r.start <= start && end <= r.end);
            if is_current {
                bg = Some(rgb(ACCENT).into());
                c = rgb(SURFACE).into();
            } else if matches.iter().any(|r| r.start <= start && end <= r.end) {
                bg = Some(rgba(FIND_MATCH).into());
            }
            let strike = s.strike || done;
            let underline_marked = marked.as_ref().is_some_and(|r| r.start <= start && end <= r.end);
            runs.push(TextRun {
                len: end - start,
                font: f,
                color: c,
                background_color: bg,
                underline: (underline_marked || s.link || s.underline)
                    .then(|| UnderlineStyle { color: Some(c), thickness: px(1.), wavy: false }),
                strikethrough: strike.then(|| StrikethroughStyle { thickness: px(1.), color: Some(c) }),
            });
        }
        runs
    }

    fn render_block(&self, ix: usize, number: Option<usize>, focused: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let b = self.doc.block(ix);
        let base = window.text_style().font();
        let mono = font(MONO_FONT);
        let done = matches!(b.kind, BlockKind::Todo(true));

        let (size_px, line_px, color, weight) = match &b.kind {
            BlockKind::Heading(1) => (24., 32., TEXT, FontWeight::BOLD),
            BlockKind::Heading(2) => (19., 28., TEXT, FontWeight::SEMIBOLD),
            BlockKind::Heading(_) => (16., 24., TEXT, FontWeight::SEMIBOLD),
            BlockKind::Code(_) | BlockKind::Raw => (13., 21., TEXT_2, FontWeight::NORMAL),
            BlockKind::Todo(true) => (15., 26., MUTED, FontWeight::NORMAL),
            BlockKind::Todo(false) | BlockKind::Bullet | BlockKind::Numbered => (15., 26., TEXT, FontWeight::NORMAL),
            BlockKind::Paragraph | BlockKind::Quote => (15., 26., TEXT_2, FontWeight::NORMAL),
        };
        let mut base = base;
        base.weight = weight;
        let color: Hsla = rgb(color).into();
        let runs = self.runs_for(ix, &base, &mono, color, done);
        let display: SharedString = b.text.clone().into();
        let text = StyledText::new(display).with_runs(runs);
        let layout = text.layout().clone();

        // Selection and cursor, drawn over the text once it is laid out.
        let layouts = self.layouts.clone();
        let sel = self.doc.selection_in_block(ix);
        let cursor = (self.doc.head.block == ix).then_some(self.doc.head.offset);
        let cursor_bounds = self.cursor_bounds.clone();
        let autoscroll = self.autoscroll.clone();
        let scroll = self.scroll.clone();
        let entity = cx.entity();
        let focus = self.focus.clone();
        let text_len = b.text.len();
        let overlay = canvas(
            {
                let layout = layout.clone();
                move |_, _, _| {
                    if let Some(slot) = layouts.borrow_mut().get_mut(ix) {
                        *slot = Some(layout.clone());
                    }
                    layout
                }
            },
            move |bounds, layout, window, cx| {
                let lh = layout.line_height();
                if let Some(r) = sel {
                    // The block's own text, plus a little past the end when the
                    // selection continues into the next block.
                    let r_end = r.end;
                    for rect in selection_rects(&layout, r, bounds) {
                        window.paint_quad(fill(rect, rgba(SELECTION)));
                    }
                    if r_end == text_len && text_len == 0 {
                        window.paint_quad(fill(Bounds::new(bounds.origin, size(px(6.), lh)), rgba(SELECTION)));
                    }
                }
                if let Some(off) = cursor {
                    if let Some(p) = layout.position_for_index(off) {
                        let caret = Bounds::new(p, size(px(1.5), lh));
                        cursor_bounds.set(Some(caret));
                        if focused {
                            window.paint_quad(fill(caret, rgb(ACCENT)));
                        }
                        if autoscroll.replace(false) {
                            scroll_into_view(&scroll, caret, window);
                        }
                    }
                    window.handle_input(&focus, ElementInputHandler::new(bounds, entity), cx);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let text_box = div()
            .relative()
            .flex_1()
            .min_w_0()
            .text_size(px(size_px))
            .line_height(px(line_px))
            .text_color(color)
            .child(text)
            .child(overlay);

        let gutter = |content: gpui::AnyElement| div().flex_none().w(px(28.)).h(px(line_px)).flex().items_center().child(content);
        let indent = px(24. * b.indent as f32);
        let row = div().flex().items_start().pl(indent);
        match &b.kind {
            BlockKind::Bullet => row
                .child(gutter(div().text_color(rgb(MUTED)).text_size(px(14.)).child("•").into_any_element()))
                .child(text_box)
                .into_any_element(),
            BlockKind::Numbered => row
                .child(gutter(
                    div().text_color(rgb(MUTED)).text_size(px(13.)).child(format!("{}.", number.unwrap_or(1))).into_any_element(),
                ))
                .child(text_box)
                .into_any_element(),
            BlockKind::Todo(checked) => {
                let checked = *checked;
                let box_ = div()
                    .id(("todo", ix))
                    .size(px(17.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .when(checked, |d| d.bg(rgb(ACCENT)).child(crate::ui::widgets::icon("check", 12., SURFACE)))
                    .when(!checked, |d| d.border_1().border_color(rgb(MUTED)).hover(|s| s.border_color(rgb(TEXT_2))))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.doc.toggle_todo(ix, Self::now());
                            this.changed(cx);
                        }),
                    );
                row.child(gutter(box_.into_any_element())).child(text_box).into_any_element()
            }
            BlockKind::Quote => row.child(div().flex_1().border_l_2().border_color(rgb(BORDER)).pl_3().child(text_box)).into_any_element(),
            BlockKind::Code(lang) if !self.doc.is_plain() => {
                let code = b.text.clone();
                let copy_label = labels(self.lang).copy;
                let lang_label = match language_label(lang) {
                    Some(l) => l.to_string(),
                    None if lang.trim().is_empty() => labels(self.lang).plain_text.to_string(),
                    None => lang.trim().to_string(),
                };
                div()
                    .flex()
                    .flex_col()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(BG))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_3()
                            .py(px(6.))
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .border_b_1()
                            .border_color(rgb(BORDER))
                            .child(
                                div()
                                    .id(("code-lang", ix))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(|s| s.text_color(rgb(TEXT)))
                                    .child(SharedString::from(lang_label))
                                    .child(icon("chevron-down", 12., MUTED))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |this, _, window, cx| this.open_lang_menu(ix, window, cx)))
                                    .children(self.render_lang_menu(ix, cx)),
                            )
                            .child(
                                div()
                                    .id(("code-copy", ix))
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(|s| s.text_color(rgb(TEXT)))
                                    .child(copy_label)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(code.clone()))),
                            ),
                    )
                    .child(div().flex().px(px(14.)).py(px(10.)).child(text_box))
                    .into_any_element()
            }
            BlockKind::Raw if !self.doc.is_plain() => {
                div().flex().rounded(px(6.)).bg(rgb(RAISED)).px_3().py_2().child(text_box).into_any_element()
            }
            BlockKind::Paragraph if !self.doc.is_plain() => match image_ref(&b.text).and_then(|(_, src)| self.image_path(src)) {
                Some(path) => div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(row.child(text_box))
                    .child(
                        img(path)
                            .max_w(px(680.))
                            .max_h(px(460.))
                            .object_fit(ObjectFit::Contain)
                            .rounded(px(8.))
                            .with_fallback(|| div().text_color(rgb(MUTED)).child("⚠").into_any_element()),
                    )
                    .into_any_element(),
                None => row.child(text_box).into_any_element(),
            },
            _ => row.child(text_box).into_any_element(),
        }
    }

    fn render_find_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let find = self.find.as_ref()?;
        let t = labels(self.lang);
        let count = match (find.current, find.matches.len()) {
            (_, 0) => "0".to_string(),
            (Some(c), n) => format!("{} / {}", c + 1, n),
            (None, n) => n.to_string(),
        };
        let button = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .px_2()
                .h(px(26.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .text_size(px(12.))
                .text_color(rgb(TEXT_2))
                .cursor(CursorStyle::PointingHand)
                .hover(|s| s.bg(rgb(SELECTED)).text_color(rgb(TEXT)))
                .child(label)
        };
        let field = |input: Entity<TextInput>| {
            div().w(px(170.)).h(px(28.)).px_2().flex().items_center().rounded(px(6.)).bg(rgb(SURFACE)).border_1().border_color(rgb(BORDER)).child(input)
        };
        Some(
            div().flex().justify_end().px(px(20.)).pt_2().child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .p_1()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(RAISED))
                    .child(field(find.query.clone()))
                    .child(div().w(px(44.)).text_size(px(12.)).text_color(rgb(MUTED)).flex().justify_center().child(count))
                    .child(button("find-prev", "↑").on_click(cx.listener(|this, _, _, cx| this.jump_to_match(-1, cx))))
                    .child(button("find-next", "↓").on_click(cx.listener(|this, _, _, cx| this.jump_to_match(1, cx))))
                    .child(field(find.replace.clone()))
                    .child(button("replace-one", t.replace).on_click(cx.listener(|this, _, _, cx| this.replace_current(cx))))
                    .child(button("replace-all", t.replace_all).on_click(cx.listener(|this, _, _, cx| this.replace_all(cx))))
                    .child(button("find-close", "✕").on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx)))),
            ),
        )
    }

    fn render_suggestions(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if !self.suggesting() {
            return None;
        }
        let at = self.cursor_bounds.get()?;
        let list = div()
            .w(px(280.))
            .p_1()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(RAISED))
            .shadow_lg()
            .flex()
            .flex_col()
            .children(self.suggestions.iter().enumerate().map(|(i, (_, title))| {
                div()
                    .id(("suggestion", i))
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .text_size(px(13.))
                    .text_color(rgb(TEXT))
                    .cursor(CursorStyle::PointingHand)
                    .when(i == self.suggestion_ix, |d| d.bg(rgb(SELECTED)))
                    .hover(|s| s.bg(rgb(SELECTED)))
                    .child(SharedString::from(title.clone()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.accept_suggestion(i, cx);
                        }),
                    )
            }));
        Some(deferred(anchored().position(point(at.left(), at.bottom() + px(4.))).snap_to_window().child(list)))
    }
}

/// Rectangles covering `r` in a laid-out text, one per visual line.
fn selection_rects(layout: &TextLayout, r: Range<usize>, bounds: Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
    let lh = layout.line_height();
    let (Some(a), Some(b)) = (layout.position_for_index(r.start), layout.position_for_index(r.end)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if (a.y - b.y).abs() < px(1.) {
        out.push(Bounds::from_corners(a, point(b.x.max(a.x + px(4.)), b.y + lh)));
        return out;
    }
    out.push(Bounds::from_corners(a, point(bounds.right(), a.y + lh)));
    if b.y > a.y + lh {
        out.push(Bounds::from_corners(point(bounds.left(), a.y + lh), point(bounds.right(), b.y)));
    }
    out.push(Bounds::from_corners(point(bounds.left(), b.y), point(b.x.max(bounds.left() + px(4.)), b.y + lh)));
    out
}

/// Scroll the page so the caret is visible.
fn scroll_into_view(scroll: &ScrollHandle, caret: Bounds<Pixels>, window: &mut Window) {
    let view = scroll.bounds();
    if view.size.height <= px(0.) {
        return;
    }
    let margin = px(32.);
    let mut offset = scroll.offset();
    if caret.bottom() + margin > view.bottom() {
        offset.y -= caret.bottom() + margin - view.bottom();
    } else if caret.top() - margin < view.top() {
        offset.y += view.top() - (caret.top() - margin);
    } else {
        return;
    }
    let max = scroll.max_offset().height;
    offset.y = offset.y.clamp(-max, px(0.));
    scroll.set_offset(offset);
    window.refresh();
}

impl Render for PageEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let n = self.doc.blocks().len();
        *self.layouts.borrow_mut() = vec![None; n];
        let numbers = list_numbers(self.doc.blocks());
        let focused = self.focus.is_focused(window);

        let mut blocks = Vec::with_capacity(n);
        for (ix, number) in numbers.into_iter().enumerate() {
            let kind = self.doc.block(ix).kind.clone();
            let prev_list = ix > 0 && self.doc.block(ix - 1).kind.is_list();
            let top = match kind {
                BlockKind::Heading(1) if ix > 0 => px(20.),
                BlockKind::Heading(_) if ix > 0 => px(14.),
                k if k.is_list() && prev_list => px(2.),
                _ if ix == 0 => px(0.),
                _ => px(8.),
            };
            blocks.push(div().mt(top).child(self.render_block(ix, number, focused, window, cx)));
        }

        let plain = self.doc.is_plain();
        let root_bounds = self.root_bounds.clone();
        div()
            .relative()
            .size_full()
            .child(canvas(move |b, _, _| root_bounds.set(Some(b)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
            .flex()
            .flex_col()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::soft_break))
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::delete_word_left))
            .on_action(cx.listener(Self::delete_word_right))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::line_start))
            .on_action(cx.listener(Self::line_end))
            .on_action(cx.listener(Self::select_line_start))
            .on_action(cx.listener(Self::select_line_end))
            .on_action(cx.listener(Self::doc_start))
            .on_action(cx.listener(Self::doc_end))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::indent))
            .on_action(cx.listener(Self::outdent))
            .on_action(cx.listener(Self::bold))
            .on_action(cx.listener(Self::italic))
            .on_action(cx.listener(Self::strike))
            .on_action(cx.listener(Self::underline))
            .on_action(cx.listener(Self::heading1))
            .on_action(cx.listener(Self::heading2))
            .on_action(cx.listener(Self::heading3))
            .on_action(cx.listener(Self::open_find))
            .on_action(cx.listener(Self::escape))
            .children(self.render_find_bar(cx))
            .child(
                div()
                    .id("editor-blocks")
                    .flex_1()
                    .flex()
                    .flex_col()
                    .cursor(if self.hover_link { CursorStyle::PointingHand } else { CursorStyle::IBeam })
                    .when(plain, |d| d.font_family(MONO_FONT))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_move(cx.listener(Self::on_mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .children(blocks)
                    // Clicking below the last block puts the cursor at the end.
                    .child(div().min_h(px(40.)).flex_1()),
            )
            .children(self.render_suggestions(cx))
    }
}

impl Focusable for PageEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Typed text and IME composition arrive here. Ranges are UTF-16 offsets in
/// the cursor's block.
impl EntityInputHandler for PageEditor {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let text = &self.doc.block(self.doc.head.block).text;
        let r = utf16_to_utf8(text, range_utf16.start)..utf16_to_utf8(text, range_utf16.end);
        actual_range.replace(utf8_to_utf16(text, r.start)..utf8_to_utf16(text, r.end));
        Some(text[r].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let block = self.doc.head.block;
        let text = &self.doc.block(block).text;
        let r = self.doc.selection_in_block(block).unwrap_or(self.doc.head.offset..self.doc.head.offset);
        Some(UTF16Selection {
            range: utf8_to_utf16(text, r.start)..utf8_to_utf16(text, r.end),
            reversed: self.doc.head < self.doc.anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let text = &self.doc.block(self.doc.head.block).text;
        self.marked.as_ref().map(|r| utf8_to_utf16(text, r.start)..utf8_to_utf16(text, r.end))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }

    fn replace_text_in_range(&mut self, range_utf16: Option<Range<usize>>, new_text: &str, _: &mut Window, cx: &mut Context<Self>) {
        let block = self.doc.head.block;
        let range = {
            let text = &self.doc.block(block).text;
            range_utf16.map(|r| utf16_to_utf8(text, r.start)..utf16_to_utf8(text, r.end)).or(self.marked.clone())
        };
        if let Some(r) = range {
            self.doc.set_cursor(Pos::new(block, r.start));
            self.doc.select_to(Pos::new(block, r.end));
        }
        self.marked = None;
        self.doc.insert_text(new_text, Self::now());
        self.changed(cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let block = self.doc.head.block;
        let range = {
            let text = &self.doc.block(block).text;
            range_utf16.map(|r| utf16_to_utf8(text, r.start)..utf16_to_utf8(text, r.end)).or(self.marked.clone())
        };
        if let Some(r) = range {
            self.doc.set_cursor(Pos::new(block, r.start));
            self.doc.select_to(Pos::new(block, r.end));
        }
        let start = self.doc.selection().0;
        self.doc.insert_text(new_text, Self::now());
        // Composition text stays on one line, so it's still in `block`.
        self.marked = (!new_text.is_empty()).then(|| start.offset..start.offset + new_text.len());
        if let Some(sel) = new_selected_range_utf16 {
            let a = start.offset + utf16_to_utf8(new_text, sel.start);
            let b = start.offset + utf16_to_utf8(new_text, sel.end);
            self.doc.set_cursor(Pos::new(start.block, a));
            self.doc.select_to(Pos::new(start.block, b));
        }
        self.changed(cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let block = self.doc.head.block;
        let text = &self.doc.block(block).text;
        let start = utf16_to_utf8(text, range_utf16.start);
        let end = utf16_to_utf8(text, range_utf16.end);
        let l = self.layout(block)?;
        let a = l.position_for_index(start)?;
        let b = l.position_for_index(end).unwrap_or(a);
        let lh = l.line_height();
        let _ = element_bounds;
        Some(Bounds::from_corners(a, point(b.x.max(a.x), b.y + lh)))
    }

    fn character_index_for_point(&mut self, pt: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let p = self.pos_for_point(pt);
        if p.block != self.doc.head.block {
            return None;
        }
        Some(utf8_to_utf16(&self.doc.block(p.block).text, p.offset))
    }
}

#[cfg(test)]
#[path = "editor_tests.rs"]
mod tests;

/// HTML on the system clipboard, if any (GPUI only reads plain text).
fn clipboard_html() -> Option<String> {
    arboard::Clipboard::new().ok()?.get().html().ok()
}

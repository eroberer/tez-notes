//! The root view: holds the store, the open tabs and every popup, and lays
//! out title bar, sidebar and the main area. Screen-specific drawing lives in
//! `ui::*`; the actions those screens trigger are methods here or in the
//! screen's own `impl TezApp` block.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{
    actions, div, prelude::*, px, App, ClipboardItem, Context, Entity, ExternalPaths, FocusHandle, Focusable, KeyBinding, PathPromptOptions,
    Pixels, Point, SharedString, Subscription, Task, Window,
};
use tez_core::seed::Lang;
use tez_core::time::{local_day_bounds, now_ms};
use tez_core::{backup, import, relocate, DataDirs, DataLock, Id, Store};
use tez_text::PageKind;

use crate::i18n::{labels, Labels};
use crate::theme::{self, *};
use crate::ui;
use crate::ui::card::CardDetail;
use crate::ui::editor::{EditorEvent, PageEditor, SUGGESTION_LIMIT};
use crate::ui::input::{InputEvent, TextInput};
use crate::ui::palette::Palette;

actions!(tez, [NewPage, OpenPalette, NewTab, CloseTab, NextTab, PrevTab, Rename, CopyForMail, CloseOverlay]);

const CONTEXT: &str = "Tez";

pub fn bind_keys(cx: &mut App) {
    let c = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("secondary-n", NewPage, c),
        KeyBinding::new("secondary-p", OpenPalette, c),
        KeyBinding::new("secondary-k", OpenPalette, c),
        KeyBinding::new("secondary-t", NewTab, c),
        KeyBinding::new("secondary-w", CloseTab, c),
        KeyBinding::new("ctrl-tab", NextTab, c),
        KeyBinding::new("ctrl-shift-tab", PrevTab, c),
        KeyBinding::new("f2", Rename, c),
        KeyBinding::new("secondary-shift-c", CopyForMail, c),
        KeyBinding::new("escape", CloseOverlay, c),
    ]);
}

/// What a tab shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Empty,
    Page(Id),
    Board(Id),
    Today,
    Overdue,
    Trash,
    Settings,
}

/// Popup menus. `at` is where the click happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    Page(Id),
    Notebook(Id),
    Board(Id),
    Column(Id),
    /// The column picker in the card window.
    CardColumn(Id),
}

/// A folder that can be moved in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    Database,
    Attachments,
    Backups,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubMenu {
    Export,
    MoveTo,
}

pub struct Menu {
    pub kind: MenuKind,
    pub at: Point<Pixels>,
    pub sub: Option<SubMenu>,
}

/// A name being typed in place: renames and new columns/cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditTarget {
    Notebook(Id),
    Page(Id),
    Board(Id),
    Column(Id),
    NewColumn(Id),
    NewCard(Id),
}

pub struct InlineEdit {
    pub target: EditTarget,
    pub input: Entity<TextInput>,
    _sub: Subscription,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    DeleteColumn(Id),
    EmptyTrash,
}

pub struct TezApp {
    pub store: Store,
    pub dirs: DataDirs,
    /// Lock on the database folder, held until the app quits (none in tests).
    lock: Option<DataLock>,
    pub lang: Lang,
    pub focus: FocusHandle,
    pub tabs: Vec<View>,
    pub active: usize,
    /// Last error to show at the top of the window, if any.
    pub error: Option<String>,
    pub toast: Option<String>,
    toast_task: Option<Task<()>>,
    /// Editor and title field for the page in the active tab.
    pub editor: Option<Entity<PageEditor>>,
    pub page_title: Option<Entity<TextInput>>,
    _page_subs: Vec<Subscription>,
    pub menu: Option<Menu>,
    pub edit: Option<InlineEdit>,
    pub confirm: Option<Confirm>,
    /// Settings → About → License dialog, on this tab.
    pub license: Option<ui::license::LicenseTab>,
    pub palette: Option<Palette>,
    pub card: Option<CardDetail>,
    pub show_backlinks: bool,
    /// Where the page's title, text and attachments were drawn; clicks
    /// outside it put the caret in the text.
    pub page_extras_bounds: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<Pixels>>>>,
    pub notebooks_open: bool,
    pub boards_open: bool,
    /// Notebooks showing all their pages instead of the first few.
    pub expanded: HashSet<Id>,
    pub archive_open: bool,
    /// Alarms ringing now (in-app notifications), and alarms already shown.
    pub ringing: Vec<Id>,
    notified: HashSet<Id>,
    /// Alarms that went off while the app was closed.
    pub missed: Vec<Id>,
    /// Focus this on the next frame (entities created outside a window call).
    pub focus_next: Option<FocusHandle>,
    _quit_sub: Subscription,
    _alarm_task: Task<()>,
}

impl TezApp {
    pub fn new(store: Store, dirs: DataDirs, lang: Lang, first_run: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Open the first page of the first notebook so the window isn't empty.
        let first = store
            .notebooks()
            .ok()
            .and_then(|nbs| nbs.first().and_then(|nb| store.pages(nb.id).ok()))
            .and_then(|pages| pages.first().map(|p| View::Page(p.id)))
            .unwrap_or(View::Today);
        theme::set_light(store.setting("theme").ok().flatten().as_deref() != Some("dark"));
        // Unsaved text is written when the app quits.
        let quit_sub = cx.on_app_quit(|this: &mut Self, cx| {
            // The window is going away, so a failed save is shown in a
            // message box instead of the error bar.
            if !this.flush_editor(cx) {
                let detail = this.error.clone().unwrap_or_default();
                crate::fatal::show(&crate::fatal::message(this.t().save_failed, None, &detail));
            }
            async {}
        });
        // Alarms already due at launch: listed once, except the sample card
        // on the very first launch.
        let due: Vec<Id> = store.due_alarms(now_ms()).unwrap_or_default().into_iter().map(|c| c.id).collect();
        let notified: HashSet<Id> = due.iter().copied().collect();
        let missed = if first_run { Vec::new() } else { due };

        let alarm_task = cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(10)).await;
            if this.update_in(cx, |this, window, cx| this.check_alarms(window, cx)).is_err() {
                break;
            }
        });

        let mut app = Self {
            store,
            dirs,
            lock: None,
            lang,
            focus: cx.focus_handle(),
            tabs: vec![View::Empty],
            active: 0,
            error: None,
            toast: None,
            toast_task: None,
            editor: None,
            page_title: None,
            _page_subs: Vec::new(),
            menu: None,
            edit: None,
            confirm: None,
            license: None,
            palette: None,
            card: None,
            show_backlinks: true,
            page_extras_bounds: Default::default(),
            notebooks_open: true,
            boards_open: true,
            expanded: HashSet::new(),
            archive_open: false,
            ringing: Vec::new(),
            notified,
            missed,
            focus_next: None,
            _quit_sub: quit_sub,
            _alarm_task: alarm_task,
        };
        app.focus_next = Some(app.focus.clone());
        app.show(first, cx);
        #[cfg(debug_assertions)]
        app.screenshot_view(window, cx);
        app
    }

    /// Keep the database folder's lock for as long as the app runs.
    pub fn with_lock(mut self, lock: DataLock) -> Self {
        self.lock = Some(lock);
        self
    }

    pub fn t(&self) -> &'static Labels {
        labels(self.lang)
    }

    pub fn view(&self) -> View {
        self.tabs.get(self.active).copied().unwrap_or(View::Empty)
    }

    // ---- navigation --------------------------------------------------------

    /// Show `view` in the active tab, or switch to a tab that already shows it.
    pub fn show(&mut self, view: View, cx: &mut Context<Self>) {
        if let Some(ix) = self.tabs.iter().position(|v| *v == view) {
            self.activate_tab(ix, cx);
            return;
        }
        self.leave_view(cx);
        self.tabs[self.active] = view;
        self.enter_view(cx);
    }

    pub fn open_in_new_tab(&mut self, view: View, cx: &mut Context<Self>) {
        if let Some(ix) = self.tabs.iter().position(|v| *v == view) {
            self.activate_tab(ix, cx);
            return;
        }
        self.leave_view(cx);
        self.tabs.push(view);
        self.active = self.tabs.len() - 1;
        self.enter_view(cx);
    }

    pub fn activate_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        if ix != self.active {
            self.leave_view(cx);
            self.active = ix;
            self.enter_view(cx);
        }
        cx.notify();
    }

    pub fn close_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        if ix == self.active {
            self.leave_view(cx);
        }
        self.tabs.remove(ix);
        if self.tabs.is_empty() {
            self.tabs.push(View::Empty);
        }
        if self.active > ix || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        if ix == self.active || self.editor.is_none() {
            self.enter_view(cx);
        }
        cx.notify();
    }

    /// Before the active tab shows something else.
    fn leave_view(&mut self, cx: &mut Context<Self>) {
        self.flush_editor(cx);
        self.editor = None;
        self.page_title = None;
        self._page_subs.clear();
        self.menu = None;
        self.edit = None;
        self.archive_open = false;
    }

    /// After the active tab changed what it shows.
    fn enter_view(&mut self, cx: &mut Context<Self>) {
        if let View::Page(id) = self.view() {
            if self.store.page(id).is_ok() {
                self.open_editor(id, cx);
            } else {
                self.tabs[self.active] = View::Empty;
            }
        }
        if let View::Board(id) = self.view() {
            if !self.store.boards().unwrap_or_default().iter().any(|b| b.id == id) {
                self.tabs[self.active] = View::Empty;
            }
        }
        cx.notify();
    }

    /// Reopen the active view (after a restore or a language change).
    pub fn reload_view(&mut self, cx: &mut Context<Self>) {
        self.leave_view(cx);
        self.enter_view(cx);
    }

    /// Tabs showing a page, notebook or board that no longer exists close.
    pub fn drop_dead_tabs(&mut self, cx: &mut Context<Self>) {
        let alive = |s: &Store, v: &View| match v {
            View::Page(id) => page_notebook_alive(s, *id),
            View::Board(id) => s.boards().unwrap_or_default().iter().any(|b| b.id == *id),
            _ => true,
        };
        let current_alive = alive(&self.store, &self.view());
        if !current_alive {
            self.leave_view(cx);
            self.tabs[self.active] = View::Empty;
        }
        let active_view = self.view();
        let store = &self.store;
        self.tabs.retain(|v| *v == active_view || alive(store, v));
        self.active = self.tabs.iter().position(|v| *v == active_view).unwrap_or(0);
        if !current_alive {
            self.enter_view(cx);
        }
        cx.notify();
    }

    fn open_editor(&mut self, id: Id, cx: &mut Context<Self>) {
        let Ok(page) = self.store.page(id) else {
            return;
        };
        let lang = self.lang;
        let attachments = self.dirs.attachments.clone();
        let code_lang = self.store.setting("code_lang").ok().flatten().unwrap_or_default();
        let editor = cx.new(|cx| {
            let mut e = PageEditor::new(id, page.kind, &page.body, lang, cx);
            e.set_attachments_dir(attachments);
            e.set_code_lang(code_lang);
            e
        });
        let title = cx.new(|cx| TextInput::new(self.t().untitled, cx).with_size(30.).with_bold().with_text(page.title.clone()));
        let editor_sub = cx.subscribe(&editor, |this, editor, ev: &EditorEvent, cx| match ev {
            EditorEvent::Save { revision, body } => {
                let id = editor.read(cx).page_id;
                let revision = *revision;
                // A failed save leaves the page unsaved: the next autosave
                // tries again and the error stays on screen.
                if this.run(cx, |s| s.save_page_body(id, body)).is_some() {
                    editor.update(cx, |e, _| e.mark_saved(revision));
                }
            }
            EditorEvent::LinkQuery(q) => {
                let own = editor.read(cx).page_id;
                let list: Vec<(Id, String)> = this
                    .store
                    .page_suggestions(q, SUGGESTION_LIMIT + 1)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|p| p.id != own)
                    .take(SUGGESTION_LIMIT)
                    .map(|p| (p.id, p.title))
                    .collect();
                editor.update(cx, |e, cx| e.set_suggestions(list, cx));
            }
            EditorEvent::CodeLang(lang) => {
                this.run(cx, |s| s.set_setting("code_lang", lang));
            }
            EditorEvent::OpenLink(title) => {
                // A link to a page that doesn't exist yet creates it next to
                // this one, the way the link's name says.
                let target = match this.store.page_id_by_title(title) {
                    Ok(Some(id)) => Some(id),
                    _ => {
                        let from = editor.read(cx).page_id;
                        let nb = this.store.page(from).map(|p| p.notebook_id).ok();
                        nb.and_then(|nb| this.run(cx, |s| s.create_page(nb, title, PageKind::Rich, "")))
                    }
                };
                if let Some(target) = target {
                    this.show(View::Page(target), cx);
                }
            }
            EditorEvent::PasteImage(image) => {
                let page = editor.read(cx).page_id;
                let name = format!("{}-{}.{}", this.t().image, tez_core::time::local_date_stamp(now_ms()), image_ext(image.format));
                if let Some(stored) = this.store_attachment(page, &name, |dest| std::fs::write(dest, &image.bytes).map(|_| image.bytes.len() as u64), cx) {
                    editor.update(cx, |e, cx| e.insert_image(&name, &format!("attachments/{stored}"), cx));
                }
            }
        });
        let title_sub = cx.subscribe(&title, move |this, input, ev: &InputEvent, cx| match ev {
            InputEvent::Changed => {
                let text = input.read(cx).text().trim().to_string();
                if !text.is_empty() {
                    this.run(cx, |s| s.rename_page(id, &text));
                }
            }
            InputEvent::Submit { .. } | InputEvent::Cancel | InputEvent::Nav(1) => {
                if let Some(e) = &this.editor {
                    this.focus_next = Some(e.focus_handle(cx));
                    cx.notify();
                }
            }
            _ => {}
        });
        // An opened page is ready for typing: caret at the end of the text.
        editor.update(cx, |e, _| e.caret_to_end());
        self.focus_next = Some(editor.focus_handle(cx));
        self.editor = Some(editor);
        self.page_title = Some(title);
        self._page_subs = vec![editor_sub, title_sub];
    }

    /// Save the open page now if it has unsaved changes. False if saving
    /// failed (the error is in `self.error`).
    pub fn flush_editor(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self.editor.clone() else {
            return true;
        };
        let (id, unsaved) = editor.update(cx, |e, _| (e.page_id, e.take_unsaved()));
        let Some((revision, body)) = unsaved else {
            return true;
        };
        if self.run(cx, |s| s.save_page_body(id, &body)).is_none() {
            return false;
        }
        editor.update(cx, |e, _| e.mark_saved(revision));
        true
    }

    pub fn focus_later(&mut self, handle: FocusHandle, cx: &mut Context<Self>) {
        self.focus_next = Some(handle);
        cx.notify();
    }

    /// An error in the interface language, with the system's detail.
    pub fn error_text(&self, e: impl Into<tez_core::Error>) -> String {
        crate::i18n::error_text(self.t(), e)
    }

    /// Run a store operation; keep its error for display instead of panicking.
    pub fn run<T>(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Store) -> tez_core::Result<T>) -> Option<T> {
        match f(&mut self.store) {
            Ok(v) => {
                self.error = None;
                cx.notify();
                Some(v)
            }
            Err(e) => {
                self.error = Some(self.error_text(e));
                cx.notify();
                None
            }
        }
    }

    pub fn show_toast(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some(text.into());
        self.toast_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(2600)).await;
            let _ = this.update(cx, |this, cx| {
                this.toast = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    // ---- creating things ---------------------------------------------------

    /// The notebook new pages go into: the open page's, else the first one.
    fn current_notebook(&self) -> Option<Id> {
        match self.view() {
            View::Page(id) => self.store.page(id).ok().map(|p| p.notebook_id),
            _ => None,
        }
        .or_else(|| self.store.notebooks().ok().and_then(|v| v.first().map(|n| n.id)))
    }

    /// Create a page and open it with its title selected for typing.
    pub fn new_page_in(&mut self, notebook: Option<Id>, title: Option<&str>, cx: &mut Context<Self>) {
        let nb = match notebook.or_else(|| self.current_notebook()) {
            Some(nb) => nb,
            None => {
                let name = self.t().new_notebook_name;
                match self.run(cx, |s| s.create_notebook(name)) {
                    Some(nb) => nb,
                    None => return,
                }
            }
        };
        let named = title.map(str::trim).filter(|t| !t.is_empty());
        let t = named.unwrap_or(self.t().untitled).to_string();
        if let Some(id) = self.run(cx, |s| s.create_page(nb, &t, PageKind::Rich, "")) {
            let _ = self.store.set_notebook_collapsed(nb, false);
            self.show(View::Page(id), cx);
            if let Some(input) = self.page_title.clone() {
                if named.is_none() {
                    input.update(cx, |i, cx| i.select_all_text(cx));
                    self.focus_later(input.focus_handle(cx), cx);
                } else if let Some(e) = &self.editor {
                    let h = e.focus_handle(cx);
                    self.focus_later(h, cx);
                }
            }
        }
    }

    pub fn new_notebook(&mut self, cx: &mut Context<Self>) {
        let name = self.t().new_notebook_name;
        if let Some(id) = self.run(cx, |s| s.create_notebook(name)) {
            self.notebooks_open = true;
            self.start_edit(EditTarget::Notebook(id), name, cx);
        }
    }

    pub fn new_board(&mut self, cx: &mut Context<Self>) {
        let name = self.t().new_board_name;
        if let Some(id) = self.run(cx, |s| s.create_board(name)) {
            self.boards_open = true;
            self.show(View::Board(id), cx);
            self.start_edit(EditTarget::Board(id), name, cx);
        }
    }

    // ---- typing names in place ---------------------------------------------

    pub fn start_edit(&mut self, target: EditTarget, text: &str, cx: &mut Context<Self>) {
        self.menu = None;
        let placeholder = match target {
            EditTarget::NewColumn(_) => self.t().new_column_name,
            EditTarget::NewCard(_) => self.t().card_title_placeholder,
            _ => "",
        };
        let input = cx.new(|cx| {
            let mut i = TextInput::new(placeholder, cx).with_text(text.to_string());
            i.select_all_text(cx);
            i
        });
        let sub = cx.subscribe(&input, |this, input, ev: &InputEvent, cx| match ev {
            InputEvent::Submit { .. } => {
                let text = input.read(cx).text().trim().to_string();
                this.commit_edit(&text, cx);
            }
            InputEvent::Cancel => {
                this.edit = None;
                this.focus_later(this.focus.clone(), cx);
            }
            _ => {}
        });
        self.focus_next = Some(input.focus_handle(cx));
        self.edit = Some(InlineEdit { target, input, _sub: sub });
        cx.notify();
    }

    /// Apply what was typed. New cards keep the field open for the next one.
    pub fn commit_edit(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(edit) = self.edit.as_ref() else {
            return;
        };
        let target = edit.target;
        let input = edit.input.clone();
        let mut keep_open = false;
        if !text.is_empty() {
            match target {
                EditTarget::Notebook(id) => {
                    self.run(cx, |s| s.rename_notebook(id, text));
                }
                EditTarget::Page(id) => {
                    self.run(cx, |s| s.rename_page(id, text));
                    if let Some(t) = &self.page_title {
                        if self.view() == View::Page(id) {
                            let text = text.to_string();
                            t.update(cx, |i, cx| i.set_text(text, cx));
                        }
                    }
                }
                EditTarget::Board(id) => {
                    self.run(cx, |s| s.rename_board(id, text));
                }
                EditTarget::Column(id) => {
                    self.run(cx, |s| s.rename_column(id, text));
                }
                EditTarget::NewColumn(board) => {
                    self.run(cx, |s| s.add_column(board, text));
                }
                EditTarget::NewCard(col) => {
                    self.run(cx, |s| s.create_card(col, text));
                    input.update(cx, |i, cx| i.set_text("", cx));
                    keep_open = true;
                }
            }
        }
        if !keep_open {
            self.edit = None;
            self.focus_later(self.focus.clone(), cx);
        }
        cx.notify();
    }

    pub fn editing(&self, target: EditTarget) -> Option<Entity<TextInput>> {
        self.edit.as_ref().filter(|e| e.target == target).map(|e| e.input.clone())
    }

    // ---- menus -------------------------------------------------------------

    pub fn open_menu(&mut self, kind: MenuKind, window: &Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        self.menu = Some(Menu { kind, at, sub: None });
        cx.notify();
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
    }

    // ---- page commands -----------------------------------------------------

    pub fn toggle_page_pin(&mut self, id: Id, cx: &mut Context<Self>) {
        let pinned = self.store.page(id).map(|p| p.pinned).unwrap_or(false);
        self.run(cx, |s| s.set_page_pinned(id, !pinned));
        self.close_menu(cx);
    }

    pub fn duplicate_page(&mut self, id: Id, cx: &mut Context<Self>) {
        self.flush_editor(cx);
        let suffix = self.t().copy_suffix;
        if let Some(new) = self.run(cx, |s| s.duplicate_page(id, suffix)) {
            self.menu = None;
            self.show(View::Page(new), cx);
        }
    }

    pub fn trash_page(&mut self, id: Id, cx: &mut Context<Self>) {
        self.flush_editor(cx);
        self.menu = None;
        self.run(cx, |s| s.trash_page(id));
        self.drop_dead_tabs(cx);
    }

    pub fn move_page(&mut self, id: Id, notebook: Id, cx: &mut Context<Self>) {
        self.run(cx, |s| s.move_page(id, notebook));
        let _ = self.store.set_notebook_collapsed(notebook, false);
        self.close_menu(cx);
    }

    fn page_blocks(&mut self, id: Id, cx: &mut Context<Self>) -> Option<(String, Vec<tez_text::Block>, String)> {
        self.flush_editor(cx);
        let page = self.run(cx, |s| s.page(id))?;
        let blocks = match page.kind {
            PageKind::Rich => tez_text::blocks::parse(&page.body),
            PageKind::Plain => vec![tez_text::Block::new(tez_text::BlockKind::Raw, page.body.clone())],
        };
        Some((page.title, blocks, page.body))
    }

    /// Export a page as Markdown or HTML through a save dialog.
    pub fn export_page(&mut self, id: Id, html: bool, cx: &mut Context<Self>) {
        self.menu = None;
        let Some((title, blocks, body)) = self.page_blocks(id, cx) else {
            return;
        };
        let (name, content) = if html {
            let attachments = self.dirs.attachments.clone();
            let src = move |s: &str| image_data_url(&attachments, s);
            (format!("{}.html", safe_file_name(&title)), tez_text::html::page_to_html_with(&title, &blocks, &src))
        } else {
            (format!("{}.md", safe_file_name(&title)), format!("# {title}\n\n{body}"))
        };
        self.save_as(&name, move |path| std::fs::write(path, content.as_bytes()).map_err(tez_core::Error::from), cx);
    }

    /// Ask where to save, then write. Shows a toast or the error.
    pub fn save_as(&mut self, suggested: &str, write: impl FnOnce(&Path) -> tez_core::Result<()> + 'static, cx: &mut Context<Self>) {
        let dir = documents_dir(&self.dirs);
        let rx = cx.prompt_for_new_path(&dir, Some(suggested));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = rx.await else { return };
            let result = write(&path);
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => this.show_toast(this.t().exported, cx),
                Err(e) => {
                    this.error = Some(this.error_text(e));
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Copy the page for Outlook and Word: formatted HTML (images
    /// embedded), with clean plain text for apps that don't take HTML.
    pub fn copy_for_mail(&mut self, id: Id, cx: &mut Context<Self>) {
        self.menu = None;
        let Some((title, blocks, _)) = self.page_blocks(id, cx) else {
            return;
        };
        let text = format!("{title}\n\n{}", tez_text::html::blocks_to_plain(&blocks));
        let attachments = self.dirs.attachments.clone();
        let body = tez_text::html::blocks_to_html_with(&blocks, &|s| image_data_url(&attachments, s));
        let html = format!(
            "<div style=\"font-family:Calibri,'Segoe UI',Arial,sans-serif;font-size:11pt\"><h1>{}</h1>\n{body}</div>",
            tez_text::html::escape(&title)
        );
        let copied = arboard::Clipboard::new().and_then(|mut c| c.set_html(&html, Some(&text)));
        if copied.is_err() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        self.show_toast(self.t().copied, cx);
    }

    // ---- attachments and dropped files -------------------------------------

    pub fn pick_attachments(&mut self, page: Id, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: None });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                for p in paths {
                    this.attach_file(page, &p, cx);
                }
            });
        })
        .detach();
    }

    /// Copy a file into the attachments folder and list it under `page`.
    /// Returns the stored file name.
    pub fn attach_file(&mut self, page: Id, path: &Path, cx: &mut Context<Self>) -> Option<String> {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned())?;
        self.store_attachment(page, &name, |dest| std::fs::copy(path, dest), cx)
    }

    fn store_attachment(
        &mut self,
        page: Id,
        name: &str,
        write: impl FnOnce(&Path) -> std::io::Result<u64>,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let stored = format!("{}-{}", now_ms(), safe_file_name(name));
        let dest = self.dirs.attachments.join(&stored);
        match std::fs::create_dir_all(&self.dirs.attachments).and_then(|_| write(&dest)) {
            Ok(size) => {
                self.run(cx, |s| s.add_attachment(page, name, &stored, size as i64))?;
                Some(stored)
            }
            Err(e) => {
                self.error = Some(self.error_text(e));
                cx.notify();
                None
            }
        }
    }

    /// Toolbar "image": pick image files, attach them and show them in the
    /// page at the cursor.
    pub fn pick_images(&mut self, page: Id, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: None });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                for p in paths {
                    this.attach_image(page, &p, cx);
                }
            });
        })
        .detach();
    }

    /// Attach a file; if it is an image, also show it in the open page.
    fn attach_image(&mut self, page: Id, path: &Path, cx: &mut Context<Self>) {
        let Some(stored) = self.attach_file(page, path, cx) else { return };
        if !is_image(path) {
            return;
        }
        let alt = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(editor) = self.editor.clone().filter(|e| e.read(cx).page_id == page) {
            editor.update(cx, |e, cx| e.insert_image(&alt, &format!("attachments/{stored}"), cx));
        }
    }

    pub fn open_attachment(&mut self, stored: &str, cx: &mut Context<Self>) {
        cx.open_with_system(&self.dirs.attachments.join(stored));
    }

    pub fn remove_attachment(&mut self, id: Id, cx: &mut Context<Self>) {
        if let Some(Some(stored)) = self.run(cx, |s| s.remove_attachment(id)) {
            let _ = std::fs::remove_file(self.dirs.attachments.join(stored));
        }
    }

    /// Files dropped on the window: text files become pages, everything
    /// else is attached to the open page.
    pub fn drop_files(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        for path in paths.paths() {
            if path.is_dir() {
                continue;
            }
            match import::read_dropped(path) {
                Ok(import::Dropped::Page { title, kind, text }) => {
                    if let Some(nb) = self.current_notebook() {
                        if let Some(id) = self.run(cx, |s| s.create_page(nb, &title, kind, &text)) {
                            self.show(View::Page(id), cx);
                        }
                    }
                }
                Ok(_) => {
                    if let View::Page(page) = self.view() {
                        self.attach_image(page, path, cx);
                    }
                }
                Err(e) => {
                    self.error = Some(self.error_text(e));
                    cx.notify();
                }
            }
        }
    }

    // ---- alarms ------------------------------------------------------------

    fn check_alarms(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let due = self.store.due_alarms(now_ms()).unwrap_or_default();
        let mut new = false;
        for c in due {
            if self.notified.insert(c.id) {
                self.ringing.push(c.id);
                new = true;
                let when = c.alarm_at.map(crate::i18n::fmt::time).unwrap_or_default();
                crate::notify::alarm(&c.title, &format!("{} {when}", self.t().alarm));
            }
        }
        if new {
            window.activate_window();
        }
        // Also refreshes the Today/Overdue counts as time passes.
        cx.notify();
    }

    /// Let a card's alarm ring again (its time was changed).
    pub fn unmark_notified(&mut self, card: Id) {
        self.notified.remove(&card);
    }

    pub fn ack_alarm(&mut self, card: Id, cx: &mut Context<Self>) {
        self.run(cx, |s| s.ack_alarm(card));
        self.ringing.retain(|c| *c != card);
        self.missed.retain(|c| *c != card);
        cx.notify();
    }

    /// Alarms today (local day) and overdue, for the sidebar counts.
    pub fn alarm_counts(&self) -> (usize, usize) {
        let now = now_ms();
        let (start, end) = local_day_bounds(now);
        let today = self.store.alarms_between(start, end).map(|v| v.len()).unwrap_or(0);
        let overdue = self.store.due_alarms(now).map(|v| v.len()).unwrap_or(0);
        (today, overdue)
    }

    // ---- settings and backups ----------------------------------------------

    pub fn set_theme(&mut self, light: bool, window: &mut Window, cx: &mut Context<Self>) {
        theme::set_light(light);
        self.run(cx, |s| s.set_setting("theme", if light { "light" } else { "dark" }));
        // Every view draws with the new colors.
        window.refresh();
        cx.notify();
    }

    pub fn set_lang(&mut self, lang: Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        self.run(cx, |s| s.set_setting("lang", lang.code()));
        self.reload_view(cx);
        if self.palette.is_some() {
            self.palette = None;
        }
    }

    pub fn backup_now(&mut self, cx: &mut Context<Self>) {
        let dest = self.dirs.backups.join(format!("manual-{}-{}.zip", tez_core::time::local_date_stamp(now_ms()), now_ms()));
        let dirs = self.dirs.clone();
        if self.run(cx, |s| std::fs::create_dir_all(&dirs.backups).map_err(Into::into).and_then(|_| backup::export_zip(s, &dirs, &dest))).is_some() {
            self.show_toast(self.t().backup_done, cx);
        }
    }

    pub fn export_everything(&mut self, cx: &mut Context<Self>) {
        self.flush_editor(cx);
        let name = format!("tez-{}.zip", tez_core::time::local_date_stamp(now_ms()));
        let dir = documents_dir(&self.dirs);
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                let dirs = this.dirs.clone();
                if this.run(cx, |s| backup::export_zip(s, &dirs, &path)).is_some() {
                    this.show_toast(this.t().exported, cx);
                }
            });
        })
        .detach();
    }

    pub fn restore_backup(&mut self, cx: &mut Context<Self>) {
        self.flush_editor(cx);
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(src) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.restore_from(&src, cx));
        })
        .detach();
    }

    /// Settings: pick a folder and move the database, attachments or
    /// backups there. The choice is remembered for the next start.
    pub fn change_location(&mut self, which: Location, cx: &mut Context<Self>) {
        self.flush_editor(cx);
        let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: None });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(dir) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |this, cx| this.move_location(which, &dir, cx));
        })
        .detach();
    }

    fn move_location(&mut self, which: Location, dir: &Path, cx: &mut Context<Self>) {
        let old = self.dirs.clone();
        match which {
            Location::Database => {
                let to = dir.join("tez.db");
                if to == old.db_file {
                    return;
                }
                if to.exists() {
                    self.error = Some(self.t().db_exists.to_string());
                    cx.notify();
                    return;
                }
                // The new folder is locked before anything is copied, so a
                // Tez already working there is not overwritten.
                let new_lock = match &self.lock {
                    Some(_) => match std::fs::create_dir_all(dir).map_err(Into::into).and_then(|_| DataLock::acquire(&to)) {
                        Ok(l) => Some(l),
                        Err(e) => {
                            self.error = Some(self.error_text(e));
                            cx.notify();
                            return;
                        }
                    },
                    None => None,
                };
                self.leave_view(cx);
                let Ok(placeholder) = Store::open_in_memory() else { return };
                let store = std::mem::replace(&mut self.store, placeholder);
                match relocate::move_database(store, &old.db_file, &to) {
                    Ok(s) => {
                        self.store = s;
                        self.dirs.db_file = to;
                        if let Some(l) = new_lock {
                            if let Some(old_lock) = self.lock.replace(l) {
                                old_lock.remove();
                            }
                        }
                        if let Some(dir) = self.dirs.db_file.parent() {
                            crate::fatal::set_log_dir(dir);
                        }
                    }
                    Err(b) => {
                        let (s, e) = *b;
                        self.store = s;
                        self.error = Some(self.error_text(e));
                        if let Some(l) = new_lock {
                            l.remove();
                        }
                    }
                }
                self.enter_view(cx);
            }
            Location::Attachments | Location::Backups => {
                let from = if which == Location::Attachments { &old.attachments } else { &old.backups };
                if let Err(e) = relocate::move_files(from, dir) {
                    self.error = Some(self.error_text(e));
                    cx.notify();
                    return;
                }
                if which == Location::Attachments {
                    self.dirs.attachments = dir.to_path_buf();
                    if let Some(e) = self.editor.clone() {
                        e.update(cx, |e, _| e.set_attachments_dir(dir.to_path_buf()));
                    }
                } else {
                    self.dirs.backups = dir.to_path_buf();
                }
            }
        }
        if self.dirs != old {
            if let Some(file) = locations_path() {
                if let Err(e) = self.dirs.save_locations(&file) {
                    self.error = Some(self.error_text(e));
                }
            }
            self.show_toast(self.t().moved, cx);
        }
        cx.notify();
    }

    fn restore_from(&mut self, src: &Path, cx: &mut Context<Self>) {
        if let Err(e) = backup::validate_zip(src) {
            self.error = Some(self.error_text(e));
            cx.notify();
            return;
        }
        self.leave_view(cx);
        let placeholder = match Store::open_in_memory() {
            Ok(s) => s,
            Err(e) => {
                self.error = Some(self.error_text(e));
                return;
            }
        };
        let current = std::mem::replace(&mut self.store, placeholder);
        let result = backup::restore_zip(src, &self.dirs, current);
        match Store::open(&self.dirs.db_file) {
            Ok(s) => self.store = s,
            Err(e) => self.error = Some(self.error_text(e)),
        }
        match result {
            Ok(_) => {
                self.tabs = vec![View::Today];
                self.active = 0;
                self.show_toast(self.t().restored, cx);
            }
            Err(e) => self.error = Some(self.error_text(e)),
        }
        self.enter_view(cx);
    }

    // ---- key actions -------------------------------------------------------

    fn on_new_page(&mut self, _: &NewPage, _: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        self.new_page_in(None, None, cx);
    }

    fn on_open_palette(&mut self, _: &OpenPalette, window: &mut Window, cx: &mut Context<Self>) {
        self.open_palette(window, cx);
    }

    fn on_new_tab(&mut self, _: &NewTab, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_view(cx);
        self.tabs.push(View::Empty);
        self.active = self.tabs.len() - 1;
        self.enter_view(cx);
        self.open_palette(window, cx);
    }

    fn on_close_tab(&mut self, _: &CloseTab, _: &mut Window, cx: &mut Context<Self>) {
        self.close_tab(self.active, cx);
    }

    fn on_next_tab(&mut self, _: &NextTab, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.tabs.len();
        self.activate_tab((self.active + 1) % n, cx);
    }

    fn on_prev_tab(&mut self, _: &PrevTab, _: &mut Window, cx: &mut Context<Self>) {
        let n = self.tabs.len();
        self.activate_tab((self.active + n - 1) % n, cx);
    }

    fn on_rename(&mut self, _: &Rename, _: &mut Window, cx: &mut Context<Self>) {
        match self.view() {
            View::Page(_) => {
                if let Some(t) = self.page_title.clone() {
                    t.update(cx, |i, cx| i.select_all_text(cx));
                    self.focus_later(t.focus_handle(cx), cx);
                }
            }
            View::Board(id) => {
                let name = self.store.boards().unwrap_or_default().into_iter().find(|b| b.id == id).map(|b| b.name).unwrap_or_default();
                self.start_edit(EditTarget::Board(id), &name, cx);
            }
            _ => {}
        }
    }

    fn on_copy_for_mail(&mut self, _: &CopyForMail, _: &mut Window, cx: &mut Context<Self>) {
        if let View::Page(id) = self.view() {
            self.copy_for_mail(id, cx);
        }
    }

    fn on_close_overlay(&mut self, _: &CloseOverlay, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            self.menu = None;
        } else if self.confirm.is_some() {
            self.confirm = None;
        } else if self.license.is_some() {
            self.license = None;
        } else if self.palette.is_some() {
            self.palette = None;
        } else if self.card.is_some() {
            self.close_card(cx);
        } else if self.edit.is_some() {
            self.edit = None;
        } else if self.archive_open {
            self.archive_open = false;
        } else {
            cx.propagate();
        }
        cx.notify();
    }
}

/// Debug builds only: `TEZ_SHOT=<view>` opens one of the website
/// screenshot scenes on the demo data (`scripts/screenshots.sh`).
#[cfg(debug_assertions)]
impl TezApp {
    fn screenshot_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(view) = std::env::var("TEZ_SHOT") else { return };
        self.missed.clear();
        cx.spawn_in(window, async move |this, cx| {
            // Let the first frame settle (layouts, focus) before opening things.
            cx.background_executor().timer(std::time::Duration::from_millis(800)).await;
            let _ = this.update_in(cx, |app, window, cx| {
                // Titles from `tez-core/examples/demo_data.rs`.
                let (board_name, page_title, new_card, query) = match app.lang {
                    Lang::Tr => ("Uygulama geliştirme", "Hızlı not uygulaması", "Kullanıcı testleri", "toplantı"),
                    Lang::En => ("App development", "Quick notes app", "User testing", "meeting"),
                };
                let board = app.store.boards().unwrap_or_default().into_iter().find(|b| b.name == board_name).map(|b| b.id);
                let page = app.store.page_id_by_title(page_title).ok().flatten();
                let (Some(board), Some(page)) = (board, page) else { return };
                match view.as_str() {
                    "board" | "card" | "board-add" => {
                        app.show(View::Page(page), cx);
                        app.open_in_new_tab(View::Board(board), cx);
                        let first_col = app.store.columns(board).ok().and_then(|c| c.first().map(|c| c.id));
                        if let Some(col) = first_col {
                            if view == "card" {
                                if let Some(c) = app.store.cards(col).ok().and_then(|c| c.first().map(|c| c.id)) {
                                    app.open_card(c, window, cx);
                                }
                            } else if view == "board-add" {
                                app.start_edit(EditTarget::NewCard(col), "", cx);
                                if let Some(i) = app.editing(EditTarget::NewCard(col)) {
                                    i.update(cx, |i, cx| i.set_text(new_card, cx));
                                }
                            }
                        }
                    }
                    "notes" | "menu" | "search" => {
                        app.show(View::Page(page), cx);
                        if view == "menu" {
                            // Where the page's ⋯ button is: left of the 300 px backlinks panel.
                            let x = window.viewport_size().width - px(358.);
                            app.menu = Some(Menu { kind: MenuKind::Page(page), at: gpui::point(x, px(76.)), sub: Some(SubMenu::Export) });
                        }
                        if view == "search" {
                            app.open_palette(window, cx);
                            if let Some(p) = &app.palette {
                                p.input.clone().update(cx, |i, cx| i.set_text(query, cx));
                            }
                        }
                    }
                    "license" | "license-third" => {
                        app.show(View::Settings, cx);
                        app.open_license(cx);
                        if view == "license-third" {
                            app.license = Some(ui::license::LicenseTab::ThirdParty);
                        }
                    }
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn page_notebook_alive(s: &Store, page: Id) -> bool {
    let Ok(p) = s.page(page) else { return false };
    s.notebooks().unwrap_or_default().iter().any(|n| n.id == p.notebook_id)
}

/// Where save dialogs start: the Documents folder (parent of the data folder).
/// Where the folder choices from Settings are kept. With `TEZ_DATA_DIR`
/// set (tests, portable use) it sits in that folder instead of the OS one.
pub fn locations_path() -> Option<PathBuf> {
    match std::env::var_os("TEZ_DATA_DIR") {
        Some(root) => Some(PathBuf::from(root).join("locations.txt")),
        None => tez_core::paths::locations_file(),
    }
}

/// An image from a page (`attachments/...` or an absolute path) as a
/// `data:` URL; `None` if the file can't be read.
fn image_data_url(attachments: &Path, src: &str) -> Option<String> {
    let src = src.replace("%20", " ");
    let path = match src.strip_prefix("attachments/") {
        Some(name) => attachments.join(name),
        None => PathBuf::from(src.strip_prefix("file://").unwrap_or(&src)),
    };
    let bytes = std::fs::read(&path).ok()?;
    Some(tez_text::html::data_url(&path.to_string_lossy(), &bytes))
}

fn is_image(path: &Path) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "tif" | "tiff")
}

fn image_ext(format: gpui::ImageFormat) -> &'static str {
    use gpui::ImageFormat::*;
    match format {
        Png => "png",
        Jpeg => "jpg",
        Webp => "webp",
        Gif => "gif",
        Svg => "svg",
        Bmp => "bmp",
        Tiff => "tiff",
    }
}

fn documents_dir(dirs: &DataDirs) -> PathBuf {
    dirs.backups.parent().and_then(Path::parent).map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."))
}

/// A title as a file name that works on Windows.
pub fn safe_file_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '-' } else { c }).collect();
    let cleaned = cleaned.trim().trim_end_matches('.').to_string();
    if cleaned.is_empty() {
        "tez".to_string()
    } else {
        cleaned
    }
}

impl Render for TezApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(h) = self.focus_next.take() {
            window.focus(&h);
        }
        let main = match self.view() {
            View::Page(id) => ui::page::render(self, id, window, cx).into_any_element(),
            View::Board(id) => ui::board::render(self, id, window, cx).into_any_element(),
            View::Today => ui::lists::render_today(self, false, cx).into_any_element(),
            View::Overdue => ui::lists::render_today(self, true, cx).into_any_element(),
            View::Trash => ui::lists::render_trash(self, cx).into_any_element(),
            View::Settings => ui::lists::render_settings(self, cx).into_any_element(),
            View::Empty => {
                div().flex_1().flex().items_center().justify_center().bg(rgb(SURFACE)).text_color(rgb(MUTED)).child(self.t().empty).into_any_element()
            }
        };

        div()
            .id("tez-root")
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family(UI_FONT)
            .text_size(px(14.))
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_new_page))
            .on_action(cx.listener(Self::on_open_palette))
            .on_action(cx.listener(Self::on_new_tab))
            .on_action(cx.listener(Self::on_close_tab))
            .on_action(cx.listener(Self::on_next_tab))
            .on_action(cx.listener(Self::on_prev_tab))
            .on_action(cx.listener(Self::on_rename))
            .on_action(cx.listener(Self::on_copy_for_mail))
            .on_action(cx.listener(Self::on_close_overlay))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| this.drop_files(paths, cx)))
            .child(ui::titlebar::render(self, window, cx))
            .children(self.error.clone().map(|e| {
                div()
                    .id("error")
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .py_2()
                    .bg(rgb(TINT))
                    .text_color(rgb(ACCENT_TEXT))
                    .cursor_pointer()
                    .child(ui::widgets::icon("alert", 14., ACCENT_TEXT))
                    .child(div().flex_1().child(e))
                    .child(ui::widgets::icon("x", 14., ACCENT_TEXT))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.error = None;
                        cx.notify();
                    }))
            }))
            .child(div().flex_1().flex().min_h_0().child(ui::sidebar::render(self, cx)).child(main))
            .children(ui::overlays::render_alarms(self, cx))
            .children(ui::card::render(self, window, cx))
            .children(ui::palette::render(self, window, cx))
            .children(ui::overlays::render_missed(self, cx))
            .children(ui::overlays::render_confirm(self, cx))
            .children(ui::license::render(self, cx))
            .children(ui::overlays::render_menu(self, cx))
            .children(self.toast.clone().map(|t| {
                div().absolute().bottom(px(24.)).left_0().right_0().flex().justify_center().child(
                    div()
                        .px_4()
                        .py_2()
                        .rounded(px(8.))
                        .bg(rgb(RAISED))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .shadow_lg()
                        .text_size(px(13.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(ui::widgets::icon("check", 14., ACCENT))
                        .child(SharedString::from(t)),
                )
            }))
    }
}

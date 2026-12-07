//! The root view: holds the store and what is selected, and lays out the
//! sidebar and the main area.

use gpui::{div, prelude::*, rgb, Context, Entity, Subscription, Window};
use tez_core::seed::Lang;
use tez_core::{DataDirs, Id, Store};

use crate::i18n::{labels, Labels};
use crate::theme::*;
use crate::ui;
use crate::ui::editor::{EditorEvent, PageEditor, SUGGESTION_LIMIT};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    None,
    Page(Id),
    Board(Id),
}

pub struct TezApp {
    pub store: Store,
    #[allow(dead_code)] // used by settings and backups (next steps)
    pub dirs: DataDirs,
    pub lang: Lang,
    pub selection: Selection,
    /// Last error to show at the top of the window, if any.
    pub error: Option<String>,
    /// Editor for the selected page.
    pub editor: Option<Entity<PageEditor>>,
    _editor_sub: Option<Subscription>,
    _quit_sub: Subscription,
}

impl TezApp {
    pub fn new(store: Store, dirs: DataDirs, lang: Lang, cx: &mut Context<Self>) -> Self {
        // Open the first page of the first notebook so the window isn't empty.
        let selection = store
            .notebooks()
            .ok()
            .and_then(|nbs| nbs.first().and_then(|nb| store.pages(nb.id).ok()))
            .and_then(|pages| pages.first().map(|p| Selection::Page(p.id)))
            .unwrap_or(Selection::None);
        // Unsaved text is written when the app quits.
        let quit_sub = cx.on_app_quit(|this: &mut Self, cx| {
            this.flush_editor(cx);
            async {}
        });
        let mut app = Self { store, dirs, lang, selection: Selection::None, error: None, editor: None, _editor_sub: None, _quit_sub: quit_sub };
        app.select(selection, cx);
        app
    }

    pub fn t(&self) -> &'static Labels {
        labels(self.lang)
    }

    pub fn select(&mut self, selection: Selection, cx: &mut Context<Self>) {
        let same_page = matches!((self.selection, selection), (Selection::Page(a), Selection::Page(b)) if a == b) && self.editor.is_some();
        if !same_page {
            self.flush_editor(cx);
            self.editor = None;
            self._editor_sub = None;
            if let Selection::Page(id) = selection {
                self.open_editor(id, cx);
            }
        }
        self.selection = selection;
        cx.notify();
    }

    fn open_editor(&mut self, id: Id, cx: &mut Context<Self>) {
        let Ok(page) = self.store.page(id) else { return };
        let lang = self.lang;
        let editor = cx.new(|cx| PageEditor::new(id, page.kind, &page.body, lang, cx));
        self._editor_sub = Some(cx.subscribe(&editor, |this, editor, ev: &EditorEvent, cx| match ev {
            EditorEvent::Save(body) => {
                let id = editor.read(cx).page_id;
                this.run(cx, |s| s.save_page_body(id, body));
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
            EditorEvent::OpenLink(title) => {
                if let Ok(Some(target)) = this.store.page_id_by_title(title) {
                    this.select(Selection::Page(target), cx);
                }
            }
        }));
        self.editor = Some(editor);
    }

    /// Save the open page now if it has unsaved changes.
    pub fn flush_editor(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.clone() else { return };
        let (id, body) = editor.update(cx, |e, _| (e.page_id, e.take_unsaved()));
        if let Some(body) = body {
            self.run(cx, |s| s.save_page_body(id, &body));
        }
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
                self.error = Some(e.to_string());
                cx.notify();
                None
            }
        }
    }
}

impl Render for TezApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main = match self.selection {
            Selection::Page(id) => ui::page::render(self, id, cx).into_any_element(),
            Selection::Board(id) => ui::board::render(self, id, cx).into_any_element(),
            Selection::None => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(MUTED))
                .child(self.t().empty)
                .into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .text_sm()
            .children(self.error.clone().map(|e| {
                div().px_4().py_2().bg(rgb(TINT)).text_color(rgb(ACCENT_TEXT)).child(e)
            }))
            .child(div().flex_1().flex().min_h_0().child(ui::sidebar::render(self, cx)).child(main))
    }
}

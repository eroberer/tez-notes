//! The root view: holds the store and what is selected, and lays out the
//! sidebar and the main area.

use gpui::{div, prelude::*, rgb, Context, Window};
use tez_core::seed::Lang;
use tez_core::{Id, DataDirs, Store};

use crate::i18n::{labels, Labels};
use crate::theme::*;
use crate::ui;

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
}

impl TezApp {
    pub fn new(store: Store, dirs: DataDirs, lang: Lang) -> Self {
        // Open the first page of the first notebook so the window isn't empty.
        let selection = store
            .notebooks()
            .ok()
            .and_then(|nbs| nbs.first().and_then(|nb| store.pages(nb.id).ok()))
            .and_then(|pages| pages.first().map(|p| Selection::Page(p.id)))
            .unwrap_or(Selection::None);
        Self { store, dirs, lang, selection, error: None }
    }

    pub fn t(&self) -> &'static Labels {
        labels(self.lang)
    }

    pub fn select(&mut self, selection: Selection, cx: &mut Context<Self>) {
        self.selection = selection;
        cx.notify();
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

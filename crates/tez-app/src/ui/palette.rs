//! Ctrl+P: search pages and cards, run commands. `tür:sayfa` / `type:page`,
//! `tür:kart` / `type:card` and a leading `>` narrow the list.

use std::time::Instant;

use gpui::{
    div, prelude::*, px, AnyElement, Context, CursorStyle, Entity, HighlightStyle, MouseButton, ScrollHandle, SharedString, StyledText, Subscription, Window,
};
use tez_core::time::now_ms;
use tez_core::{HitKind, Id};
use tez_text::find_in;

use crate::app::{TezApp, View};
use crate::i18n::fmt;
use crate::theme::*;
use crate::ui::input::{InputEvent, TextInput};
use crate::ui::widgets::{icon, kbd, scrim};

const LIMIT: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Pages,
    Cards,
    Commands,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    NewPageNamed(String),
    NewPage,
    NewNotebook,
    NewBoard,
    Show(View),
    ExportAll,
    SwitchLang,
}

#[derive(Debug, Clone)]
pub enum Item {
    Page { id: Id, title: String, sub: String },
    Card { id: Id, title: String, sub: String },
    Command { cmd: Command, title: String, sub: String, icon: &'static str },
}

pub struct Palette {
    pub input: Entity<TextInput>,
    pub filter: Filter,
    pub selected: usize,
    pub items: Vec<Item>,
    /// Search words to highlight.
    pub query: String,
    pub elapsed_ms: f64,
    /// The result list, so the keyboard selection can be scrolled into view.
    pub scroll: ScrollHandle,
    _sub: Subscription,
}

impl Palette {
    /// Keep the selected row visible. Group headers are rows too, so the
    /// row index is the item index plus the headers up to it.
    fn reveal_selected(&self) {
        let mut headers = 0;
        let mut last = None;
        for item in &self.items[..=self.selected.min(self.items.len().saturating_sub(1))] {
            let group = std::mem::discriminant(item);
            if last != Some(group) {
                headers += 1;
                last = Some(group);
            }
        }
        // The first item also brings its group header into view.
        let row = if self.selected == 0 { 0 } else { self.selected + headers };
        self.scroll.scroll_to_item(row);
    }
}

impl TezApp {
    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        if let Some(p) = &self.palette {
            p.input.read(cx).focus(window);
            return;
        }
        let input = cx.new(|cx| TextInput::new(self.t().search_everywhere, cx).with_size(17.));
        input.read(cx).focus(window);
        let sub = cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::Changed => {
                if let Some(p) = this.palette.as_mut() {
                    p.selected = 0;
                }
                this.refresh_palette(cx);
            }
            InputEvent::Nav(d) => {
                if let Some(p) = this.palette.as_mut() {
                    let n = p.items.len();
                    if n > 0 {
                        p.selected = (p.selected as i32 + d).rem_euclid(n as i32) as usize;
                        p.reveal_selected();
                    }
                }
                cx.notify();
            }
            InputEvent::Submit { .. } => this.palette_accept(None, false, window, cx),
            InputEvent::SubmitAlt => this.palette_accept(None, true, window, cx),
            InputEvent::Cancel => {
                this.palette = None;
                this.focus_later(this.focus.clone(), cx);
            }
        });
        self.palette = Some(Palette {
            input,
            filter: Filter::All,
            selected: 0,
            items: Vec::new(),
            query: String::new(),
            elapsed_ms: 0.,
            scroll: ScrollHandle::new(),
            _sub: sub,
        });
        self.refresh_palette(cx);
    }

    pub fn set_palette_filter(&mut self, f: Filter, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = self.palette.as_mut() {
            p.filter = f;
            p.selected = 0;
            p.input.read(cx).focus(window);
        }
        self.refresh_palette(cx);
    }

    fn refresh_palette(&mut self, cx: &mut Context<Self>) {
        let t = self.t();
        let Some(p) = self.palette.as_ref() else {
            return;
        };
        let started = Instant::now();
        let raw = p.input.read(cx).text().to_string();
        let mut filter = p.filter;
        let mut q = raw.trim().to_string();
        // Typed filters.
        for (prefix, f) in [("tür:sayfa", Filter::Pages), ("type:page", Filter::Pages), ("tür:kart", Filter::Cards), ("type:card", Filter::Cards)] {
            if let Some(rest) = q.strip_prefix(prefix) {
                filter = f;
                q = rest.trim().to_string();
            }
        }
        if let Some(rest) = q.strip_prefix('>') {
            filter = Filter::Commands;
            q = rest.trim().to_string();
        }

        let notebooks = self.store.notebooks().unwrap_or_default();
        let nb_name = |id: Id| notebooks.iter().find(|n| n.id == id).map(|n| n.name.clone()).unwrap_or_default();
        let mut items = Vec::new();

        if filter != Filter::Commands {
            if q.is_empty() {
                if filter != Filter::Cards {
                    for p in self.store.recent_pages(8).unwrap_or_default() {
                        items.push(Item::Page { id: p.id, title: p.title, sub: nb_name(p.notebook_id) });
                    }
                }
            } else {
                let now = now_ms();
                for h in self.store.search(&q, LIMIT).unwrap_or_default() {
                    match h.kind {
                        HitKind::Page if filter != Filter::Cards => {
                            let nb = self.store.page(h.id).map(|p| nb_name(p.notebook_id)).unwrap_or_default();
                            let sub = match h.snippet {
                                Some(s) if !s.is_empty() => format!("{nb} · {s}"),
                                _ => nb,
                            };
                            items.push(Item::Page { id: h.id, title: h.title, sub });
                        }
                        HitKind::Card if filter != Filter::Pages => {
                            let mut parts = Vec::new();
                            if let Ok(place) = self.store.card_place(h.id) {
                                parts.push(place.board_name);
                                parts.push(place.column_name);
                            }
                            if let Some(at) = self.store.card(h.id).ok().and_then(|c| c.alarm_at) {
                                parts.push(fmt::alarm_short(t, at, now));
                            }
                            items.push(Item::Card { id: h.id, title: h.title, sub: parts.join(" · ") });
                        }
                        _ => {}
                    }
                }
                // Cards first would bury pages; keep pages, then cards.
                items.sort_by_key(|i| matches!(i, Item::Card { .. }));
            }
        }

        if filter == Filter::All || filter == Filter::Commands {
            let mac = cfg!(target_os = "macos");
            let ctrl = |k: &str| {
                if mac {
                    format!("⌘ {k}")
                } else {
                    format!("Ctrl {k}")
                }
            };
            if !q.is_empty() && filter == Filter::All {
                items.push(Item::Command {
                    cmd: Command::NewPageNamed(q.clone()),
                    title: format!("{}: “{}”", t.new_page_named, q),
                    sub: ctrl("N"),
                    icon: "plus",
                });
            }
            if filter == Filter::Commands {
                let all = [
                    (Command::NewPage, t.new_page, ctrl("N"), "pencil"),
                    (Command::NewNotebook, t.cmd_new_notebook, String::new(), "notebook"),
                    (Command::NewBoard, t.cmd_new_board, String::new(), "board"),
                    (Command::Show(View::Today), t.today, String::new(), "sun"),
                    (Command::Show(View::Overdue), t.overdue, String::new(), "clock"),
                    (Command::Show(View::Trash), t.trash, String::new(), "trash"),
                    (Command::Show(View::Settings), t.settings, String::new(), "settings"),
                    (Command::ExportAll, t.cmd_export_all, String::new(), "download"),
                    (Command::SwitchLang, t.cmd_switch_lang, String::new(), "globe"),
                ];
                let fq = tez_text::fold(&q);
                for (cmd, title, sub, icon) in all {
                    if fq.is_empty() || tez_text::fold(title).contains(&fq) {
                        items.push(Item::Command { cmd, title: title.to_string(), sub, icon });
                    }
                }
            }
        }

        let elapsed = started.elapsed().as_secs_f64() * 1000.;
        if let Some(p) = self.palette.as_mut() {
            p.selected = p.selected.min(items.len().saturating_sub(1));
            p.items = items;
            p.query = q;
            p.elapsed_ms = elapsed;
            if !p.items.is_empty() {
                p.reveal_selected();
            }
        }
        cx.notify();
    }

    /// Open the selected (or `ix`) item; `new_tab` with Ctrl+Enter.
    pub fn palette_accept(&mut self, ix: Option<usize>, new_tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.palette.as_ref() else {
            return;
        };
        let Some(item) = p.items.get(ix.unwrap_or(p.selected)).cloned() else {
            return;
        };
        self.palette = None;
        self.focus_later(self.focus.clone(), cx);
        let go = |this: &mut Self, v: View, cx: &mut Context<Self>| {
            if new_tab {
                this.open_in_new_tab(v, cx)
            } else {
                this.show(v, cx)
            }
        };
        match item {
            Item::Page { id, .. } => go(self, View::Page(id), cx),
            Item::Card { id, .. } => {
                if let Ok(place) = self.store.card_place(id) {
                    go(self, View::Board(place.board_id), cx);
                }
                self.open_card(id, window, cx);
            }
            Item::Command { cmd, .. } => match cmd {
                Command::NewPageNamed(title) => self.new_page_in(None, Some(&title), cx),
                Command::NewPage => self.new_page_in(None, None, cx),
                Command::NewNotebook => self.new_notebook(cx),
                Command::NewBoard => self.new_board(cx),
                Command::Show(v) => go(self, v, cx),
                Command::ExportAll => self.export_everything(cx),
                Command::SwitchLang => {
                    let next = if self.lang == tez_core::seed::Lang::Tr { tez_core::seed::Lang::En } else { tez_core::seed::Lang::Tr };
                    self.set_lang(next, cx);
                }
            },
        }
        cx.notify();
    }
}

/// `text` with every match of the query words in the accent color.
fn highlighted(text: &str, query: &str) -> StyledText {
    let style = HighlightStyle { color: Some(rgb(ACCENT_TEXT).into()), ..Default::default() };
    let mut ranges: Vec<std::ops::Range<usize>> = query.split_whitespace().flat_map(|w| find_in(text, w)).collect();
    ranges.sort_by_key(|r| r.start);
    let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
    for r in ranges {
        match merged.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => merged.push(r),
        }
    }
    StyledText::new(SharedString::from(text.to_string())).with_highlights(merged.into_iter().map(|r| (r, style)))
}

pub fn render(app: &TezApp, _window: &mut Window, cx: &mut Context<TezApp>) -> Option<AnyElement> {
    let p = app.palette.as_ref()?;
    let t = app.t();
    let raw = p.input.read(cx).text().to_string();
    let typed_filter = if raw.trim_start().starts_with('>') {
        Some(Filter::Commands)
    } else if raw.starts_with("tür:sayfa") || raw.starts_with("type:page") {
        Some(Filter::Pages)
    } else if raw.starts_with("tür:kart") || raw.starts_with("type:card") {
        Some(Filter::Cards)
    } else {
        None
    };
    let active_filter = typed_filter.unwrap_or(p.filter);

    let chip = |id: &'static str, label: &'static str, f: Filter, cx: &mut Context<TezApp>| {
        let on = active_filter == f;
        div()
            .id(id)
            .h(px(30.))
            .px_3()
            .flex()
            .items_center()
            .rounded(px(8.))
            .text_size(px(14.))
            .cursor(CursorStyle::PointingHand)
            .when(on, |d| d.bg(rgb(TINT)).text_color(rgb(ACCENT_TEXT)))
            .when(!on, |d| d.bg(rgb(SELECTED)).text_color(rgb(TEXT_2)).hover(|s| s.text_color(rgb(TEXT))))
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| this.set_palette_filter(f, window, cx)))
    };

    // Group headers before the first item of each kind.
    let pages_n = p.items.iter().filter(|i| matches!(i, Item::Page { .. })).count();
    let cards_n = p.items.iter().filter(|i| matches!(i, Item::Card { .. })).count();
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut last_group = "";
    let header = |label: String| div().px_3().pt_3().pb_1().text_size(px(13.)).text_color(rgb(MUTED)).child(label).into_any_element();
    for (i, item) in p.items.iter().enumerate() {
        let group = match item {
            Item::Page { .. } => "p",
            Item::Card { .. } => "c",
            Item::Command { .. } => "x",
        };
        if group != last_group {
            last_group = group;
            rows.push(header(match group {
                "p" if p.query.is_empty() => t.recent.to_string(),
                "p" => format!("{} · {pages_n}", t.pages),
                "c" => format!("{} · {cards_n}", t.cards),
                _ => t.commands.to_string(),
            }));
        }
        let selected = i == p.selected;
        let (icon_name, title, sub) = match item {
            Item::Page { title, sub, .. } => ("file", title.clone(), sub.clone()),
            Item::Card { title, sub, .. } => ("board", title.clone(), sub.clone()),
            Item::Command { title, sub, icon, .. } => (*icon, title.clone(), sub.clone()),
        };
        let is_cmd = matches!(item, Item::Command { .. });
        rows.push(
            div()
                .id(("pal", i))
                .mx_2()
                .px_3()
                .py(px(9.))
                .flex()
                .items_center()
                .gap_3()
                .rounded(px(8.))
                .cursor(CursorStyle::PointingHand)
                .when(selected, |d| d.bg(rgb(SELECTED)))
                .hover(|s| s.bg(rgb(SELECTED)))
                .child(icon(icon_name, 18., if selected && !is_cmd { ACCENT_TEXT } else { TEXT_2 }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().truncate().text_size(px(15.)).child(if is_cmd { StyledText::new(title) } else { highlighted(&title, &p.query) }))
                        .when(!sub.is_empty(), |d| {
                            d.child(div().truncate().text_size(px(13.5)).text_color(rgb(TEXT_2)).child(highlighted(&sub, &p.query)))
                        }),
                )
                .when(selected, |d| d.child(div().text_size(px(13.)).text_color(rgb(TEXT_2)).child("Enter")))
                .on_click(
                    cx.listener(move |this, ev: &gpui::ClickEvent, window, cx| this.palette_accept(Some(i), ev.modifiers().secondary(), window, cx)),
                )
                .into_any_element(),
        );
    }
    if p.items.is_empty() {
        rows.push(div().px_5().py_6().text_color(rgb(MUTED)).child(t.no_results).into_any_element());
    }

    let mac = cfg!(target_os = "macos");
    let footer = div()
        .h(px(40.))
        .px_4()
        .flex()
        .items_center()
        .gap_5()
        .border_t_1()
        .border_color(rgb(BORDER))
        .text_size(px(13.))
        .text_color(rgb(TEXT_2))
        .child(format!("↑↓ {}", t.select_hint))
        .child(format!("Enter {}", t.open_hint))
        .child(format!("{} Enter {}", if mac { "⌘" } else { "Ctrl" }, t.open_new_tab_hint))
        .child(div().flex_1())
        .child(format!("{:.0} ms", p.elapsed_ms.max(1.)));

    Some(
        scrim("palette-scrim")
            .flex()
            .items_start()
            .justify_center()
            .pt(px(110.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.palette = None;
                    this.focus_later(this.focus.clone(), cx);
                }),
            )
            .child(
                crate::ui::widgets::dialog_panel(740.)
                    .max_h(px(640.))
                    .id("palette")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .h(px(60.))
                            .px_4()
                            .flex()
                            .items_center()
                            .gap_3()
                            .border_b_1()
                            .border_color(rgb(BORDER))
                            .child(icon("search", 20., TEXT_2))
                            .child(div().flex_1().child(p.input.clone()))
                            .child(kbd("Esc")),
                    )
                    .child(
                        div()
                            .px_4()
                            .pt_3()
                            .flex()
                            .gap_2()
                            .child(chip("f-all", t.all, Filter::All, cx))
                            .child(chip("f-page", t.kind_page, Filter::Pages, cx))
                            .child(chip("f-card", t.kind_card, Filter::Cards, cx))
                            .child(chip("f-cmd", t.commands_chip, Filter::Commands, cx)),
                    )
                    .child(div().id("palette-list").flex_1().min_h_0().overflow_y_scroll().track_scroll(&p.scroll).pb_2().children(rows))
                    .child(footer),
            )
            .into_any_element(),
    )
}

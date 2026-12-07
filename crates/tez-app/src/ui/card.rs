//! Card window: title, column, alarm (date + time), short description,
//! linked pages. Changes are saved as they are made; Save (Ctrl+Enter)
//! checks the alarm fields and closes the window.

use gpui::{div, prelude::*, px, AnyElement, Context, CursorStyle, Entity, MouseButton, SharedString, Subscription, Window};
use tez_core::time::{from_local, local_day_bounds, now_ms, to_local, LocalTime, HOUR};
use tez_core::Id;
use tez_text::dates::{parse_date, parse_time};

use crate::app::{MenuKind, TezApp, View};
use crate::i18n::fmt;
use crate::theme::*;
use crate::ui::input::{InputEvent, TextInput};
use crate::ui::widgets::{caption, icon, icon_button, kbd, primary_button, scrim, tip};

pub const DESCRIPTION_LIMIT: usize = 280;
const LINK_SUGGESTIONS: usize = 6;

pub struct CardDetail {
    pub id: Id,
    pub title: Entity<TextInput>,
    pub desc: Entity<TextInput>,
    pub date: Entity<TextInput>,
    pub time: Entity<TextInput>,
    /// "Link page" search field, while open.
    pub link: Option<Entity<TextInput>>,
    pub link_ix: usize,
    _subs: Vec<Subscription>,
}

impl TezApp {
    pub fn open_card(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(card) = self.store.card(id) else {
            return;
        };
        let t = self.t();
        self.menu = None;
        self.palette = None;
        let title = cx.new(|cx| TextInput::new(t.card_title_placeholder, cx).with_size(24.).with_bold().with_text(card.title.clone()));
        let desc = cx.new(|cx| TextInput::new("", cx).with_size(15.).with_max_chars(DESCRIPTION_LIMIT).with_text(card.description.clone()));
        let (d, tm) = match card.alarm_at {
            Some(at) => (fmt::date(t, at), fmt::time(at)),
            None => (String::new(), String::new()),
        };
        let date = cx.new(|cx| TextInput::new(t.date_placeholder, cx).with_size(14.5).with_text(d));
        let time = cx.new(|cx| TextInput::new(t.time_placeholder, cx).with_size(14.5).with_text(tm));

        let text_sub = |input: &Entity<TextInput>, cx: &mut Context<Self>| {
            cx.subscribe(input, move |this, _, ev: &InputEvent, cx| match ev {
                InputEvent::Changed => this.save_card_text(cx),
                InputEvent::Submit { .. } | InputEvent::SubmitAlt => this.save_card(cx),
                InputEvent::Cancel => this.close_card(cx),
                _ => {}
            })
        };
        let alarm_sub = |input: &Entity<TextInput>, cx: &mut Context<Self>| {
            cx.subscribe(input, move |this, _, ev: &InputEvent, cx| match ev {
                InputEvent::Changed | InputEvent::Submit { .. } => {
                    this.save_card_alarm(cx);
                }
                InputEvent::SubmitAlt => this.save_card(cx),
                InputEvent::Cancel => this.close_card(cx),
                _ => {}
            })
        };
        let subs = vec![text_sub(&title, cx), text_sub(&desc, cx), alarm_sub(&date, cx), alarm_sub(&time, cx)];
        title.read(cx).focus(window);
        self.card = Some(CardDetail { id, title, desc, date, time, link: None, link_ix: 0, _subs: subs });
        cx.notify();
    }

    pub fn close_card(&mut self, cx: &mut Context<Self>) {
        self.card = None;
        if matches!(self.menu.as_ref().map(|m| m.kind), Some(MenuKind::CardColumn(_))) {
            self.menu = None;
        }
        self.focus_later(self.focus.clone(), cx);
    }

    /// Save button / Ctrl+Enter: store everything and close. Stays open if
    /// the alarm fields hold something that isn't a date and time.
    pub fn save_card(&mut self, cx: &mut Context<Self>) {
        let Some(c) = &self.card else { return };
        let empty = c.date.read(cx).text().trim().is_empty() && c.time.read(cx).text().trim().is_empty();
        let id = c.id;
        self.save_card_text(cx);
        if empty {
            if self.store.card(id).ok().and_then(|c| c.alarm_at).is_some() {
                self.run(cx, |s| s.set_alarm(id, None));
                self.ringing.retain(|c| *c != id);
            }
        } else if !self.save_card_alarm(cx) {
            self.show_toast(self.t().invalid_alarm, cx);
            return;
        }
        self.close_card(cx);
    }

    fn save_card_text(&mut self, cx: &mut Context<Self>) {
        let Some(c) = &self.card else { return };
        let id = c.id;
        let title = c.title.read(cx).text().trim().to_string();
        let desc = c.desc.read(cx).text().to_string();
        let Ok(card) = self.store.card(id) else {
            return;
        };
        let title = if title.is_empty() { card.title.clone() } else { title };
        if title != card.title || desc != card.description {
            self.run(cx, |s| s.update_card_text(id, &title, &desc));
        }
    }

    /// Set the alarm when both fields hold a valid date and time; returns
    /// whether they did.
    fn save_card_alarm(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(c) = &self.card else { return false };
        let id = c.id;
        let year = to_local(now_ms()).year;
        let date = parse_date(c.date.read(cx).text(), year);
        let time = parse_time(c.time.read(cx).text());
        let (Some((y, m, d)), Some((h, min))) = (date, time) else {
            return false;
        };
        let Some(at) = from_local(LocalTime { year: y, month: m, day: d, hour: h, minute: min }) else {
            return false;
        };
        if self.store.card(id).ok().and_then(|c| c.alarm_at) != Some(at) {
            self.run(cx, |s| s.set_alarm(id, Some(at)));
            // A moved alarm may ring again.
            self.forget_notified(id);
        }
        true
    }

    /// Next full hour today (or 09:00 tomorrow late in the evening).
    fn add_alarm(&mut self, cx: &mut Context<Self>) {
        let Some(c) = &self.card else { return };
        let id = c.id;
        let now = now_ms();
        let mut at = (now / HOUR + 1) * HOUR;
        let (_, end) = local_day_bounds(now);
        if at >= end - HOUR {
            let tomorrow = to_local(end + HOUR);
            at = from_local(LocalTime { hour: 9, minute: 0, ..tomorrow }).unwrap_or(at);
        }
        self.run(cx, |s| s.set_alarm(id, Some(at)));
        self.forget_notified(id);
        let t = self.t();
        let (d, tm) = (fmt::date(t, at), fmt::time(at));
        if let Some(c) = &self.card {
            let (date, time) = (c.date.clone(), c.time.clone());
            date.update(cx, |i, cx| i.set_text(d, cx));
            time.update(cx, |i, cx| i.set_text(tm, cx));
        }
    }

    fn clear_alarm(&mut self, cx: &mut Context<Self>) {
        let Some(c) = &self.card else { return };
        let id = c.id;
        let (date, time) = (c.date.clone(), c.time.clone());
        self.run(cx, |s| s.set_alarm(id, None));
        date.update(cx, |i, cx| i.set_text("", cx));
        time.update(cx, |i, cx| i.set_text("", cx));
        self.ringing.retain(|c| *c != id);
    }

    fn start_link_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let t = self.t();
        let Some(c) = self.card.as_mut() else { return };
        let input = cx.new(|cx| TextInput::new(t.search_pages, cx).with_size(14.));
        input.read(cx).focus(window);
        let sub = cx.subscribe(&input, |this, input, ev: &InputEvent, cx| match ev {
            InputEvent::Changed => {
                if let Some(c) = this.card.as_mut() {
                    c.link_ix = 0;
                }
                cx.notify();
            }
            InputEvent::Nav(d) => {
                if let Some(c) = this.card.as_mut() {
                    c.link_ix = (c.link_ix as i32 + d).clamp(0, LINK_SUGGESTIONS as i32 - 1) as usize;
                }
                cx.notify();
            }
            InputEvent::Submit { .. } => {
                let q = input.read(cx).text().to_string();
                let ix = this.card.as_ref().map(|c| c.link_ix).unwrap_or(0);
                if let Some(p) = this.link_suggestions(&q).get(ix) {
                    let pid = p.0;
                    this.link_page(pid, cx);
                }
            }
            InputEvent::Cancel => {
                if let Some(c) = this.card.as_mut() {
                    c.link = None;
                }
                cx.notify();
            }
            _ => {}
        });
        c.link = Some(input);
        c._subs.push(sub);
        cx.notify();
    }

    fn link_suggestions(&self, q: &str) -> Vec<(Id, String, String)> {
        let Some(c) = &self.card else {
            return Vec::new();
        };
        let linked: Vec<Id> = self.store.card_pages(c.id).unwrap_or_default().into_iter().map(|p| p.id).collect();
        let notebooks = self.store.notebooks().unwrap_or_default();
        self.store
            .page_suggestions(q, LINK_SUGGESTIONS + linked.len())
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !linked.contains(&p.id))
            .take(LINK_SUGGESTIONS)
            .map(|p| {
                let nb = notebooks.iter().find(|n| n.id == p.notebook_id).map(|n| n.name.clone()).unwrap_or_default();
                (p.id, p.title, nb)
            })
            .collect()
    }

    fn link_page(&mut self, page: Id, cx: &mut Context<Self>) {
        let Some(c) = self.card.as_mut() else { return };
        let id = c.id;
        c.link = None;
        self.run(cx, |s| s.link_card_page(id, page));
    }
}

pub fn render(app: &TezApp, window: &mut Window, cx: &mut Context<TezApp>) -> Option<AnyElement> {
    let c = app.card.as_ref()?;
    let t = app.t();
    let Ok(card) = app.store.card(c.id) else {
        return None;
    };
    let id = card.id;
    let place = app.store.card_place(id).ok();
    let pages = app.store.card_pages(id).unwrap_or_default();
    let notebooks = app.store.notebooks().unwrap_or_default();
    let desc_len = c.desc.read(cx).text().chars().count();
    let has_alarm = card.alarm_at.is_some();
    let focused = |i: &Entity<TextInput>| i.read(cx).is_focused(window);

    let row = |icon_name: &'static str, label: &'static str, content: AnyElement| {
        div()
            .flex()
            .items_center()
            .min_h(px(40.))
            .child(
                div()
                    .w(px(150.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_color(rgb(TEXT_2))
                    .child(icon(icon_name, 16., TEXT_2))
                    .child(label),
            )
            .child(content)
    };
    let chip = |id: &'static str| {
        div().id(id).h(px(38.)).px_3().flex().items_center().gap_2().rounded(px(8.)).border_1().border_color(rgb(BORDER)).bg(rgb(BG))
    };

    let column_picker = chip("card-column")
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.bg(rgb(SELECTED)))
        .child(SharedString::from(place.as_ref().map(|p| p.column_name.clone()).unwrap_or_default()))
        .child(icon("chevron-down", 14., TEXT_2))
        .on_click(cx.listener(move |this, _, window, cx| this.open_menu(MenuKind::CardColumn(id), window, cx)));

    let alarm = if has_alarm {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                chip("card-date")
                    .w(px(150.))
                    .when(focused(&c.date), |d| d.border_color(rgb(ACCENT)))
                    .child(icon("calendar", 15., TEXT_2))
                    .child(c.date.clone()),
            )
            .child(
                chip("card-time")
                    .w(px(100.))
                    .when(focused(&c.time), |d| d.border_color(rgb(ACCENT)))
                    .child(icon("clock", 15., TEXT_2))
                    .child(c.time.clone()),
            )
            .child(icon_button("card-alarm-clear", "x", 14.).on_click(cx.listener(|this, _, _, cx| this.clear_alarm(cx))))
            .into_any_element()
    } else {
        chip("card-add-alarm")
            .cursor(CursorStyle::PointingHand)
            .hover(|s| s.bg(rgb(SELECTED)))
            .text_color(rgb(TEXT_2))
            .child(icon("plus", 14., TEXT_2))
            .child(t.add_alarm)
            .on_click(cx.listener(|this, _, _, cx| this.add_alarm(cx)))
            .into_any_element()
    };

    let linked_pages = pages.iter().map(|p| {
        let pid = p.id;
        let nb = notebooks.iter().find(|n| n.id == p.notebook_id).map(|n| n.name.clone()).unwrap_or_default();
        div()
            .id(("card-page", pid as u64))
            .h(px(46.))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(BG))
            .cursor(CursorStyle::PointingHand)
            .hover(|s| s.border_color(rgb(MUTED)))
            .child(icon("file", 16., TEXT_2))
            .child(div().text_size(px(14.5)).child(SharedString::from(p.title.clone())))
            .child(div().flex_1().text_size(px(13.5)).text_color(rgb(MUTED)).child(SharedString::from(nb)))
            .child(icon_button(("card-unlink", pid as u64), "x", 14.).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.run(cx, |s| s.unlink_card_page(id, pid));
                }),
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.close_card(cx);
                this.show(View::Page(pid), cx);
            }))
    });

    let link_area = match &c.link {
        Some(input) => {
            let q = input.read(cx).text().to_string();
            let sugg = app.link_suggestions(&q);
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .h(px(40.))
                        .px_3()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(ACCENT))
                        .bg(rgb(BG))
                        .child(icon("search", 15., MUTED))
                        .child(input.clone()),
                )
                .children(sugg.into_iter().enumerate().map(|(i, (pid, title, nb))| {
                    div()
                        .id(("link-sugg", pid as u64))
                        .h(px(34.))
                        .px_3()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(6.))
                        .cursor(CursorStyle::PointingHand)
                        .when(i == c.link_ix, |d| d.bg(rgb(SELECTED)))
                        .hover(|s| s.bg(rgb(SELECTED)))
                        .child(icon("file", 14., TEXT_2))
                        .child(SharedString::from(title))
                        .child(div().text_color(rgb(MUTED)).text_size(px(13.)).child(SharedString::from(nb)))
                        .on_click(cx.listener(move |this, _, _, cx| this.link_page(pid, cx)))
                }))
                .into_any_element()
        }
        None => div()
            .id("card-link-page")
            .h(px(38.))
            .px_3()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(8.))
            .text_color(rgb(TEXT))
            .cursor(CursorStyle::PointingHand)
            .hover(|s| s.bg(rgb(SELECTED)))
            .child(icon("page-link", 15., TEXT_2))
            .child(t.link_page)
            .on_click(cx.listener(|this, _, window, cx| this.start_link_search(window, cx)))
            .into_any_element(),
    };

    let header = div()
        .h(px(56.))
        .px_5()
        .flex()
        .items_center()
        .gap_2()
        .border_b_1()
        .border_color(rgb(BORDER))
        .child(icon("board", 16., TEXT_2))
        .child(div().flex_1().text_color(rgb(TEXT_2)).child(SharedString::from(place.as_ref().map(|p| p.board_name.clone()).unwrap_or_default())))
        .child(div().text_size(px(13.5)).text_color(rgb(MUTED)).child(format!("{}: {}", t.created, fmt::date_time(t, card.created_at))))
        .child(div().w(px(1.)).h(px(24.)).mx_2().bg(rgb(BORDER)))
        .child(icon_button("card-archive", "archive", 16.).tooltip(tip(t.archive)).on_click(cx.listener(move |this, _, _, cx| {
            this.run(cx, |s| s.archive_card(id));
            this.close_card(cx);
        })))
        .child(icon_button("card-delete", "trash", 16.).on_click(cx.listener(move |this, _, _, cx| {
            this.run(cx, |s| s.delete_card(id));
            this.ringing.retain(|c| *c != id);
            this.close_card(cx);
        })))
        .child(icon_button("card-close", "x", 16.).on_click(cx.listener(|this, _, _, cx| this.close_card(cx))));

    let body = div()
        .p_6()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .h(px(56.))
                .px_4()
                .flex()
                .items_center()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(if focused(&c.title) { ACCENT } else { BORDER }))
                .bg(rgb(RAISED))
                .child(c.title.clone()),
        )
        .child(div().flex().flex_col().gap_2().child(row("board", t.column, column_picker.into_any_element())).child(row("bell", t.alarm, alarm)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().flex().justify_between().child(caption(t.short_description)).child(caption(format!("{desc_len} / {DESCRIPTION_LIMIT}"))))
                .child(
                    div()
                        .h(px(52.))
                        .px_4()
                        .flex()
                        .items_center()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(rgb(if focused(&c.desc) { ACCENT } else { BORDER }))
                        .bg(rgb(RAISED))
                        .child(c.desc.clone()),
                ),
        )
        .child(
            div().flex().flex_col().gap_2().child(caption(format!("{} · {}", t.linked_pages, pages.len()))).children(linked_pages).child(link_area),
        );

    let footer = div()
        .px_6()
        .py_4()
        .flex()
        .items_center()
        .justify_end()
        .gap_3()
        .border_t_1()
        .border_color(rgb(BORDER))
        .child(kbd(if cfg!(target_os = "macos") { "⌘ Enter" } else { "Ctrl Enter" }))
        .child(primary_button("card-save", Some("check"), t.save).on_click(cx.listener(|this, _, _, cx| this.save_card(cx))));

    Some(
        scrim("card-scrim")
            .flex()
            .items_start()
            .justify_center()
            .pt(px(64.))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.close_card(cx)))
            .child(
                crate::ui::widgets::dialog_panel(720.)
                    .max_h(px(720.))
                    .id("card-dialog")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .overflow_y_scroll()
                    .child(header)
                    .child(body)
                    .child(footer),
            )
            .into_any_element(),
    )
}

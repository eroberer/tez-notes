//! Kanban board view: header, columns with their cards, drag-and-drop
//! between and within columns, adding cards and columns in place, and the
//! archive drawer. Clicking a card opens the card window (`ui::card`).

use gpui::{div, prelude::*, px, Context, CursorStyle, Div, Focusable, Render, SharedString, Window};
use tez_core::time::{local_day_bounds, now_ms};
use tez_core::{Card, Id};

use crate::app::{EditTarget, MenuKind, TezApp};
use crate::i18n::fmt;
use crate::theme::*;
use crate::ui::widgets::{button, icon, icon_button, primary_button, tip};

/// What is being dragged: a card.
#[derive(Clone)]
pub struct DraggedCard {
    pub id: Id,
    pub title: SharedString,
}

/// The card under the mouse while dragging.
pub struct CardGhost {
    title: SharedString,
}

impl Render for CardGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(260.))
            .px_4()
            .py_3()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(ACCENT))
            .bg(rgb(RAISED))
            .shadow_lg()
            .text_color(rgb(TEXT))
            .text_size(px(14.5))
            .child(self.title.clone())
    }
}

/// Columns whose cards are finished and shown crossed out.
pub fn is_done_column(name: &str) -> bool {
    matches!(tez_text::fold(name.trim()).as_str(), "done" | "tamamlandi" | "bitti" | "tamam" | "bitenler")
}

/// The small alarm label on a card: orange when due today or overdue.
pub fn alarm_chip(t: &crate::i18n::Labels, card: &Card, now: i64) -> Option<Div> {
    let at = card.alarm_at?;
    let (_, day_end) = local_day_bounds(now);
    let hot = card.alarm_ack_at.is_none() && at < day_end;
    Some(
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .h(px(24.))
            .px(px(8.))
            .rounded(px(6.))
            .text_size(px(12.5))
            .when(hot, |d| d.bg(rgb(TINT)).text_color(rgb(ACCENT_TEXT)))
            .when(!hot, |d| d.bg(rgb(SELECTED)).text_color(rgb(TEXT_2)))
            .child(icon("bell", 12., if hot { ACCENT_TEXT } else { TEXT_2 }))
            .child(fmt::alarm_short(t, at, now)),
    )
}

fn card_view(app: &TezApp, card: &Card, done: bool, after: Option<String>, col_id: Id, now: i64, cx: &mut Context<TezApp>) -> impl IntoElement {
    let t = app.t();
    let id = card.id;
    let before = card.position.clone();
    let drag = DraggedCard { id, title: card.title.clone().into() };
    let chip = if done { None } else { alarm_chip(t, card, now) };
    let has_meta = chip.is_some() || card.page_count > 0;
    div()
        .id(("card", id as u64))
        .px_4()
        .py(px(12.))
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(RAISED))
        .flex()
        .flex_col()
        .gap(px(10.))
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.border_color(rgb(MUTED)))
        .child(
            div()
                .text_size(px(14.5))
                .text_color(rgb(if done { MUTED } else { TEXT }))
                .when(done, |d| d.line_through())
                .child(SharedString::from(card.title.clone())),
        )
        .when(has_meta, |d| {
            d.child(div().flex().items_center().gap_3().children(chip).when(card.page_count > 0, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.5))
                        .text_color(rgb(MUTED))
                        .child(icon("file", 13., MUTED))
                        .child(card.page_count.to_string()),
                )
            }))
        })
        .on_drag(drag, |d, _, _, cx| cx.new(|_| CardGhost { title: d.title.clone() }))
        .drag_over::<DraggedCard>(|s, _, _, _| s.border_color(rgb(ACCENT)).bg(rgb(TINT)))
        .on_drop(cx.listener(move |this, d: &DraggedCard, _, cx| {
            if d.id != id {
                let (a, b) = (after.clone(), before.clone());
                this.run(cx, |s| s.move_card(d.id, col_id, a.as_deref(), Some(&b)));
            }
        }))
        .on_click(cx.listener(move |this, _, window, cx| this.open_card(id, window, cx)))
}

pub fn render(app: &TezApp, board_id: Id, _window: &mut Window, cx: &mut Context<TezApp>) -> impl IntoElement {
    let t = app.t();
    let now = now_ms();
    let name = app.store.boards().ok().and_then(|v| v.into_iter().find(|b| b.id == board_id)).map(|b| b.name).unwrap_or_default();
    let columns = app.store.columns(board_id).unwrap_or_default();
    let count = app.store.board_card_count(board_id).unwrap_or(0);
    let first_col = columns.first().map(|c| c.id);

    let mut cols = Vec::new();
    for col in columns {
        let cards = app.store.cards(col.id).unwrap_or_default();
        let col_id = col.id;
        let done = is_done_column(&col.name);
        let mut prev: Option<String> = None;
        let mut card_els = Vec::new();
        for c in &cards {
            card_els.push(card_view(app, c, done, prev.clone(), col_id, now, cx).into_any_element());
            prev = Some(c.position.clone());
        }
        let header = match app.editing(EditTarget::Column(col_id)) {
            Some(input) => div()
                .h(px(30.))
                .px_2()
                .flex()
                .items_center()
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(ACCENT))
                .bg(rgb(BG))
                .child(input)
                .into_any_element(),
            None => div()
                .id(("col-head", col_id as u64))
                .h(px(30.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div().flex_1().truncate().text_size(px(15.)).font_weight(gpui::FontWeight::SEMIBOLD).child(SharedString::from(col.name.clone())),
                )
                .child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(cards.len().to_string()))
                .child(icon_button(("col-more", col_id as u64), "more", 14.).on_click(cx.listener(move |this, _, window, cx| {
                    this.open_menu(MenuKind::Column(col_id), window, cx);
                })))
                .on_click({
                    let name = col.name.clone();
                    cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                        if ev.click_count() == 2 {
                            this.start_edit(EditTarget::Column(col_id), &name, cx);
                        }
                    })
                })
                .into_any_element(),
        };
        let adder = match app.editing(EditTarget::NewCard(col_id)) {
            Some(input) => {
                let field = input.clone();
                div()
                    .pl_3()
                    .pr(px(6.))
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(ACCENT))
                    .bg(rgb(RAISED))
                    .child(div().flex_1().min_w_0().child(input))
                    // Same as Enter: add the card and keep the field open for the next one.
                    .child(
                        div()
                            .id(("add-card-save", col_id as u64))
                            .flex_none()
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.))
                            .bg(rgb(TEXT))
                            .cursor(CursorStyle::PointingHand)
                            .hover(|s| s.opacity(0.85))
                            .tooltip(tip(format!("{} (Enter)", t.save)))
                            .child(icon("check", 15., SURFACE))
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let text = field.read(cx).text().trim().to_string();
                                this.commit_edit(&text, cx);
                                if this.editing(EditTarget::NewCard(col_id)).is_some() {
                                    this.focus_next = Some(field.focus_handle(cx));
                                }
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            }
            None => div()
                .id(("add-card", col_id as u64))
                .h(px(40.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .border_1()
                .border_dashed()
                .border_color(rgb(BORDER))
                .text_size(px(14.))
                .text_color(rgb(TEXT_2))
                .cursor(CursorStyle::PointingHand)
                .hover(|s| s.bg(rgb(SELECTED)).text_color(rgb(TEXT)))
                .child(format!("+ {}", t.add_card))
                .on_click(cx.listener(move |this, _, _, cx| this.start_edit(EditTarget::NewCard(col_id), "", cx)))
                .into_any_element(),
        };
        let column = div()
            .id(("col", col_id as u64))
            .w(px(290.))
            .flex_none()
            .max_h_full()
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(BG))
            .flex()
            .flex_col()
            .gap(px(10.))
            .drag_over::<DraggedCard>(|s, _, _, _| s.border_color(rgb(ACCENT)))
            .on_drop(cx.listener(move |this, d: &DraggedCard, _, cx| {
                // Dropped on the column itself (not on a card): to the bottom.
                this.run(cx, |s| s.move_card(d.id, col_id, None, None));
            }))
            .child(header)
            .child(div().id(("col-cards", col_id as u64)).flex().flex_col().gap(px(10.)).overflow_y_scroll().children(card_els))
            .child(adder);
        cols.push(column);
    }

    let new_column = match app.editing(EditTarget::NewColumn(board_id)) {
        Some(input) => div()
            .w(px(290.))
            .flex_none()
            .h(px(54.))
            .px_3()
            .flex()
            .items_center()
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(ACCENT))
            .bg(rgb(BG))
            .child(input)
            .into_any_element(),
        None => div()
            .id("new-column")
            .w(px(290.))
            .flex_none()
            .h(px(54.))
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .rounded(px(12.))
            .border_1()
            .border_dashed()
            .border_color(rgb(BORDER))
            .text_color(rgb(TEXT_2))
            .cursor(CursorStyle::PointingHand)
            .hover(|s| s.bg(rgb(BG)).text_color(rgb(TEXT)))
            .child(icon("plus", 15., TEXT_2))
            .child(t.add_column)
            .on_click(cx.listener(move |this, _, _, cx| this.start_edit(EditTarget::NewColumn(board_id), "", cx)))
            .into_any_element(),
    };

    let title = match app.editing(EditTarget::Board(board_id)) {
        Some(input) => div()
            .w(px(420.))
            .h(px(44.))
            .px_3()
            .flex()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(ACCENT))
            .bg(rgb(BG))
            .child(input)
            .into_any_element(),
        None => div()
            .id("board-title")
            .text_size(px(28.))
            .font_weight(gpui::FontWeight::BOLD)
            .cursor(CursorStyle::IBeam)
            .child(SharedString::from(name.clone()))
            .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                if ev.click_count() == 2 {
                    this.start_edit(EditTarget::Board(board_id), &name, cx);
                }
            }))
            .into_any_element(),
    };

    let header = div()
        .flex_none()
        .px(px(32.))
        .pt(px(26.))
        .pb(px(18.))
        .flex()
        .items_center()
        .gap_3()
        .child(title)
        .child(
            div()
                .px(px(10.))
                .py(px(2.))
                .rounded_full()
                .border_1()
                .border_color(rgb(BORDER))
                .text_size(px(13.5))
                .text_color(rgb(TEXT_2))
                .child(format!("{count} {}", t.cards_count)),
        )
        .child(div().flex_1())
        .child(button("board-archive", Some("archive"), t.archive).when(app.archive_open, |d| d.bg(rgb(SELECTED))).on_click(cx.listener(
            |this, _, _, cx| {
                this.archive_open = !this.archive_open;
                cx.notify();
            },
        )))
        .child(
            button("board-add-column", Some("plus"), t.add_column)
                .on_click(cx.listener(move |this, _, _, cx| this.start_edit(EditTarget::NewColumn(board_id), "", cx))),
        )
        .child(primary_button("board-new-card", Some("plus"), t.new_card).on_click(cx.listener(move |this, _, _, cx| {
            if let Some(col) = first_col {
                this.start_edit(EditTarget::NewCard(col), "", cx);
            }
        })));

    let archive = app.archive_open.then(|| {
        let archived = app.store.archived_cards(board_id).unwrap_or_default();
        div()
            .id("archive-drawer")
            .w(px(320.))
            .flex_none()
            .h_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .border_l_1()
            .border_color(rgb(BORDER))
            .bg(rgb(BG))
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_1()
                    .child(div().text_size(px(14.)).font_weight(gpui::FontWeight::SEMIBOLD).child(t.archived_cards))
                    .child(icon_button("archive-close", "x", 14.).on_click(cx.listener(|this, _, _, cx| {
                        this.archive_open = false;
                        cx.notify();
                    }))),
            )
            .when(archived.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(t.no_archived)))
            .children(archived.into_iter().map(|c| {
                let id = c.id;
                div()
                    .id(("arch", id as u64))
                    .p_3()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(RAISED))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_size(px(14.)).child(SharedString::from(c.title.clone())))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child(div().flex_1().child(c.archived_at.map(|a| fmt::date(t, a)).unwrap_or_default()))
                            .child(
                                div()
                                    .id(("arch-restore", id as u64))
                                    .px_2()
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .text_color(rgb(TEXT))
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(|s| s.bg(rgb(SELECTED)))
                                    .child(t.restore)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.run(cx, |s| s.restore_card(id));
                                    })),
                            )
                            .child(
                                div()
                                    .id(("arch-del", id as u64))
                                    .px_2()
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .text_color(rgb(ACCENT_TEXT))
                                    .cursor(CursorStyle::PointingHand)
                                    .hover(|s| s.bg(rgb(SELECTED)))
                                    .child(t.delete_forever)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.run(cx, |s| s.delete_card(id));
                                    })),
                            ),
                    )
            }))
    });

    div()
        .flex_1()
        .min_w_0()
        .flex()
        .bg(rgb(SURFACE))
        .child(
            div().flex_1().min_w_0().flex().flex_col().child(header).child(
                div()
                    .id("board-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_x_scroll()
                    .px(px(32.))
                    .pb_6()
                    .flex()
                    .items_start()
                    .gap(px(16.))
                    .children(cols)
                    .child(new_column),
            ),
        )
        .children(archive)
}

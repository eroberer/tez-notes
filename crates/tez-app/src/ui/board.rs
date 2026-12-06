//! Kanban board view: columns with their cards. Drag-and-drop and the card
//! detail window come in the next phase; "Add card" already works.

use gpui::{div, prelude::*, px, rgb, Context, SharedString};
use tez_core::time::now_ms;
use tez_core::{Card, Id};

use crate::app::TezApp;
use crate::theme::*;

fn card_view(card: &Card, now: i64) -> impl IntoElement {
    let overdue = card.alarm_overdue(now);
    div()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(SURFACE))
        .flex()
        .flex_col()
        .gap_2()
        .child(SharedString::from(card.title.clone()))
        .when(card.alarm_at.is_some() || card.page_count > 0, |d| {
            d.child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .when(card.alarm_at.is_some(), |d| {
                        d.child(
                            div()
                                .px_1p5()
                                .rounded_md()
                                .when(overdue, |d| d.bg(rgb(TINT)).text_color(rgb(ACCENT_TEXT)))
                                .when(!overdue, |d| d.bg(rgb(SELECTED)).text_color(rgb(TEXT_2)))
                                .child("⏰"),
                        )
                    })
                    .when(card.page_count > 0, |d| {
                        d.child(div().text_color(rgb(MUTED)).child(format!("▤ {}", card.page_count)))
                    }),
            )
        })
}

pub fn render(app: &TezApp, board_id: Id, cx: &mut Context<TezApp>) -> impl IntoElement {
    let now = now_ms();
    let name = app
        .store
        .boards()
        .ok()
        .and_then(|v| v.into_iter().find(|b| b.id == board_id))
        .map(|b| b.name)
        .unwrap_or_default();
    let columns = app.store.columns(board_id).unwrap_or_default();
    let add_label = app.t().add_card;

    let cols = columns.into_iter().map(|col| {
        let cards = app.store.cards(col.id).unwrap_or_default();
        let col_id = col.id;
        div()
            .w(px(272.))
            .flex_none()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(BG))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .px_1()
                    .child(SharedString::from(col.name.clone()))
                    .child(div().text_color(rgb(MUTED)).child(cards.len().to_string())),
            )
            .children(cards.iter().map(|c| card_view(c, now)))
            .child(
                div()
                    .id(SharedString::from(format!("add-card-{col_id}")))
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(BORDER))
                    .text_color(rgb(TEXT_2))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(SELECTED)))
                    .child(format!("+ {add_label}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let title = this.t().add_card;
                        this.run(cx, |s| s.create_card(col_id, title));
                    })),
            )
    });

    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .bg(rgb(SURFACE))
        .child(div().px_6().pt_5().pb_2().text_xl().child(SharedString::from(name)))
        .child(
            div()
                .id("board-scroll")
                .flex_1()
                .overflow_x_scroll()
                .px_6()
                .pb_6()
                .flex()
                .items_start()
                .gap_3()
                .children(cols),
        )
}

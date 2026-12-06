//! Page view. For now it shows the page read-only (title, text, backlinks);
//! the block editor replaces the body area in the next phase.

use gpui::{div, prelude::*, px, rgb, Context, SharedString};
use tez_core::Id;

use crate::app::{Selection, TezApp};
use crate::theme::*;

pub fn render(app: &TezApp, id: Id, cx: &mut Context<TezApp>) -> impl IntoElement {
    let Ok(page) = app.store.page(id) else {
        return div().flex_1().into_any_element();
    };
    let backlinks = app.store.backlinks(id).unwrap_or_default();
    let notebook = app
        .store
        .notebooks()
        .ok()
        .and_then(|v| v.into_iter().find(|n| n.id == page.notebook_id))
        .map(|n| n.name)
        .unwrap_or_default();

    let body = div().flex().flex_col().gap_1().children(page.body.lines().map(|line| {
        let l = line.trim_end();
        let el = div().min_h(px(22.)).text_color(rgb(TEXT_2));
        if let Some(h) = l.strip_prefix("## ") {
            el.mt_3().text_lg().text_color(rgb(TEXT)).child(SharedString::from(h.to_string()))
        } else if let Some(h) = l.strip_prefix("# ") {
            el.mt_3().text_xl().text_color(rgb(TEXT)).child(SharedString::from(h.to_string()))
        } else {
            el.child(SharedString::from(l.to_string()))
        }
    }));

    let side = div()
        .w(px(240.))
        .h_full()
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .border_l_1()
        .border_color(rgb(BORDER))
        .child(div().text_xs().text_color(rgb(MUTED)).child(format!("{} · {}", app.t().linked_here, backlinks.len())))
        .children(backlinks.into_iter().map(|b| {
            let src = b.source_page_id;
            div()
                .id(SharedString::from(format!("bl-{src}")))
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(RAISED))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(MUTED)))
                .child(div().text_color(rgb(TEXT)).child(SharedString::from(b.source_title)))
                .child(div().text_xs().text_color(rgb(TEXT_2)).child(SharedString::from(b.context)))
                .on_click(cx.listener(move |this, _, _, cx| this.select(Selection::Page(src), cx)))
        }));

    div()
        .flex_1()
        .flex()
        .min_w_0()
        .bg(rgb(SURFACE))
        .child(
            div()
                .id("page-scroll")
                .flex_1()
                .overflow_y_scroll()
                .px(px(48.))
                .py_8()
                .child(
                    div()
                        .max_w(px(720.))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(div().text_xs().text_color(rgb(MUTED)).child(SharedString::from(notebook)))
                        .child(div().text_2xl().child(SharedString::from(page.title)))
                        .child(body),
                ),
        )
        .child(side)
        .into_any_element()
}

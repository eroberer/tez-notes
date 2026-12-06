//! Left sidebar: New page, Today / Overdue, notebooks with their pages,
//! boards, trash and settings. Pinned items come first (the store sorts them).

use gpui::{div, prelude::*, px, rgb, Context, SharedString};
use tez_core::time::now_ms;
use tez_text::PageKind;

use crate::app::{Selection, TezApp};
use crate::theme::*;

fn row(id: SharedString, label: SharedString, indent: f32, active: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .h(px(30.))
        .pl(px(8. + indent))
        .pr_2()
        .rounded_md()
        .cursor_pointer()
        .text_color(rgb(if active { TEXT } else { TEXT_2 }))
        .when(active, |d| d.bg(rgb(SELECTED)))
        .hover(|s| s.bg(rgb(SELECTED)))
        .child(label)
}

fn section_title(label: &'static str) -> impl IntoElement {
    div().pt_4().pb_1().px_2().text_xs().text_color(rgb(MUTED)).child(label)
}

fn badge(n: usize, strong: bool) -> impl IntoElement {
    div()
        .ml_auto()
        .px_1p5()
        .rounded_full()
        .text_xs()
        .when(strong, |d| d.bg(rgb(ACCENT)).text_color(rgb(SURFACE)))
        .when(!strong, |d| d.bg(rgb(TINT)).text_color(rgb(ACCENT_TEXT)))
        .child(n.to_string())
}

pub fn render(app: &TezApp, cx: &mut Context<TezApp>) -> impl IntoElement {
    let t = app.t();
    let overdue = app.store.due_alarms(now_ms()).map(|v| v.len()).unwrap_or(0);

    let mut tree = div().flex().flex_col().gap_0p5();
    for nb in app.store.notebooks().unwrap_or_default() {
        let nb_id = nb.id;
        let collapsed = nb.collapsed;
        tree = tree.child(
            row(SharedString::from(format!("nb-{nb_id}")), SharedString::from(nb.name.clone()), 0., false)
                .child(div().ml_auto().text_xs().text_color(rgb(MUTED)).child(if nb.pinned { "•" } else { "" }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.run(cx, |s| s.set_notebook_collapsed(nb_id, !collapsed));
                })),
        );
        if !collapsed {
            for p in app.store.pages(nb_id).unwrap_or_default() {
                let pid = p.id;
                let active = app.selection == Selection::Page(pid);
                tree = tree.child(
                    row(SharedString::from(format!("page-{pid}")), SharedString::from(p.title.clone()), 18., active)
                        .on_click(cx.listener(move |this, _, _, cx| this.select(Selection::Page(pid), cx))),
                );
            }
        }
    }

    let mut boards = div().flex().flex_col().gap_0p5();
    for b in app.store.boards().unwrap_or_default() {
        let bid = b.id;
        let active = app.selection == Selection::Board(bid);
        boards = boards.child(
            row(SharedString::from(format!("board-{bid}")), SharedString::from(b.name.clone()), 0., active)
                .on_click(cx.listener(move |this, _, _, cx| this.select(Selection::Board(bid), cx))),
        );
    }

    let new_page_label = t.new_page;
    div()
        .flex()
        .flex_col()
        .w(px(248.))
        .h_full()
        .p_2()
        .bg(rgb(BG))
        .border_r_1()
        .border_color(rgb(BORDER))
        .child(
            row("new-page".into(), new_page_label.into(), 0., false)
                .text_color(rgb(TEXT))
                .child(div().ml_auto().text_xs().text_color(rgb(MUTED)).child("Ctrl N"))
                .on_click(cx.listener(|this, _, _, cx| {
                    // New page in the notebook of the open page, else the first notebook.
                    let nb = match this.selection {
                        Selection::Page(id) => this.store.page(id).ok().map(|p| p.notebook_id),
                        _ => None,
                    }
                    .or_else(|| this.store.notebooks().ok().and_then(|v| v.first().map(|n| n.id)));
                    let title = this.t().new_page;
                    if let Some(nb) = nb {
                        if let Some(id) = this.run(cx, |s| s.create_page(nb, title, PageKind::Rich, "")) {
                            this.select(Selection::Page(id), cx);
                        }
                    }
                })),
        )
        .child(row("today".into(), t.today.into(), 0., false))
        .child(row("overdue".into(), t.overdue.into(), 0., false).when(overdue > 0, |d| d.child(badge(overdue, false))))
        .child(
            div()
                .id("sidebar-scroll")
                .flex_1()
                .overflow_y_scroll()
                .child(section_title(t.notebooks))
                .child(tree)
                .child(
                    row("add-notebook".into(), format!("+ {}", t.add_notebook).into(), 0., false)
                        .text_color(rgb(MUTED))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let name = this.t().notebooks;
                            this.run(cx, |s| s.create_notebook(name));
                        })),
                )
                .child(section_title(t.boards))
                .child(boards)
                .child(
                    row("add-board".into(), format!("+ {}", t.add_board).into(), 0., false)
                        .text_color(rgb(MUTED))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let name = this.t().boards;
                            if let Some(id) = this.run(cx, |s| s.create_board(name)) {
                                this.select(Selection::Board(id), cx);
                            }
                        })),
                ),
        )
        .child(row("trash".into(), t.trash.into(), 0., false))
        .child(row("settings".into(), t.settings.into(), 0., false))
}

//! Left sidebar: New page, Today / Overdue, notebooks with their pages,
//! boards, trash and settings. Pinned items come first (the store sorts them).

use gpui::{div, prelude::*, px, svg, AnyElement, Context, CursorStyle, Div, MouseButton, SharedString, Stateful};

use crate::app::{EditTarget, MenuKind, TezApp, View};
use crate::theme::*;
use crate::ui::widgets::{badge, icon, tip};

/// Pages shown under a notebook before "N more pages".
const VISIBLE_PAGES: usize = 5;

fn row(id: impl Into<gpui::ElementId>, indent: f32, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .group("row")
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .h(px(32.))
        .pl(px(10. + indent))
        .pr(px(6.))
        .rounded(px(7.))
        .cursor(CursorStyle::PointingHand)
        .text_size(px(14.))
        .text_color(rgb(if active { TEXT } else { TEXT_2 }))
        .when(active, |d| d.bg(rgb(SELECTED)))
        .when(!active, |d| d.hover(|s| s.bg(rgb(SURFACE)).text_color(rgb(TEXT))))
}

fn label(text: impl Into<SharedString>) -> Div {
    div().flex_1().min_w_0().truncate().child(text.into())
}

/// A small icon button that shows on row hover.
fn row_action(id: impl Into<gpui::ElementId>, name: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(22.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .text_color(rgb(MUTED))
        .invisible()
        .group_hover("row", |s| s.visible())
        .hover(|s| s.bg(rgb(BORDER)).text_color(rgb(TEXT)))
        .child(svg().path(format!("icons/{name}.svg")).size(px(13.)).text_color(rgb(TEXT_2)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

fn pin_mark() -> AnyElement {
    div().flex_none().size(px(22.)).flex().items_center().justify_center().child(icon("pin", 12., MUTED)).into_any_element()
}

fn section(id: &'static str, title: &'static str, open: bool) -> Stateful<Div> {
    div()
        .id(id)
        .group("row")
        .flex_none()
        .flex()
        .items_center()
        .gap_1()
        .h(px(30.))
        .mt_3()
        .pl(px(10.))
        .pr(px(6.))
        .rounded(px(6.))
        .cursor(CursorStyle::PointingHand)
        .text_size(px(12.5))
        .text_color(rgb(MUTED))
        .child(icon(if open { "chevron-down" } else { "chevron-right" }, 12., MUTED))
        .child(div().flex_1().ml_1().child(title))
}

fn inline_input(input: gpui::Entity<crate::ui::input::TextInput>, indent: f32) -> Div {
    div()
        .flex_none()
        .h(px(32.))
        .ml(px(6. + indent))
        .px_2()
        .flex()
        .items_center()
        .rounded(px(7.))
        .border_1()
        .border_color(rgb(ACCENT))
        .bg(rgb(SURFACE))
        .child(input)
}

pub fn render(app: &TezApp, cx: &mut Context<TezApp>) -> impl IntoElement {
    let t = app.t();
    let view = app.view();
    let (today, overdue) = app.alarm_counts();
    let mac = cfg!(target_os = "macos");

    // ---- notebooks ----
    let mut tree = div().flex().flex_col().gap(px(2.));
    let notebooks = app.store.notebooks().unwrap_or_default();
    for nb in &notebooks {
        let nb_id = nb.id;
        let collapsed = nb.collapsed;
        if let Some(input) = app.editing(EditTarget::Notebook(nb_id)) {
            tree = tree.child(inline_input(input, 0.));
        } else {
            tree = tree.child(
                row(("nb", nb_id as u64), 0., false)
                    .pl(px(4.))
                    .child(icon(if collapsed { "chevron-right" } else { "chevron-down" }, 13., MUTED))
                    .child(icon("notebook", 16., TEXT_2))
                    .child(label(nb.name.clone()))
                    .child(row_action(("nb-add", nb_id as u64), "plus").on_click(cx.listener(move |this, _, _, cx| {
                        this.new_page_in(Some(nb_id), None, cx);
                    })))
                    .child(row_action(("nb-more", nb_id as u64), "more").on_click(cx.listener(move |this, _, window, cx| {
                        this.open_menu(MenuKind::Notebook(nb_id), window, cx);
                    })))
                    .when(nb.pinned, |d| d.child(pin_mark()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.run(cx, |s| s.set_notebook_collapsed(nb_id, !collapsed));
                    })),
            );
        }
        if collapsed {
            continue;
        }
        let pages = app.store.pages(nb_id).unwrap_or_default();
        let expanded = app.expanded.contains(&nb_id);
        let limit = if expanded || pages.len() <= VISIBLE_PAGES + 1 { pages.len() } else { VISIBLE_PAGES };
        for (i, p) in pages.iter().enumerate() {
            let pid = p.id;
            let active = view == View::Page(pid);
            // Keep the open page visible even past the limit.
            if i >= limit && !active {
                continue;
            }
            if let Some(input) = app.editing(EditTarget::Page(pid)) {
                tree = tree.child(inline_input(input, 26.));
                continue;
            }
            tree = tree.child(
                row(("page", pid as u64), 26., active)
                    .child(icon("file", 15., if active { TEXT } else { TEXT_2 }))
                    .child(label(p.title.clone()))
                    .child(row_action(("page-more", pid as u64), "more").on_click(cx.listener(move |this, _, window, cx| {
                        this.open_menu(MenuKind::Page(pid), window, cx);
                    })))
                    .when(p.pinned, |d| d.child(pin_mark()))
                    .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                        if ev.modifiers().secondary() {
                            this.open_in_new_tab(View::Page(pid), cx);
                        } else {
                            this.show(View::Page(pid), cx);
                        }
                    })),
            );
        }
        if pages.is_empty() {
            tree = tree.child(div().h(px(28.)).pl(px(36.)).flex().items_center().text_size(px(13.)).text_color(rgb(MUTED)).child(t.empty_notebook));
        } else if pages.len() > VISIBLE_PAGES + 1 {
            let text = if expanded { t.fewer_pages.to_string() } else { format!("{} {}", pages.len() - VISIBLE_PAGES, t.more_pages) };
            tree = tree.child(
                row(("more", nb_id as u64), 26., false)
                    .h(px(28.))
                    .text_size(px(13.))
                    .text_color(rgb(MUTED))
                    .child(div().w(px(15.)).flex().justify_center().child("···"))
                    .child(label(text))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.expanded.remove(&nb_id) {
                            this.expanded.insert(nb_id);
                        }
                        cx.notify();
                    })),
            );
        }
    }

    // ---- boards ----
    let mut boards = div().flex().flex_col().gap(px(2.));
    for b in app.store.boards().unwrap_or_default() {
        let bid = b.id;
        let active = view == View::Board(bid);
        if let Some(input) = app.editing(EditTarget::Board(bid)) {
            boards = boards.child(inline_input(input, 0.));
            continue;
        }
        boards = boards.child(
            row(("board", bid as u64), 0., active)
                .child(icon("board", 16., if active { TEXT } else { TEXT_2 }))
                .child(label(b.name.clone()))
                .child(row_action(("board-more", bid as u64), "more").on_click(cx.listener(move |this, _, window, cx| {
                    this.open_menu(MenuKind::Board(bid), window, cx);
                })))
                .when(b.pinned, |d| d.child(pin_mark()))
                .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                    if ev.modifiers().secondary() {
                        this.open_in_new_tab(View::Board(bid), cx);
                    } else {
                        this.show(View::Board(bid), cx);
                    }
                })),
        );
    }

    let add_row = |id: &'static str, text: &'static str| row(id, 0., false).text_color(rgb(MUTED)).child(icon("plus", 15., MUTED)).child(label(text));

    let scroll = div()
        .id("sidebar-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .child(
            section("sec-notebooks", t.notebooks, app.notebooks_open)
                .child(row_action("nb-collapse-all", "collapse").visible().tooltip(tip(t.collapse_all)).on_click(cx.listener(|this, _, _, cx| {
                    for nb in this.store.notebooks().unwrap_or_default() {
                        let _ = this.store.set_notebook_collapsed(nb.id, true);
                    }
                    this.expanded.clear();
                    cx.notify();
                })))
                .child(row_action("nb-new", "plus").visible().on_click(cx.listener(|this, _, _, cx| this.new_notebook(cx))))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.notebooks_open = !this.notebooks_open;
                    cx.notify();
                })),
        )
        .when(app.notebooks_open, |d| {
            d.child(tree).child(add_row("add-notebook", t.add_notebook).on_click(cx.listener(|this, _, _, cx| this.new_notebook(cx))))
        })
        .child(
            section("sec-boards", t.boards, app.boards_open)
                .child(row_action("board-collapse", "collapse").visible().on_click(cx.listener(|this, _, _, cx| {
                    this.boards_open = !this.boards_open;
                    cx.notify();
                })))
                .child(row_action("board-new", "plus").visible().on_click(cx.listener(|this, _, _, cx| this.new_board(cx))))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.boards_open = !this.boards_open;
                    cx.notify();
                })),
        )
        .when(app.boards_open, |d| {
            d.child(boards).child(add_row("add-board", t.add_board).on_click(cx.listener(|this, _, _, cx| this.new_board(cx))))
        });

    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(250.))
        .h_full()
        .px(px(10.))
        .pt(px(12.))
        .pb(px(10.))
        .bg(rgb(BG))
        .border_r_1()
        .border_color(rgb(BORDER))
        .child(
            row("new-page", 0., false)
                .text_color(rgb(TEXT))
                .child(icon("pencil", 15., TEXT))
                .child(label(t.new_page))
                .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(if mac { "⌘ N" } else { "Ctrl N" }))
                .on_click(cx.listener(|this, _, _, cx| this.new_page_in(None, None, cx))),
        )
        .child(div().h(px(10.)))
        .child(
            row("today", 0., view == View::Today)
                .child(icon("sun", 16., TEXT_2))
                .child(label(t.today))
                .when(today > 0, |d| d.child(badge(today, true)))
                .on_click(cx.listener(|this, _, _, cx| this.show(View::Today, cx))),
        )
        .child(
            row("overdue", 0., view == View::Overdue)
                .child(icon("clock", 16., TEXT_2))
                .child(label(t.overdue))
                .when(overdue > 0, |d| d.child(badge(overdue, false)))
                .on_click(cx.listener(|this, _, _, cx| this.show(View::Overdue, cx))),
        )
        .child(scroll)
        .child(
            row("trash", 0., view == View::Trash)
                .child(icon("trash", 16., TEXT_2))
                .child(label(t.trash))
                .on_click(cx.listener(|this, _, _, cx| this.show(View::Trash, cx))),
        )
        .child(
            row("settings", 0., view == View::Settings)
                .child(icon("settings", 16., TEXT_2))
                .child(label(t.settings))
                .on_click(cx.listener(|this, _, _, cx| this.show(View::Settings, cx))),
        )
}

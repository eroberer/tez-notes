//! Page view: formatting toolbar, breadcrumb, title (editable in place), the
//! block editor, linked cards, attachments and the backlinks panel.

use gpui::{canvas, div, prelude::*, px, svg, Context, CursorStyle, HighlightStyle, MouseButton, MouseDownEvent, SharedString, StyledText, Window};
use tez_core::time::now_ms;
use tez_core::Id;
use tez_text::parse_wiki_links;

use crate::app::{MenuKind, TezApp, View};
use crate::i18n::fmt;
use crate::theme::*;
use crate::ui::editor::Format;
use crate::ui::widgets::{icon, icon_button, tip};

fn tool(id: &'static str, label: &'static str, tooltip: &'static str, f: Format, cx: &mut Context<TezApp>) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(32.))
        .min_w(px(32.))
        .px(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_size(px(15.))
        .text_color(rgb(TEXT_2))
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.bg(rgb(SELECTED)).text_color(rgb(TEXT)))
        .child(label)
        .tooltip(tip(tooltip))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            // Keep the editor's selection: don't let the click move focus.
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            if let Some(e) = this.editor.clone() {
                e.update(cx, |e, cx| {
                    e.format(f, cx);
                    e.focus_editor(window);
                });
            }
        }))
}

fn tool_icon(id: &'static str, name: &'static str, tooltip: &'static str, f: Format, cx: &mut Context<TezApp>) -> impl IntoElement {
    icon_button(id, name, 16.)
        .size(px(32.))
        .tooltip(tip(tooltip))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            if let Some(e) = this.editor.clone() {
                e.update(cx, |e, cx| {
                    e.format(f, cx);
                    e.focus_editor(window);
                });
            }
        }))
}

/// Text with `[[links]]` (brackets included) in the accent color.
pub fn linked_text(text: &str) -> StyledText {
    let accent = HighlightStyle { color: Some(rgb(ACCENT_TEXT).into()), ..Default::default() };
    let ranges: Vec<_> = parse_wiki_links(text).into_iter().map(|l| (l.range, accent)).collect();
    StyledText::new(SharedString::from(text.to_string())).with_highlights(ranges)
}

pub fn render(app: &TezApp, id: Id, window: &mut Window, cx: &mut Context<TezApp>) -> impl IntoElement {
    let _ = window;
    let t = app.t();
    let Ok(page) = app.store.page(id) else {
        return div().flex_1().into_any_element();
    };
    let backlinks = app.store.backlinks(id).unwrap_or_default();
    let attachments = app.store.attachments(id).unwrap_or_default();
    let cards = app.store.cards_for_page(id).unwrap_or_default();
    let notebook = app.store.notebooks().ok().and_then(|v| v.into_iter().find(|n| n.id == page.notebook_id)).map(|n| n.name).unwrap_or_default();
    let now = now_ms();

    let body = match &app.editor {
        Some(editor) => editor.clone().into_any_element(),
        None => div().into_any_element(),
    };
    let scroll = app.editor.as_ref().map(|e| e.read(cx).scroll_handle().clone());
    let menu_open = matches!(app.menu.as_ref().map(|m| m.kind), Some(MenuKind::Page(p)) if p == id);

    // ---- toolbar ----
    let toolbar = div()
        .flex_none()
        .h(px(52.))
        .px(px(40.))
        .flex()
        .items_center()
        .gap_1()
        .border_b_1()
        .border_color(rgb(BORDER))
        .child(tool("tb-bold", "B", t.bold, Format::Bold, cx).font_weight(gpui::FontWeight::BOLD))
        .child(tool("tb-italic", "I", t.italic, Format::Italic, cx).italic())
        .child(tool("tb-underline", "U", t.underline, Format::Underline, cx).underline())
        .child(div().w(px(1.)).h(px(20.)).mx_2().bg(rgb(BORDER)))
        .child(tool("tb-h1", "H1", t.heading1, Format::Heading1, cx))
        .child(tool("tb-h2", "H2", t.heading2, Format::Heading2, cx))
        .child(tool_icon("tb-todo", "check", t.todo, Format::Todo, cx))
        .child(tool_icon("tb-link", "page-link", t.page_link, Format::Link, cx))
        .child(tool_icon("tb-code", "code", t.code_block, Format::CodeBlock, cx))
        .child(
            icon_button("tb-image", "image", 16.)
                .size(px(32.))
                .tooltip(tip(t.insert_image))
                .on_click(cx.listener(move |this, _, _, cx| this.pick_images(id, cx))),
        )
        .child(div().flex_1())
        .child(
            div()
                .id("tb-attach")
                .h(px(34.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(BORDER))
                .text_color(rgb(TEXT))
                .cursor(CursorStyle::PointingHand)
                .hover(|s| s.bg(rgb(SELECTED)))
                .child(icon("paperclip", 15., TEXT))
                .child(attachments.len().to_string())
                .tooltip(tip(t.add_attachment))
                .on_click(cx.listener(move |this, _, _, cx| this.pick_attachments(id, cx))),
        )
        .child(
            div()
                .id("tb-backlinks")
                .h(px(34.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(8.))
                .text_color(rgb(if app.show_backlinks { TEXT } else { TEXT_2 }))
                .cursor(CursorStyle::PointingHand)
                .hover(|s| s.bg(rgb(SELECTED)))
                .child(icon("page-link", 15., if app.show_backlinks { TEXT } else { TEXT_2 }))
                .child(backlinks.len().to_string())
                .tooltip(tip(t.linked_here))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_backlinks = !this.show_backlinks;
                    cx.notify();
                })),
        )
        .child(
            icon_button("tb-more", "more", 18.)
                .size(px(34.))
                .rounded(px(8.))
                .when(menu_open, |d| d.bg(rgb(SELECTED)).text_color(rgb(TEXT)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.menu.is_some() {
                        this.close_menu(cx);
                    } else {
                        this.open_menu(MenuKind::Page(id), window, cx);
                    }
                })),
        );

    // ---- linked cards ----
    let linked = cards.into_iter().filter_map(|c| {
        let place = app.store.card_place(c.id).ok()?;
        let card_id = c.id;
        let mut parts = vec![place.column_name.clone()];
        if let Some(at) = c.alarm_at {
            parts.push(fmt::alarm_short(t, at, now));
        }
        Some(
            div()
                .id(("linked-card", card_id as u64))
                .flex()
                .items_center()
                .gap(px(10.))
                .px_4()
                .py(px(10.))
                .rounded(px(8.))
                .bg(rgb(TINT))
                .text_size(px(14.5))
                .cursor(CursorStyle::PointingHand)
                .child(icon("board", 16., ACCENT_TEXT))
                .child(div().text_color(rgb(TEXT)).child(format!("{}:", t.linked_card)))
                .child(div().text_color(rgb(ACCENT_TEXT)).underline().child(SharedString::from(c.title.clone())))
                .child(div().text_color(rgb(TEXT)).child(format!("· {}", parts.join(" · "))))
                .on_click(cx.listener(move |this, _, window, cx| this.open_card(card_id, window, cx))),
        )
    });

    // ---- attachments ----
    let tiles = attachments.into_iter().map(|a| {
        let ext = std::path::Path::new(&a.file_name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let stored = a.stored_name.clone();
        let aid = a.id;
        div()
            .id(("att", aid as u64))
            .group("att")
            .relative()
            .w(px(240.))
            .flex_none()
            .p(px(10.))
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(BG))
            .cursor(CursorStyle::PointingHand)
            .hover(|s| s.border_color(rgb(MUTED)))
            .child(
                div()
                    .flex_none()
                    .size(px(36.))
                    .rounded(px(5.))
                    .bg(rgb(file_badge_color(&ext)))
                    .flex()
                    .items_end()
                    .justify_center()
                    .pb(px(3.))
                    .text_size(px(9.5))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(0xFFFFFF))
                    .child(SharedString::from(ext.to_uppercase().chars().take(4).collect::<String>())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().text_size(px(14.)).child(SharedString::from(a.file_name.clone())))
                    .child(div().truncate().text_size(px(12.)).text_color(rgb(MUTED)).child(format!(
                        "{} · {}",
                        fmt::size(t, a.size),
                        t.click_to_open
                    ))),
            )
            .child(
                div()
                    .id(("att-x", aid as u64))
                    .absolute()
                    .top(px(4.))
                    .right(px(4.))
                    .size(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .invisible()
                    .group_hover("att", |s| s.visible())
                    .text_color(rgb(MUTED))
                    .hover(|s| s.bg(rgb(SELECTED)).text_color(rgb(TEXT)))
                    .child(svg().path("icons/x.svg").size(px(11.)).text_color(rgb(TEXT_2)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_attachment(aid, cx))),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.open_attachment(&stored, cx)))
    });
    let tiles: Vec<_> = tiles.collect();
    let has_tiles = !tiles.is_empty();

    let breadcrumb = format!("{} / {} · {}", notebook, page.title, fmt::day_month_long(t, page.updated_at));

    // Linked cards and attachments keep their clicks; the rest of the page
    // sends them to the text.
    let extras_bounds = app.page_extras_bounds.clone();
    let extras = div()
        .relative()
        .flex()
        .flex_col()
        .gap_4()
        .child({
            let cell = extras_bounds.clone();
            cell.set(None);
            canvas(move |b, _, _| cell.set(Some(b)), |_, _, _, _| {}).absolute().top_0().left_0().size_full()
        });
    let content = div()
        .w_full()
        .max_w(px(760.))
        .flex()
        .flex_col()
        .gap_4()
        .child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(breadcrumb))
        .children(app.page_title.clone().map(|ti| div().w_full().child(ti)))
        .child(body)
        .child(extras.children(linked).when(has_tiles, |d| {
            d.child(div().h(px(1.)).bg(rgb(BORDER)).mt_2())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(13.5))
                        .text_color(rgb(MUTED))
                        .child(icon("paperclip", 15., MUTED))
                        .child(format!("{} · {}", t.attachments, tiles.len())),
                )
                .child(div().flex().flex_wrap().gap_3().children(tiles))
        }));

    let main = div().flex_1().min_w_0().flex().flex_col().child(toolbar).child(
        div()
            .id("page-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .when_some(scroll, |d, h| d.track_scroll(&h))
            .px(px(56.))
            .pt(px(24.))
            .pb(px(80.))
            // Clicks on the empty page around the content go to the text.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    if extras_bounds.get().is_some_and(|b| b.contains(&ev.position)) {
                        return;
                    }
                    if let Some(e) = this.editor.clone() {
                        e.update(cx, |e, cx| e.click_blank(ev.position, window, cx));
                    }
                }),
            )
            .child(content),
    );

    let side = div()
        .id("backlinks")
        .w(px(300.))
        .flex_none()
        .h_full()
        .px_4()
        .py(px(16.))
        .flex()
        .flex_col()
        .gap_3()
        .border_l_1()
        .border_color(rgb(BORDER))
        .overflow_y_scroll()
        .child(div().flex().items_center().gap_2().text_size(px(13.5)).text_color(rgb(MUTED)).child(icon("page-link", 14., MUTED)).child(format!(
            "{} · {}",
            t.linked_here,
            backlinks.len()
        )))
        .when(backlinks.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(t.no_backlinks)))
        .children(backlinks.into_iter().map(|b| {
            let src = b.source_page_id;
            div()
                .id(("bl", src as u64))
                .p_3()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(BORDER))
                .bg(rgb(RAISED))
                .cursor(CursorStyle::PointingHand)
                .hover(|s| s.border_color(rgb(MUTED)))
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_size(px(14.5)).font_weight(gpui::FontWeight::MEDIUM).child(SharedString::from(b.source_title)))
                .child(div().text_size(px(13.5)).line_height(px(21.)).text_color(rgb(TEXT_2)).child(linked_text(&b.context)))
                .on_click(cx.listener(move |this, _, _, cx| this.show(View::Page(src), cx)))
        }));

    div().flex_1().flex().min_w_0().bg(rgb(SURFACE)).child(main).when(app.show_backlinks, |d| d.child(side)).into_any_element()
}

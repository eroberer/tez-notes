//! Title bar: logo, tabs, "search everywhere" box and (on Windows) the
//! window buttons. The empty part drags the window.

use gpui::{div, prelude::*, px, Context, CursorStyle, MouseButton, SharedString, Window, WindowControlArea};

use crate::app::{TezApp, View};
use crate::theme::*;
use crate::ui::widgets::{icon, kbd};

pub const HEIGHT: f32 = 42.;

/// Icon and title of what a tab shows.
pub fn view_label(app: &TezApp, view: View) -> (&'static str, String) {
    let t = app.t();
    match view {
        View::Page(id) => ("file", app.store.page(id).map(|p| p.title).unwrap_or_default()),
        View::Board(id) => ("board", app.store.boards().unwrap_or_default().into_iter().find(|b| b.id == id).map(|b| b.name).unwrap_or_default()),
        View::Today => ("sun", t.today.to_string()),
        View::Overdue => ("clock", t.overdue.to_string()),
        View::Trash => ("trash", t.trash.to_string()),
        View::Settings => ("settings", t.settings.to_string()),
        View::Empty => ("search", t.new_tab.to_string()),
    }
}

fn drag_area(d: gpui::Div) -> gpui::Div {
    let d = d.window_control_area(WindowControlArea::Drag);
    if cfg!(target_os = "macos") {
        d.on_mouse_down(MouseButton::Left, |ev, window, _| {
            if ev.click_count == 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
    } else {
        d
    }
}

pub fn render(app: &TezApp, _window: &mut Window, cx: &mut Context<TezApp>) -> impl IntoElement {
    let t = app.t();
    let mac = cfg!(target_os = "macos");

    let tabs = app.tabs.iter().enumerate().map(|(ix, view)| {
        let active = ix == app.active;
        let (icon_name, title) = view_label(app, *view);
        div()
            .id(("tab", ix))
            .group("tab")
            .flex_none()
            .max_w(px(240.))
            .h(px(34.))
            .mt(px(8.))
            .pl_3()
            .pr(px(6.))
            .flex()
            .items_center()
            .gap_2()
            .rounded_t(px(8.))
            .cursor(CursorStyle::PointingHand)
            .when(active, |d| d.bg(rgb(BG)).border_1().border_b_0().border_color(rgb(BORDER)).text_color(rgb(TEXT)))
            .when(!active, |d| d.text_color(rgb(TEXT_2)).hover(|s| s.text_color(rgb(TEXT))))
            .child(icon(icon_name, 14., if active { TEXT } else { TEXT_2 }))
            .child(div().flex_1().min_w_0().truncate().text_size(px(13.5)).child(SharedString::from(title)))
            .child(
                div()
                    .id(("tab-close", ix))
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .text_color(rgb(MUTED))
                    .hover(|s| s.bg(rgb(SELECTED)).text_color(rgb(TEXT)))
                    .child(gpui::svg().path("icons/x.svg").size(px(12.)).text_color(rgb(TEXT_2)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| this.close_tab(ix, cx))),
            )
            .on_mouse_down(MouseButton::Middle, cx.listener(move |this, _, _, cx| this.close_tab(ix, cx)))
            .on_click(cx.listener(move |this, _, _, cx| this.activate_tab(ix, cx)))
    });

    let search = div()
        .id("search-box")
        .flex_none()
        .w(px(300.))
        .h(px(30.))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(BG))
        .text_color(rgb(MUTED))
        .text_size(px(13.))
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.border_color(rgb(MUTED)))
        .child(icon("search", 14., MUTED))
        .child(div().flex_1().child(t.search_everywhere))
        .child(kbd(if mac { "⌘ P" } else { "Ctrl P" }))
        .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx)));

    let win_button = |id: &'static str, name: &'static str, area: WindowControlArea, close: bool| {
        div()
            .id(id)
            .w(px(44.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(TEXT_2))
            .when(close, |d| d.hover(|s| s.bg(gpui::rgb(0xE81123)).text_color(rgb(TEXT))))
            .when(!close, |d| d.hover(|s| s.bg(rgb(SELECTED))))
            .window_control_area(area)
            .child(gpui::svg().path(format!("icons/{name}.svg")).size(px(14.)).text_color(rgb(TEXT_2)))
            .on_click(move |_, window, cx| match area {
                WindowControlArea::Min => window.minimize_window(),
                WindowControlArea::Max => window.zoom_window(),
                WindowControlArea::Close => {
                    window.remove_window();
                    let _ = cx;
                }
                _ => {}
            })
    };

    div()
        .flex_none()
        .h(px(HEIGHT))
        .w_full()
        .flex()
        .items_center()
        .bg(rgb(TITLEBAR))
        .border_b_1()
        .border_color(rgb(BORDER))
        // macOS draws its traffic lights here.
        .child(drag_area(div().h_full().w(px(if mac { 78. } else { 10. }))))
        .child(
            drag_area(div().h_full().flex().items_center().pr_2()).child(
                div()
                    .size(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(SURFACE))
                    .font_family(LOGO_FONT)
                    .text_size(px(17.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .italic()
                    .child(div().flex().mt(px(-2.)).child("t").child(div().text_color(rgb(ACCENT)).child("."))),
            ),
        )
        .child(div().h_full().flex().items_end().gap_1().min_w_0().flex_shrink().overflow_hidden().children(tabs))
        .child(
            div()
                .id("new-tab")
                .flex_none()
                .ml_1()
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .text_color(rgb(TEXT_2))
                .cursor(CursorStyle::PointingHand)
                .hover(|s| s.bg(rgb(SELECTED)).text_color(rgb(TEXT)))
                .child(gpui::svg().path("icons/plus.svg").size(px(16.)).text_color(rgb(TEXT_2)))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_in_new_tab(View::Empty, cx);
                    this.open_palette(window, cx);
                })),
        )
        .child(drag_area(div().flex_1().h_full()))
        .child(search)
        .child(drag_area(div().w(px(if mac { 12. } else { 16. })).h_full()))
        .when(!mac, |d| {
            d.child(win_button("win-min", "minus", WindowControlArea::Min, false))
                .child(win_button("win-max", "square", WindowControlArea::Max, false))
                .child(win_button("win-close", "x", WindowControlArea::Close, true))
        })
}

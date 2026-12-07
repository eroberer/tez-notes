//! Small building blocks shared by the screens: icons, buttons, menus,
//! dialogs.

use gpui::{div, prelude::*, px, svg, AppContext, CursorStyle, Div, ElementId, SharedString, Stateful, Svg};

use crate::theme::*;

/// An icon from `assets.rs`, tinted with `color`.
pub fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg().path(format!("icons/{name}.svg")).size(px(size)).flex_none().text_color(rgb(color))
}

/// A square icon button (toolbar, row actions).
pub fn icon_button(id: impl Into<ElementId>, name: &'static str, size: f32) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(size + 12.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .cursor(CursorStyle::PointingHand)
        .text_color(rgb(TEXT_2))
        .hover(|s| s.bg(rgb(SELECTED)).text_color(rgb(TEXT)))
        .child(svg().path(format!("icons/{name}.svg")).size(px(size)).flex_none().text_color(rgb(TEXT_2)))
}

/// Bordered button with an optional icon.
pub fn button(id: impl Into<ElementId>, icon_name: Option<&'static str>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(34.))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(SURFACE))
        .text_color(rgb(TEXT))
        .text_size(px(13.5))
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.bg(rgb(SELECTED)))
        .when_some(icon_name, |d, n| d.child(svg().path(format!("icons/{n}.svg")).size(px(15.)).flex_none().text_color(rgb(TEXT_2))))
        .child(label.into())
}

/// Light-on-dark primary button.
pub fn primary_button(id: impl Into<ElementId>, icon_name: Option<&'static str>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(34.))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(8.))
        .bg(rgb(PRIMARY_BG))
        .text_color(rgb(PRIMARY_TEXT))
        .text_size(px(13.5))
        .font_weight(gpui::FontWeight::MEDIUM)
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.opacity(0.9))
        .when_some(icon_name, |d, n| d.child(svg().path(format!("icons/{n}.svg")).size(px(15.)).flex_none().text_color(rgb(PRIMARY_TEXT))))
        .child(label.into())
}

/// A small key hint ("Ctrl P", "Esc").
pub fn kbd(label: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(BORDER))
        .text_size(px(11.5))
        .text_color(rgb(MUTED))
        .child(label.into())
}

/// The box of a popup menu.
pub fn menu_panel() -> Div {
    div()
        .min_w(px(220.))
        .p(px(6.))
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(RAISED))
        .shadow_lg()
        .flex()
        .flex_col()
        .text_size(px(13.5))
}

/// One row of a popup menu.
pub fn menu_item(id: impl Into<ElementId>, icon_name: Option<&'static str>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(32.))
        .px_2()
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(6.))
        .text_color(rgb(TEXT))
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.bg(rgb(SELECTED)))
        .child(match icon_name {
            Some(n) => svg().path(format!("icons/{n}.svg")).size(px(15.)).flex_none().text_color(rgb(TEXT_2)).into_any_element(),
            None => div().w(px(15.)).flex_none().into_any_element(),
        })
        .child(div().flex_1().child(label.into()))
}

pub fn menu_separator() -> Div {
    div().h(px(1.)).my(px(5.)).mx_1().bg(rgb(BORDER))
}

/// Full-window dimmed backdrop for dialogs. Clicking it calls `on_close`.
pub fn scrim(id: impl Into<ElementId>) -> Stateful<Div> {
    div().id(id).absolute().top_0().left_0().size_full().bg(rgba(SCRIM)).occlude()
}

/// The box of a dialog.
pub fn dialog_panel(width: f32) -> Div {
    div()
        .w(px(width))
        .max_w_full()
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(SURFACE))
        .shadow_lg()
        .flex()
        .flex_col()
        .overflow_hidden()
}

/// Section caption ("Kısa açıklama", "Ekler · 3").
pub fn caption(label: impl Into<SharedString>) -> Div {
    div().text_size(px(13.)).text_color(rgb(MUTED)).child(label.into())
}

/// A count badge in the sidebar: strong (orange) or soft.
pub fn badge(n: usize, strong: bool) -> Div {
    div()
        .flex_none()
        .min_w(px(20.))
        .h(px(18.))
        .px(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .text_size(px(11.5))
        .font_weight(gpui::FontWeight::MEDIUM)
        .when(strong, |d| d.bg(rgb(ACCENT)).text_color(rgb(BG)))
        .when(!strong, |d| d.bg(rgb(TINT)).text_color(rgb(ACCENT_TEXT)))
        .child(n.to_string())
}

/// Tooltip view for `.tooltip(tip("..."))`.
pub struct Tip(SharedString);

impl gpui::Render for Tip {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(RAISED))
            .text_size(px(12.))
            .text_color(rgb(TEXT))
            .child(self.0.clone())
    }
}

pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut gpui::Window, &mut gpui::App) -> gpui::AnyView + 'static {
    let mut text: SharedString = text.into();
    // Labels name shortcuts the Windows way; macOS shows ⌘.
    if cfg!(target_os = "macos") && text.contains("Ctrl ") {
        text = text.replace("Ctrl ", "⌘").into();
    }
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

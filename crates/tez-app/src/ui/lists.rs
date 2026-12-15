//! Screens that are lists: Today / Overdue, Trash, Settings.

use gpui::{div, prelude::*, px, AnyElement, Context, CursorStyle, Div, SharedString};
use tez_core::seed::Lang;
use tez_core::time::{local_day_bounds, now_ms};
use tez_core::{Card, TrashKind};

use crate::app::{Confirm, Location, TezApp};
use crate::i18n::{fmt, Labels};
use crate::theme::*;
use crate::ui::board::alarm_chip;
use crate::ui::widgets::{button, caption, icon, icon_button, tip};

fn screen(title: &str, icon_name: &'static str) -> Div {
    div().flex_1().min_w_0().flex().flex_col().bg(rgb(SURFACE)).child(
        div()
            .flex_none()
            .px(px(40.))
            .pt(px(28.))
            .pb(px(16.))
            .flex()
            .items_center()
            .gap_3()
            .child(icon(icon_name, 22., TEXT_2))
            .child(div().text_size(px(28.)).font_weight(gpui::FontWeight::BOLD).child(SharedString::from(title.to_string()))),
    )
}

fn body() -> gpui::Stateful<Div> {
    div().id("list-scroll").flex_1().min_h_0().overflow_y_scroll().px(px(40.)).pb_8().flex().flex_col().gap_2()
}

fn empty_note(text: &'static str) -> Div {
    div().py_6().text_color(rgb(MUTED)).child(text)
}

fn small_action(id: impl Into<gpui::ElementId>, label: &'static str, danger: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(28.))
        .px_3()
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(BORDER))
        .text_size(px(13.))
        .text_color(rgb(if danger { ACCENT_TEXT } else { TEXT }))
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.bg(rgb(SELECTED)))
        .child(label)
}

fn card_row(app: &TezApp, c: &Card, now: i64, cx: &mut Context<TezApp>) -> AnyElement {
    let t = app.t();
    let id = c.id;
    let place = app.store.card_place(id).ok();
    let sub = place.map(|p| format!("{} · {}", p.board_name, p.column_name)).unwrap_or_default();
    div()
        .id(("list-card", id as u64))
        .max_w(px(760.))
        .px_4()
        .py_3()
        .flex()
        .items_center()
        .gap_3()
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(RAISED))
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.border_color(rgb(MUTED)))
        .child(icon("board", 16., TEXT_2))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().truncate().text_size(px(15.)).child(SharedString::from(c.title.clone())))
                .child(div().truncate().text_size(px(13.)).text_color(rgb(MUTED)).child(sub)),
        )
        .children(alarm_chip(t, c, now))
        .child(
            small_action(("ack", id as u64), t.done_ack, false)
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, _, cx| this.ack_alarm(id, cx))),
        )
        .on_click(cx.listener(move |this, _, window, cx| this.open_card(id, window, cx)))
        .into_any_element()
}

/// Today (alarms during the local day, including passed ones) or Overdue.
pub fn render_today(app: &TezApp, overdue: bool, cx: &mut Context<TezApp>) -> impl IntoElement {
    let t = app.t();
    let now = now_ms();
    let cards = if overdue {
        app.store.due_alarms(now).unwrap_or_default()
    } else {
        let (start, end) = local_day_bounds(now);
        app.store.alarms_between(start, end).unwrap_or_default()
    };
    let rows: Vec<AnyElement> = cards.iter().map(|c| card_row(app, c, now, cx)).collect();
    let (title, icon_name, empty) = if overdue { (t.overdue, "clock", t.nothing_overdue) } else { (t.today, "sun", t.nothing_today) };
    screen(title, icon_name).child(
        body()
            .when(!overdue, |d| d.child(caption(fmt::day_month_long(t, now)).mb_2()))
            .when(rows.is_empty(), |d| d.child(empty_note(empty)))
            .children(rows),
    )
}

pub fn render_trash(app: &TezApp, cx: &mut Context<TezApp>) -> impl IntoElement {
    let t = app.t();
    let items = app.store.trash().unwrap_or_default();
    let has_items = !items.is_empty();
    let rows = items.into_iter().map(|it| {
        let (kind, id) = (it.kind, it.id);
        let icon_name = match kind {
            TrashKind::Notebook => "notebook",
            TrashKind::Page => "file",
            TrashKind::Board => "board",
        };
        let mut sub = fmt::date_time(t, it.deleted_at);
        if !it.parent.is_empty() {
            sub = format!("{} · {sub}", it.parent);
        }
        div()
            .id(SharedString::from(format!("trash-{kind:?}-{id}")))
            .max_w(px(760.))
            .px_4()
            .py_3()
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(RAISED))
            .child(icon(icon_name, 16., TEXT_2))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().text_size(px(15.)).child(SharedString::from(it.title.clone())))
                    .child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(sub)),
            )
            .child(small_action(SharedString::from(format!("restore-{kind:?}-{id}")), t.restore, false).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.run(cx, |s| s.restore(kind, id));
                },
            )))
            .child(small_action(SharedString::from(format!("purge-{kind:?}-{id}")), t.delete_forever, true).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.run(cx, |s| s.delete_forever(kind, id));
                },
            )))
    });
    screen(t.trash, "trash").child(
        body()
            .child(div().max_w(px(760.)).flex().items_center().justify_between().mb_2().child(caption(t.trash_note)).when(has_items, |d| {
                d.child(small_action("empty-trash", t.empty_trash, true).on_click(cx.listener(|this, _, _, cx| {
                    this.confirm = Some(Confirm::EmptyTrash);
                    cx.notify();
                })))
            }))
            .when(!has_items, |d| d.child(empty_note(t.trash_empty)))
            .children(rows),
    )
}

fn setting_row(label: &'static str, content: impl IntoElement) -> Div {
    div()
        .max_w(px(760.))
        .py_4()
        .flex()
        .items_start()
        .gap_4()
        .border_b_1()
        .border_color(rgb(BORDER))
        .child(div().w(px(180.)).flex_none().pt(px(7.)).text_color(rgb(TEXT_2)).child(label))
        .child(div().flex_1().min_w_0().flex().flex_col().items_start().gap_2().child(content))
}

pub fn segment(id: &'static str, label: &'static str, on: bool, enabled: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .h(px(32.))
        .px_4()
        .flex()
        .items_center()
        .rounded(px(7.))
        .text_size(px(13.5))
        .when(on, |d| d.bg(rgb(SELECTED)).text_color(rgb(TEXT)))
        .when(!on && enabled, |d| d.text_color(rgb(TEXT_2)).cursor(CursorStyle::PointingHand).hover(|s| s.text_color(rgb(TEXT))))
        .when(!enabled, |d| d.text_color(rgb(MARKER)))
        .child(label)
}

pub fn render_settings(app: &TezApp, cx: &mut Context<TezApp>) -> impl IntoElement {
    let t = app.t();
    let synced = app.dirs.db_in_synced_folder();
    let tr = app.lang == Lang::Tr;
    let light = crate::theme::is_light();
    let group = |children: Vec<AnyElement>| div().flex().p(px(3.)).gap_1().rounded(px(9.)).border_1().border_color(rgb(BORDER)).children(children);

    screen(t.settings, "settings").child(
        body()
            .child(setting_row(
                t.language,
                group(vec![
                    segment("lang-tr", "Türkçe", tr, true).on_click(cx.listener(|this, _, _, cx| this.set_lang(Lang::Tr, cx))).into_any_element(),
                    segment("lang-en", "English", !tr, true).on_click(cx.listener(|this, _, _, cx| this.set_lang(Lang::En, cx))).into_any_element(),
                ]),
            ))
            .child(setting_row(
                t.theme,
                group(vec![
                    segment("theme-dark", t.dark, !light, true).on_click(cx.listener(|this, _, window, cx| this.set_theme(false, window, cx))).into_any_element(),
                    segment("theme-light", t.light, light, true).on_click(cx.listener(|this, _, window, cx| this.set_theme(true, window, cx))).into_any_element(),
                ]),
            ))
            .child(setting_row(
                t.locations,
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(location_row(t, t.database, &app.dirs.db_file, Location::Database, cx))
                    .when(synced, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_size(px(13.))
                                .text_color(rgb(ACCENT_TEXT))
                                .child(icon("alert", 14., ACCENT_TEXT))
                                .child(t.synced_warning),
                        )
                    })
                    .child(location_row(t, t.attachments_folder, &app.dirs.attachments, Location::Attachments, cx))
                    .child(location_row(t, t.backup_folder, &app.dirs.backups, Location::Backups, cx)),
            ))
            .child(setting_row(
                t.backups,
                div().w_full().flex().flex_col().gap_3().child(caption(t.backups_note)).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(button("backup-now", Some("archive"), t.backup_now).on_click(cx.listener(|this, _, _, cx| this.backup_now(cx))))
                        .child(
                            button("export-all", Some("download"), t.export_all).on_click(cx.listener(|this, _, _, cx| this.export_everything(cx))),
                        )
                        .child(button("restore", Some("upload"), t.restore_backup).on_click(cx.listener(|this, _, _, cx| this.restore_backup(cx)))),
                ),
            ))
            .child(setting_row(
                t.about,
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().text_size(px(13.5)).child(format!("Tez {}", env!("CARGO_PKG_VERSION"))))
                            // Opens the project page in the browser; Tez itself stays offline.
                            .child(button("about-github", Some("globe"), "GitHub").on_click(|_, _, cx| cx.open_url(env!("CARGO_PKG_REPOSITORY"))))
                            .child(button("about-license", Some("file"), t.license).on_click(cx.listener(|this, _, _, cx| this.open_license(cx)))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(px(13.))
                            .text_color(rgb(TEXT_2))
                            .child("Designed and built by Fatih Şimşek · Feedback:")
                            .child(
                                div()
                                    .id("about-mail")
                                    .cursor(CursorStyle::PointingHand)
                                    .text_color(rgb(ACCENT_TEXT))
                                    .hover(|s| s.underline())
                                    .child(FEEDBACK_EMAIL)
                                    .on_click(|_, _, cx| cx.open_url(&format!("mailto:{FEEDBACK_EMAIL}?subject=Tez%20feedback"))),
                            ),
                    ),
            )),
    )
}

const FEEDBACK_EMAIL: &str = "efatih0@gmail.com";

/// One movable folder: name, path, "open" and "change".
fn location_row(t: &'static Labels, label: &'static str, path: &std::path::Path, which: Location, cx: &mut Context<TezApp>) -> Div {
    let id = match which {
        Location::Database => "db",
        Location::Attachments => "att",
        Location::Backups => "bak",
    };
    let shown = short_path(path);
    let reveal = path.to_path_buf();
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(div().w(px(110.)).flex_none().text_size(px(13.5)).text_color(rgb(TEXT_2)).child(label))
        .child(div().id(SharedString::from(format!("path-{id}"))).flex_1().min_w_0().truncate().text_size(px(13.5)).tooltip(tip(path.display().to_string())).child(SharedString::from(shown)))
        .child(
            icon_button(SharedString::from(format!("open-{id}")), "folder", 15.)
                .tooltip(tip(t.open_folder))
                .on_click(cx.listener(move |_, _, _, cx| cx.reveal_path(&reveal))),
        )
        .child(
            button(SharedString::from(format!("move-{id}")), None, t.change)
                .on_click(cx.listener(move |this, _, _, cx| this.change_location(which, cx))),
        )
}

/// A path that fits one line: home folder as `~`, long middles cut out so
/// the folder names at the end stay visible.
fn short_path(path: &std::path::Path) -> String {
    let mut s = path.display().to_string();
    if let Some(home) = dirs_home() {
        if let Some(rest) = s.strip_prefix(&home) {
            s = format!("~{rest}");
        }
    }
    let chars: Vec<char> = s.chars().collect();
    const MAX: usize = 44;
    if chars.len() <= MAX {
        return s;
    }
    let head: String = chars[..14].iter().collect();
    let tail: String = chars[chars.len() - (MAX - 15)..].iter().collect();
    format!("{head}…{tail}")
}

fn dirs_home() -> Option<String> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|h| h.to_string_lossy().into_owned()).filter(|h| !h.is_empty())
}

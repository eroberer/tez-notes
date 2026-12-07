//! Things drawn over the window: popup menus, the confirm dialog, ringing
//! alarms and the missed-alarms list.

use gpui::{anchored, deferred, div, prelude::*, px, relative, AnyElement, Context, CursorStyle, MouseButton, SharedString};
use tez_core::time::now_ms;
use tez_core::Id;

use crate::app::{Confirm, EditTarget, MenuKind, SubMenu, TezApp, View};
use crate::i18n::fmt;
use crate::theme::*;
use crate::ui::widgets::{button, dialog_panel, icon, menu_item, menu_panel, menu_separator, primary_button, scrim};

impl TezApp {
    fn set_submenu(&mut self, sub: Option<SubMenu>, cx: &mut Context<Self>) {
        if let Some(m) = self.menu.as_mut() {
            if m.sub != sub {
                m.sub = sub;
                cx.notify();
            }
        }
    }

    pub fn forget_notified(&mut self, card: Id) {
        self.ringing.retain(|c| *c != card);
        self.missed.retain(|c| *c != card);
        self.unmark_notified(card);
    }

    fn rename_page_from_menu(&mut self, id: Id, cx: &mut Context<Self>) {
        self.menu = None;
        if self.view() == View::Page(id) {
            if let Some(t) = self.page_title.clone() {
                t.update(cx, |i, cx| i.select_all_text(cx));
                self.focus_later(gpui::Focusable::focus_handle(t.read(cx), cx), cx);
                return;
            }
        }
        let title = self.store.page(id).map(|p| p.title).unwrap_or_default();
        self.start_edit(EditTarget::Page(id), &title, cx);
    }
}

fn danger_item(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(32.))
        .px_2()
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(6.))
        .text_color(rgb(ACCENT_TEXT))
        .cursor(CursorStyle::PointingHand)
        .hover(|s| s.bg(rgb(SELECTED)))
        .child(icon("trash", 15., ACCENT_TEXT))
        .child(label)
}

pub fn render_menu(app: &TezApp, cx: &mut Context<TezApp>) -> Option<AnyElement> {
    let menu = app.menu.as_ref()?;
    let t = app.t();
    let mac = cfg!(target_os = "macos");
    let at = menu.at;
    // Menus opened on the right half open leftwards (so do their submenus).
    let right_side = at.x > px(700.);

    let sub_panel = |content: gpui::Div| {
        let p = menu_panel().min_w(px(200.)).absolute().top(px(-6.)).child(content);
        if right_side {
            p.right(relative(1.)).mr(px(10.))
        } else {
            p.left(relative(1.)).ml(px(10.))
        }
    };

    let panel = match menu.kind {
        MenuKind::Page(id) => {
            let pinned = app.store.page(id).map(|p| p.pinned).unwrap_or(false);
            let current_nb = app.store.page(id).map(|p| p.notebook_id).unwrap_or(0);
            let export_open = menu.sub == Some(SubMenu::Export);
            let move_open = menu.sub == Some(SubMenu::MoveTo);
            let notebooks: Vec<_> = app.store.notebooks().unwrap_or_default().into_iter().filter(|n| n.id != current_nb).collect();
            let has_targets = !notebooks.is_empty();
            menu_panel()
                .child(
                    menu_item("m-pin", Some("pin"), if pinned { t.unpin } else { t.pin })
                        .on_hover(cx.listener(|this, h: &bool, _, cx| {
                            if *h {
                                this.set_submenu(None, cx)
                            }
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_page_pin(id, cx))),
                )
                .child(
                    menu_item("m-rename", Some("pencil"), t.rename)
                        .on_hover(cx.listener(|this, h: &bool, _, cx| {
                            if *h {
                                this.set_submenu(None, cx)
                            }
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| this.rename_page_from_menu(id, cx))),
                )
                .when(has_targets, |d| {
                    d.child(
                        menu_item("m-move", Some("folder"), t.move_to_notebook)
                            .relative()
                            .when(move_open, |d| d.bg(rgb(SELECTED)))
                            .child(icon("chevron-right", 13., MUTED))
                            .on_hover(cx.listener(|this, h: &bool, _, cx| {
                                if *h {
                                    this.set_submenu(Some(SubMenu::MoveTo), cx)
                                }
                            }))
                            .when(move_open, |d| {
                                d.child(sub_panel(div().flex().flex_col().children(notebooks.into_iter().map(|nb| {
                                    let nb_id = nb.id;
                                    menu_item(("m-move-to", nb_id as u64), Some("notebook"), nb.name.clone())
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                        .on_click(cx.listener(move |this, _, _, cx| this.move_page(id, nb_id, cx)))
                                }))))
                            }),
                    )
                })
                .child(
                    menu_item("m-dup", Some("copy"), t.duplicate)
                        .on_hover(cx.listener(|this, h: &bool, _, cx| {
                            if *h {
                                this.set_submenu(None, cx)
                            }
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| this.duplicate_page(id, cx))),
                )
                .child(menu_separator())
                .child(
                    menu_item("m-export", Some("arrow-right"), t.export)
                        .relative()
                        .when(export_open, |d| d.bg(rgb(SELECTED)))
                        .child(icon("chevron-right", 13., MUTED))
                        .on_hover(cx.listener(|this, h: &bool, _, cx| {
                            if *h {
                                this.set_submenu(Some(SubMenu::Export), cx)
                            }
                        }))
                        .on_click(cx.listener(|this, _, _, cx| this.set_submenu(Some(SubMenu::Export), cx)))
                        .when(export_open, |d| {
                            d.child(sub_panel(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        menu_item("m-md", Some("file"), t.export_md)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .on_click(cx.listener(move |this, _, _, cx| this.export_page(id, false, cx))),
                                    )
                                    .child(
                                        menu_item("m-html", Some("link"), t.export_html)
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .on_click(cx.listener(move |this, _, _, cx| this.export_page(id, true, cx))),
                                    )
                                    .child(
                                        div()
                                            .h(px(32.))
                                            .px_2()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .text_color(rgb(MUTED))
                                            .child(icon("file", 15., MUTED))
                                            .child(div().flex_1().child(t.export_pdf))
                                            .child(div().text_size(px(12.)).child("v1.x")),
                                    ),
                            ))
                        }),
                )
                .child(
                    menu_item("m-mail", Some("link"), t.copy_for_mail)
                        .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child(if mac { "⇧⌘C" } else { "Ctrl Shift C" }))
                        .on_hover(cx.listener(|this, h: &bool, _, cx| {
                            if *h {
                                this.set_submenu(None, cx)
                            }
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| this.copy_for_mail(id, cx))),
                )
                .child(menu_separator())
                .child(
                    danger_item("m-trash", t.move_to_trash)
                        .on_hover(cx.listener(|this, h: &bool, _, cx| {
                            if *h {
                                this.set_submenu(None, cx)
                            }
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| this.trash_page(id, cx))),
                )
        }
        MenuKind::Notebook(id) => {
            let nb = app.store.notebooks().unwrap_or_default().into_iter().find(|n| n.id == id);
            let (name, pinned) = nb.map(|n| (n.name, n.pinned)).unwrap_or_default();
            menu_panel()
                .child(menu_item("n-new", Some("plus"), t.new_page_here).on_click(cx.listener(move |this, _, _, cx| {
                    this.menu = None;
                    this.new_page_in(Some(id), None, cx);
                })))
                .child(menu_item("n-pin", Some("pin"), if pinned { t.unpin } else { t.pin }).on_click(cx.listener(move |this, _, _, cx| {
                    this.run(cx, |s| s.set_notebook_pinned(id, !pinned));
                    this.close_menu(cx);
                })))
                .child(menu_item("n-rename", Some("pencil"), t.rename).on_click(cx.listener(move |this, _, _, cx| {
                    this.start_edit(EditTarget::Notebook(id), &name, cx);
                })))
                .child(menu_separator())
                .child(danger_item("n-trash", t.move_to_trash).on_click(cx.listener(move |this, _, _, cx| {
                    this.flush_editor(cx);
                    this.menu = None;
                    this.run(cx, |s| s.trash_notebook(id));
                    this.drop_dead_tabs(cx);
                })))
        }
        MenuKind::Board(id) => {
            let b = app.store.boards().unwrap_or_default().into_iter().find(|b| b.id == id);
            let (name, pinned) = b.map(|b| (b.name, b.pinned)).unwrap_or_default();
            menu_panel()
                .child(menu_item("b-pin", Some("pin"), if pinned { t.unpin } else { t.pin }).on_click(cx.listener(move |this, _, _, cx| {
                    this.run(cx, |s| s.set_board_pinned(id, !pinned));
                    this.close_menu(cx);
                })))
                .child(menu_item("b-rename", Some("pencil"), t.rename).on_click(cx.listener(move |this, _, _, cx| {
                    this.start_edit(EditTarget::Board(id), &name, cx);
                })))
                .child(menu_separator())
                .child(danger_item("b-trash", t.move_to_trash).on_click(cx.listener(move |this, _, _, cx| {
                    this.menu = None;
                    this.run(cx, |s| s.trash_board(id));
                    this.drop_dead_tabs(cx);
                })))
        }
        MenuKind::Column(id) => {
            let name = match app.view() {
                View::Board(b) => app.store.columns(b).unwrap_or_default().into_iter().find(|c| c.id == id).map(|c| c.name).unwrap_or_default(),
                _ => String::new(),
            };
            menu_panel()
                .child(menu_item("c-rename", Some("pencil"), t.rename).on_click(cx.listener(move |this, _, _, cx| {
                    this.start_edit(EditTarget::Column(id), &name, cx);
                })))
                .child(menu_item("c-add", Some("plus"), t.add_card).on_click(cx.listener(move |this, _, _, cx| {
                    this.start_edit(EditTarget::NewCard(id), "", cx);
                })))
                .child(menu_item("c-archive", Some("archive"), t.archive_column).on_click(cx.listener(move |this, _, _, cx| {
                    this.run(cx, |s| s.archive_column(id));
                    this.close_menu(cx);
                })))
                .child(menu_separator())
                .child(danger_item("c-delete", t.delete_column).on_click(cx.listener(move |this, _, _, cx| {
                    this.menu = None;
                    this.confirm = Some(Confirm::DeleteColumn(id));
                    cx.notify();
                })))
        }
        MenuKind::CardColumn(card) => {
            let place = app.store.card_place(card).ok();
            let cols = place.as_ref().map(|p| app.store.columns(p.board_id).unwrap_or_default()).unwrap_or_default();
            let current = place.map(|p| p.column_id);
            menu_panel().min_w(px(180.)).children(cols.into_iter().map(|c| {
                let col = c.id;
                menu_item(("cc", col as u64), (Some(col) == current).then_some("check"), c.name.clone()).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if Some(col) != current {
                            this.run(cx, |s| s.move_card(card, col, None, None));
                        }
                        this.close_menu(cx);
                    },
                ))
            }))
        }
    };

    let anchor = if right_side { gpui::Corner::TopRight } else { gpui::Corner::TopLeft };
    let pos = gpui::point(at.x, at.y + px(14.));
    Some(
        div()
            .id("menu-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.close_menu(cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| this.close_menu(cx)))
            .child(deferred(
                anchored()
                    .position(pos)
                    .anchor(anchor)
                    .snap_to_window_with_margin(px(8.))
                    .child(div().id("menu").occlude().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(panel)),
            ))
            .into_any_element(),
    )
}

pub fn render_confirm(app: &TezApp, cx: &mut Context<TezApp>) -> Option<AnyElement> {
    let c = app.confirm?;
    let t = app.t();
    let text = match c {
        Confirm::DeleteColumn(_) => t.confirm_delete_column,
        Confirm::EmptyTrash => t.confirm_empty_trash,
    };
    Some(
        scrim("confirm-scrim")
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.confirm = None;
                    cx.notify();
                }),
            )
            .child(
                dialog_panel(420.)
                    .id("confirm")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .p_5()
                    .gap_5()
                    .child(div().flex().items_center().gap_3().child(icon("alert", 18., ACCENT)).child(div().text_size(px(15.)).child(text)))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(button("confirm-no", None, t.cancel).on_click(cx.listener(|this, _, _, cx| {
                                this.confirm = None;
                                cx.notify();
                            })))
                            .child(primary_button("confirm-yes", Some("trash"), t.delete).on_click(cx.listener(move |this, _, _, cx| {
                                this.confirm = None;
                                match c {
                                    Confirm::DeleteColumn(id) => {
                                        this.run(cx, |s| s.delete_column(id));
                                    }
                                    Confirm::EmptyTrash => {
                                        this.run(cx, |s| s.empty_trash());
                                    }
                                }
                            }))),
                    ),
            )
            .into_any_element(),
    )
}

/// Ringing alarms, bottom right.
pub fn render_alarms(app: &TezApp, cx: &mut Context<TezApp>) -> Option<AnyElement> {
    if app.ringing.is_empty() {
        return None;
    }
    let t = app.t();
    let now = now_ms();
    let toasts = app.ringing.iter().filter_map(|id| app.store.card(*id).ok()).map(|c| {
        let id = c.id;
        div()
            .id(("alarm", id as u64))
            .w(px(340.))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(ACCENT))
            .bg(rgb(RAISED))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(12.5))
                    .text_color(rgb(ACCENT_TEXT))
                    .child(icon("bell", 14., ACCENT_TEXT))
                    .child(format!("{} · {}", t.alarm_now, c.alarm_at.map(|a| fmt::alarm_short(t, a, now)).unwrap_or_default())),
            )
            .child(div().text_size(px(15.)).child(SharedString::from(c.title.clone())))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(button(("alarm-open", id as u64), None, t.open).on_click(cx.listener(move |this, _, window, cx| {
                        this.ringing.retain(|c| *c != id);
                        this.open_card(id, window, cx);
                    })))
                    .child(primary_button(("alarm-ack", id as u64), Some("check"), t.done_ack).on_click(cx.listener(move |this, _, _, cx| {
                        this.ack_alarm(id, cx);
                    }))),
            )
    });
    Some(div().absolute().bottom(px(20.)).right(px(20.)).flex().flex_col().gap_2().children(toasts).into_any_element())
}

/// Alarms that went off while the app was closed, shown once at launch.
pub fn render_missed(app: &TezApp, cx: &mut Context<TezApp>) -> Option<AnyElement> {
    if app.missed.is_empty() || app.card.is_some() {
        return None;
    }
    let t = app.t();
    let now = now_ms();
    let rows = app.missed.iter().filter_map(|id| app.store.card(*id).ok()).map(|c| {
        let id = c.id;
        div()
            .id(("missed", id as u64))
            .px_3()
            .py(px(10.))
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(8.))
            .cursor(CursorStyle::PointingHand)
            .hover(|s| s.bg(rgb(SELECTED)))
            .child(icon("bell", 15., ACCENT_TEXT))
            .child(div().flex_1().child(SharedString::from(c.title.clone())))
            .child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(c.alarm_at.map(|a| fmt::alarm_short(t, a, now)).unwrap_or_default()))
            .on_click(cx.listener(move |this, _, window, cx| this.open_card(id, window, cx)))
    });
    Some(
        scrim("missed-scrim")
            .flex()
            .items_center()
            .justify_center()
            .child(
                dialog_panel(480.)
                    .id("missed")
                    .p_5()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon("clock", 18., ACCENT))
                            .child(div().text_size(px(17.)).font_weight(gpui::FontWeight::SEMIBOLD).child(t.missed_alarms)),
                    )
                    .child(div().flex().flex_col().children(rows))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(button("missed-later", None, t.close).on_click(cx.listener(|this, _, _, cx| {
                                this.missed.clear();
                                cx.notify();
                            })))
                            .child(primary_button("missed-ack", Some("check"), t.done_ack).on_click(cx.listener(|this, _, _, cx| {
                                for id in std::mem::take(&mut this.missed) {
                                    this.run(cx, |s| s.ack_alarm(id));
                                }
                                cx.notify();
                            }))),
                    ),
            )
            .into_any_element(),
    )
}

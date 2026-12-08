//! Editor tests in a headless GPUI window: real key bindings, actions, the
//! text input path and saving through `TezApp`. The test platform has no
//! real text shaping, so nothing here depends on pixel positions.

use std::time::Duration;

use gpui::{Entity, EntityInputHandler, Focusable, TestAppContext, VisualTestContext};
use tez_core::seed::Lang;
use tez_core::{DataDirs, Id, Store};
use tez_text::PageKind;

use super::PageEditor;
use crate::app::{TezApp, View};

struct Fixture {
    app: Entity<TezApp>,
    pages: Vec<Id>,
}

fn setup<'a>(cx: &'a mut TestAppContext, pages: &[(&str, PageKind, &str)]) -> (Fixture, &'a mut VisualTestContext) {
    cx.update(|cx| {
        super::bind_keys(cx);
        crate::ui::input::bind_keys(cx);
    });
    let mut store = Store::open_in_memory().unwrap();
    let nb = store.create_notebook("Test").unwrap();
    let ids: Vec<Id> = pages.iter().map(|(t, k, b)| store.create_page(nb, t, *k, b).unwrap()).collect();
    let dirs = DataDirs::under(&std::env::temp_dir().join("tez-editor-test"));
    let (app, cx) = cx.add_window_view(|window, cx| TezApp::new(store, dirs, Lang::En, false, window, cx));
    let fx = Fixture { app, pages: ids };
    open(&fx, cx, 0);
    (fx, cx)
}

/// Select page `ix` and focus its editor.
fn open(fx: &Fixture, cx: &mut VisualTestContext, ix: usize) {
    let id = fx.pages[ix];
    fx.app.update_in(cx, |app, window, cx| {
        app.show(View::Page(id), cx);
        let ed = app.editor.clone().unwrap();
        window.focus(&ed.focus_handle(cx));
    });
    cx.run_until_parked();
}

fn editor(fx: &Fixture, cx: &mut VisualTestContext) -> Entity<PageEditor> {
    fx.app.read_with(cx, |app, _| app.editor.clone().unwrap())
}

/// Type text the way the OS delivers it (also IME results).
fn type_text(fx: &Fixture, cx: &mut VisualTestContext, text: &str) {
    let ed = editor(fx, cx);
    for ch in text.chars() {
        ed.update_in(cx, |e, window, cx| e.replace_text_in_range(None, &ch.to_string(), window, cx));
    }
    cx.run_until_parked();
}

fn markdown(fx: &Fixture, cx: &mut VisualTestContext) -> String {
    editor(fx, cx).read_with(cx, |e, _| e.doc.markdown())
}

/// What the store holds for page `ix` once the save delay has passed.
fn saved_body(fx: &Fixture, cx: &mut VisualTestContext, ix: usize) -> String {
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    let id = fx.pages[ix];
    fx.app.read_with(cx, |app, _| app.store.page(id).unwrap().body)
}

#[gpui::test]
fn typing_with_shortcuts_is_saved_as_markdown(cx: &mut TestAppContext) {
    let (fx, cx) = setup(cx, &[("Notlar", PageKind::Rich, "")]);
    type_text(&fx, cx, "# Başlık");
    cx.simulate_keystrokes("enter");
    type_text(&fx, cx, "[] süt al");
    cx.simulate_keystrokes("enter");
    type_text(&fx, cx, "ekmek");
    cx.simulate_keystrokes("enter enter");
    type_text(&fx, cx, "Düz metin ışık");
    assert_eq!(markdown(&fx, cx), "# Başlık\n\n- [ ] süt al\n- [ ] ekmek\n\nDüz metin ışık\n");
    assert_eq!(saved_body(&fx, cx, 0), "# Başlık\n\n- [ ] süt al\n- [ ] ekmek\n\nDüz metin ışık\n");
}

#[gpui::test]
fn undo_redo_and_backspace_keys(cx: &mut TestAppContext) {
    let (fx, cx) = setup(cx, &[("A", PageKind::Rich, "")]);
    type_text(&fx, cx, "- item");
    assert_eq!(markdown(&fx, cx), "- item\n");
    // Undo goes back one step at a time: the typed word, then the list
    // shortcut (leaving the typed "- "), then the typing before it.
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(markdown(&fx, cx), "- \n");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(markdown(&fx, cx), "\\- \n");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(markdown(&fx, cx), "");
    cx.simulate_keystrokes("secondary-shift-z secondary-shift-z secondary-shift-z");
    assert_eq!(markdown(&fx, cx), "- item\n");
    // Backspace at the start of the item turns it back into a paragraph.
    cx.simulate_keystrokes("backspace backspace backspace backspace backspace");
    cx.simulate_keystrokes("backspace");
    assert_eq!(markdown(&fx, cx), "");
    let kind = editor(&fx, cx).read_with(cx, |e, _| e.doc.block(0).kind.clone());
    assert_eq!(kind, tez_text::BlockKind::Paragraph);
}

#[gpui::test]
fn bold_and_select_all(cx: &mut TestAppContext) {
    let (fx, cx) = setup(cx, &[("A", PageKind::Rich, "kalın\n")]);
    cx.simulate_keystrokes("secondary-a secondary-b");
    assert_eq!(markdown(&fx, cx), "**kalın**\n");
}

#[gpui::test]
fn link_suggestions_complete_page_titles(cx: &mut TestAppContext) {
    let (fx, cx) = setup(cx, &[("Giriş", PageKind::Rich, ""), ("Kısayollar", PageKind::Rich, ""), ("Toplantı", PageKind::Rich, "")]);
    type_text(&fx, cx, "bkz. [[kisa");
    let titles = editor(&fx, cx).read_with(cx, |e, _| e.suggestions.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>());
    assert_eq!(titles, vec!["Kısayollar".to_string()]);
    cx.simulate_keystrokes("enter");
    assert_eq!(markdown(&fx, cx), "bkz. [[Kısayollar]]\n");
    // The link shows up as a backlink once saved.
    saved_body(&fx, cx, 0);
    let target = fx.pages[1];
    let backlinks = fx.app.read_with(cx, |app, _| app.store.backlinks(target).unwrap().len());
    assert_eq!(backlinks, 1);
}

#[gpui::test]
fn find_and_replace(cx: &mut TestAppContext) {
    let (fx, cx) = setup(cx, &[("A", PageKind::Rich, "Kanban panosu\n\nkanban kartı ve KANBAN\n")]);
    cx.simulate_keystrokes("secondary-f");
    cx.simulate_input("kanban");
    let (count, selected) = editor(&fx, cx).read_with(cx, |e, _| (e.find.as_ref().unwrap().matches.len(), e.doc.selected_text()));
    assert_eq!(count, 3);
    assert_eq!(selected, "Kanban");
    cx.simulate_keystrokes("enter");
    let head = editor(&fx, cx).read_with(cx, |e, _| e.doc.head);
    assert_eq!(head, tez_text::Pos::new(1, 6));
    // Replace all, then escape closes the bar and returns to the text.
    let ed = editor(&fx, cx);
    ed.update_in(cx, |e, window, cx| {
        let replace = e.find.as_ref().unwrap().replace.clone();
        replace.update(cx, |r, cx| r.set_text("pano", cx));
        e.replace_all(cx);
        e.close_find(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(markdown(&fx, cx), "pano panosu\n\npano kartı ve pano\n");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(markdown(&fx, cx), "Kanban panosu\n\nkanban kartı ve KANBAN\n");
}

#[gpui::test]
fn switching_pages_saves_immediately(cx: &mut TestAppContext) {
    let (fx, cx) = setup(cx, &[("A", PageKind::Rich, ""), ("B", PageKind::Rich, "")]);
    type_text(&fx, cx, "taslak");
    // No time passes: switching must still save page A.
    open(&fx, cx, 1);
    let id = fx.pages[0];
    let body = fx.app.read_with(cx, |app, _| app.store.page(id).unwrap().body);
    assert_eq!(body, "taslak\n");
}

#[gpui::test]
fn plain_pages_keep_markdown_characters(cx: &mut TestAppContext) {
    let (fx, cx) = setup(cx, &[("log.txt", PageKind::Plain, "satır 1\n")]);
    let ed = editor(&fx, cx);
    ed.update_in(cx, |e, _, _| {
        let end = e.doc.doc_end();
        e.doc.set_cursor(end);
    });
    cx.simulate_keystrokes("enter enter");
    type_text(&fx, cx, "# değil başlık");
    assert_eq!(saved_body(&fx, cx, 0), "satır 1\n\n# değil başlık\n");
}

#[gpui::test]
fn failed_save_keeps_the_page_unsaved(cx: &mut TestAppContext) {
    let (fx, cx) = setup(cx, &[("A", PageKind::Rich, ""), ("B", PageKind::Rich, "")]);
    // Every page write fails until the trigger is dropped (a full disk, say).
    let fail = |fx: &Fixture, cx: &mut VisualTestContext, on: bool| {
        fx.app.read_with(cx, |app, _| {
            let sql = if on {
                "CREATE TEMP TRIGGER no_save BEFORE UPDATE ON pages BEGIN SELECT RAISE(ABORT, 'disk full'); END;"
            } else {
                "DROP TRIGGER temp.no_save;"
            };
            app.store.connection().execute_batch(sql).unwrap();
        })
    };
    fail(&fx, cx, true);
    type_text(&fx, cx, "taslak");
    assert_eq!(saved_body(&fx, cx, 0), "");
    assert!(fx.app.read_with(cx, |app, _| app.error.is_some()));
    assert!(editor(&fx, cx).read_with(cx, |e, _| e.is_dirty()));

    // The next autosave tries again and succeeds.
    fail(&fx, cx, false);
    type_text(&fx, cx, "!");
    assert_eq!(saved_body(&fx, cx, 0), "taslak!\n");
    assert!(!editor(&fx, cx).read_with(cx, |e, _| e.is_dirty()));
    assert!(fx.app.read_with(cx, |app, _| app.error.is_none()));

    // A save that fails on leaving the page is not reported as done.
    fail(&fx, cx, true);
    type_text(&fx, cx, "?");
    assert!(!fx.app.update(cx, |app, cx| app.flush_editor(cx)));
    assert!(editor(&fx, cx).read_with(cx, |e, _| e.is_dirty()));
    fail(&fx, cx, false);
    assert!(fx.app.update(cx, |app, cx| app.flush_editor(cx)));
    assert_eq!(saved_body(&fx, cx, 0), "taslak!?\n");
}

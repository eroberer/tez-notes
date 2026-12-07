// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod i18n;
mod theme;
mod ui;

use gpui::{px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions};
use tez_core::seed::{seed_first_run, Lang};
use tez_core::{backup, time::now_ms, DataDirs, Store};

fn main() {
    let dirs = DataDirs::default_location().expect("Documents folder not found");
    dirs.create_all().expect("could not create Tez folders");
    let mut store = Store::open(&dirs.db_file).expect("could not open the database");

    let lang = match store.setting("lang").ok().flatten().as_deref() {
        Some("en") => Lang::En,
        Some("tr") => Lang::Tr,
        _ => i18n::system_lang(),
    };
    let _ = seed_first_run(&mut store, lang);
    let _ = store.purge_trash(now_ms());
    // A failed backup must never stop the app from opening.
    let _ = backup::daily_backup(&store, &dirs, now_ms());

    Application::new().run(move |cx: &mut App| {
        ui::editor::bind_keys(cx);
        ui::input::bind_keys(cx);
        // Closing the window quits the app (no background process).
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("Tez".into()), ..Default::default() }),
            ..Default::default()
        };
        cx.open_window(options, |_window, cx| cx.new(|cx| app::TezApp::new(store, dirs, lang, cx)))
            .expect("could not open the window");
        cx.activate(true);
    });
}

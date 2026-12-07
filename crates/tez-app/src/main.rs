// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod assets;
mod i18n;
mod notify;
mod theme;
mod ui;

use gpui::{point, px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions};
use tez_core::seed::{seed_first_run, Lang};
use tez_core::{backup, time::now_ms, DataDirs, Store};

fn main() {
    // TEZ_DATA_DIR points the app at another folder (testing, portable use).
    let mut dirs = match std::env::var_os("TEZ_DATA_DIR") {
        Some(root) => DataDirs::under(std::path::Path::new(&root)),
        None => DataDirs::default_location().expect("Documents folder not found"),
    };
    // Folders moved in Settings.
    if let Some(file) = app::locations_path() {
        dirs.apply_locations(&file);
    }
    dirs.create_all().expect("could not create Tez folders");
    let mut store = Store::open(&dirs.db_file).expect("could not open the database");

    let lang = match store.setting("lang").ok().flatten().as_deref() {
        Some("en") => Lang::En,
        Some("tr") => Lang::Tr,
        _ => i18n::system_lang(),
    };
    let first_run = seed_first_run(&mut store, lang).unwrap_or(false);
    let _ = store.purge_trash(now_ms());
    // A failed backup must never stop the app from opening.
    let _ = backup::daily_backup(&store, &dirs, now_ms());

    Application::new().with_assets(assets::Assets).run(move |cx: &mut App| {
        // Bundled fonts, so the app looks the same on every computer.
        let _ = cx.text_system().add_fonts(theme::bundled_fonts());
        app::bind_keys(cx);
        ui::editor::bind_keys(cx);
        ui::input::bind_keys(cx);
        // Closing the window quits the app (no background process).
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1360.), px(860.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            // The app draws its own title bar (tabs, search, window buttons).
            titlebar: Some(TitlebarOptions {
                title: Some("Tez".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(14.), px(13.))),
            }),
            window_min_size: Some(size(px(900.), px(560.))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| cx.new(|cx| app::TezApp::new(store, dirs, lang, first_run, window, cx)))
            .expect("could not open the window");
        cx.activate(true);
    });
}

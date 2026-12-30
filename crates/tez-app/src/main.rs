// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod assets;
mod fatal;
mod i18n;
// Only Windows has an MSI; the tests run everywhere.
#[cfg(any(windows, test))]
mod install;
mod notify;
mod theme;
mod ui;

use std::path::{Path, PathBuf};

use gpui::{point, px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions};
use tez_core::seed::{seed_first_run, Lang};
use tez_core::{backup, time::now_ms, DataDirs, DataLock, Store};

fn main() {
    // Errors before and after the window opens are shown in a message box
    // (Windows) instead of closing the app without a word.
    fatal::install_panic_hook();
    #[cfg(windows)]
    install::set_process_app_id();
    // The store isn't open yet: first messages use the system language.
    let sys_lang = i18n::system_lang();
    fatal::set_lang(sys_lang);
    let t = i18n::labels(sys_lang);

    // TEZ_DATA_DIR points the app at another folder (testing, portable use).
    let mut dirs = match std::env::var_os("TEZ_DATA_DIR") {
        Some(root) => DataDirs::under(std::path::Path::new(&root)),
        None => DataDirs::default_location().unwrap_or_else(|e| fatal::exit_with(&i18n::error_text(t, e))),
    };
    // Folders moved in Settings.
    if let Some(file) = app::locations_path() {
        dirs.apply_locations(&file);
    }
    let db_dir = dirs.db_file.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    for dir in [&db_dir, &dirs.attachments, &dirs.backups] {
        if let Err(e) = std::fs::create_dir_all(dir) {
            fatal::exit_with(&fatal::message(t.fatal_folders, Some(dir), &i18n::error_text(t, e)));
        }
    }
    fatal::set_log_dir(&db_dir);
    // Held until the app quits: a second Tez on the same data stops here.
    let lock = match DataLock::acquire(&dirs.db_file) {
        Ok(lock) => lock,
        Err(tez_core::Error::AlreadyOpen) => fatal::exit_with(&fatal::message(t.already_open, Some(&db_dir), "")),
        Err(e) => fatal::exit_with(&fatal::message(t.fatal_database, Some(&dirs.db_file), &i18n::error_text(t, e))),
    };
    let mut store = match Store::open(&dirs.db_file) {
        Ok(store) => store,
        Err(tez_core::Error::NewerSchema { .. }) => fatal::exit_with(&fatal::message(t.newer_data, Some(&dirs.db_file), "")),
        Err(e) => fatal::exit_with(&fatal::message(t.fatal_database, Some(&dirs.db_file), &i18n::error_text(t, e))),
    };

    let lang = match store.setting("lang").ok().flatten().as_deref() {
        Some("en") => Lang::En,
        Some("tr") => Lang::Tr,
        _ => sys_lang,
    };
    fatal::set_lang(lang);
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
        let options = WindowOptions {
            window_bounds: Some(initial_bounds(cx)),
            // The app draws its own title bar (tabs, search, window buttons).
            titlebar: Some(TitlebarOptions {
                title: Some("Tez".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(14.), px(13.))),
            }),
            window_min_size: Some(size(px(900.), px(560.))),
            ..Default::default()
        };
        let opened = cx.open_window(options, |window, cx| cx.new(|cx| app::TezApp::new(store, dirs, lang, first_run, window, cx).with_lock(lock)));
        if let Err(e) = opened {
            fatal::exit_with(&fatal::message(i18n::labels(lang).fatal_window, None, &e.to_string()));
        }
        cx.activate(true);
    });
}

/// The default window size, centered on the main screen. A screen too small
/// for it gets a maximized window, with a restore size that fits.
fn initial_bounds(cx: &App) -> WindowBounds {
    let want = size(px(1360.), px(860.));
    // Website screenshots are always taken at the default size.
    #[cfg(debug_assertions)]
    if std::env::var_os("TEZ_SHOT").is_some() {
        return WindowBounds::Windowed(Bounds::centered(None, want, cx));
    }
    let Some(display) = cx.primary_display() else {
        return WindowBounds::Windowed(Bounds::centered(None, want, cx));
    };
    let screen = display.bounds();
    // Room for the taskbar (Windows) or menu bar and Dock (macOS).
    let room = size(screen.size.width - px(48.), screen.size.height - px(120.));
    if want.width <= room.width && want.height <= room.height {
        WindowBounds::Windowed(Bounds::centered_at(screen.center(), want))
    } else {
        let fit = size(want.width.min(room.width), want.height.min(room.height));
        WindowBounds::Maximized(Bounds::centered_at(screen.center(), fit))
    }
}

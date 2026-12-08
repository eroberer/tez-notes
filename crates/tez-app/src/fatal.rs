//! Errors that stop the app. A Windows release build has no console, so a
//! message box says what went wrong before the app quits; on macOS the text
//! goes to stderr.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use tez_core::seed::Lang;

use crate::i18n;

/// Interface language for these messages (the store may not be open yet).
static TURKISH: AtomicBool = AtomicBool::new(false);
/// Folder for `crash.log`, once it is known.
static LOG_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn set_lang(lang: Lang) {
    TURKISH.store(lang == Lang::Tr, Ordering::Relaxed);
}

fn lang() -> Lang {
    if TURKISH.load(Ordering::Relaxed) {
        Lang::Tr
    } else {
        Lang::En
    }
}

pub fn set_log_dir(dir: &Path) {
    *LOG_DIR.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir.to_path_buf());
}

/// A short message: what failed, where, and the system's detail.
pub fn message(head: &str, path: Option<&Path>, detail: &str) -> String {
    let mut text = head.to_string();
    if let Some(p) = path {
        text.push_str(&format!("\n\n{}", p.display()));
    }
    if !detail.is_empty() {
        text.push_str(&format!("\n\n{detail}"));
    }
    text
}

/// Show the message and quit.
pub fn exit_with(text: &str) -> ! {
    show(text);
    std::process::exit(1);
}

/// Show an error to the user outside the app window.
pub fn show(text: &str) {
    #[cfg(windows)]
    message_box(text);
    #[cfg(not(windows))]
    eprintln!("Tez: {text}");
}

#[cfg(windows)]
fn message_box(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TASKMODAL};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (text, caption) = (wide(text), wide("Tez"));
    // SAFETY: both strings are NUL-terminated UTF-16 and outlive the call;
    // a null owner window is allowed.
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), MB_OK | MB_ICONERROR | MB_TASKMODAL | MB_SETFOREGROUND);
    }
}

/// Unexpected panics: append them to `crash.log` in the data folder and
/// show the same message box.
pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let detail = match info.location() {
            Some(l) => format!("{what} ({}:{})", l.file(), l.line()),
            None => what,
        };
        let log = write_crash_log(&detail);
        let t = i18n::labels(lang());
        show(&message(t.fatal_crash, log.as_deref(), &detail));
    }));
}

fn write_crash_log(detail: &str) -> Option<PathBuf> {
    let dir = LOG_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    let path = dir.join("crash.log");
    let now = tez_core::time::now_ms();
    let backtrace = std::backtrace::Backtrace::force_capture();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).ok()?;
    writeln!(
        f,
        "--- {} ({now}) Tez {}\n{detail}\n{backtrace}",
        tez_core::time::local_date_stamp(now),
        env!("CARGO_PKG_VERSION")
    )
    .ok()?;
    Some(path)
}

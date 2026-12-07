//! Colors from the design. The constants are the dark theme; `rgb` and
//! `rgba` below swap each one for its light counterpart when the light
//! theme is on, so UI code just writes `rgb(TEXT)`.

use std::sync::atomic::{AtomicBool, Ordering};

static LIGHT: AtomicBool = AtomicBool::new(false);

pub fn set_light(on: bool) {
    LIGHT.store(on, Ordering::Relaxed);
}

pub fn is_light() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

/// A theme color (or any other `0xRRGGBB`) for the current theme.
pub fn rgb(color: u32) -> gpui::Rgba {
    gpui::rgb(if is_light() { light(color) } else { color })
}

/// Like `rgb` for `0xRRGGBBAA` values.
pub fn rgba(color: u32) -> gpui::Rgba {
    gpui::rgba(if is_light() { light_rgba(color) } else { color })
}

/// The light theme, keyed by the dark value. Colors not listed (file
/// badges, the window close button) are the same in both themes.
fn light(color: u32) -> u32 {
    match color {
        BG => 0xEFEEE9,
        SURFACE => 0xFAF9F6,
        RAISED => 0xFFFFFF,
        BORDER => 0xDDDBD4,
        SELECTED => 0xE6E4DE,
        // Also PRIMARY_BG: primary buttons are dark-on-light here.
        TEXT => 0x16171B,
        TEXT_2 => 0x4E5058,
        MUTED => 0x6E7078,
        ACCENT => 0xE2552B,
        ACCENT_TEXT => 0xC2461F,
        TINT => 0xFBE7DF,
        TITLEBAR => 0xE6E4DE,
        MARKER => 0xA6A8AE,
        HIGHLIGHT => 0xFCE3B0,
        SYN_KEYWORD => 0x7A3FD1,
        SYN_STRING => 0x2E7A34,
        SYN_COMMENT => 0x8A8D96,
        SYN_NUMBER => 0xB0560F,
        SYN_TYPE => 0x0B6E8A,
        c => c,
    }
}

fn light_rgba(color: u32) -> u32 {
    match color {
        SCRIM => 0x0000_0040,
        SELECTION => 0xFF6A3D33,
        FIND_MATCH => 0xFF6A3D2A,
        c => c,
    }
}


pub const BG: u32 = 0x121316;
pub const SURFACE: u32 = 0x16171B;
pub const RAISED: u32 = 0x1D1F24;
pub const BORDER: u32 = 0x2A2C33;
pub const SELECTED: u32 = 0x23252B;
pub const TEXT: u32 = 0xF4F4F6;
pub const TEXT_2: u32 = 0xA3A6AE;
pub const MUTED: u32 = 0x8A8D96;
pub const ACCENT: u32 = 0xFF6A3D;
pub const ACCENT_TEXT: u32 = 0xFF8A66;
pub const TINT: u32 = 0x2B1D18;
/// Title bar (tabs) background, a little darker than the sidebar.
pub const TITLEBAR: u32 = 0x0E0F12;
/// Dims the window behind dialogs, `rgba` value.
pub const SCRIM: u32 = 0x0000_0099;
/// Primary buttons are light-on-dark.
pub const PRIMARY_BG: u32 = 0xF4F4F6;
pub const PRIMARY_TEXT: u32 = 0x121316;

/// File type badges for attachments.
pub fn file_badge_color(ext: &str) -> u32 {
    match ext {
        "pdf" => 0xE0483E,
        "doc" | "docx" | "rtf" | "odt" => 0x2F6BE0,
        "xls" | "xlsx" | "csv" | "ods" => 0x1E8E4E,
        "ppt" | "pptx" | "odp" => 0xD9622B,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" => 0x8B5CF6,
        "zip" | "rar" | "7z" => 0x9A7B2F,
        _ => 0x5C5F68,
    }
}

/// Selected text (orange, translucent), `rgba` value.
pub const SELECTION: u32 = 0xFF6A3D40;
/// Find matches other than the current one, `rgba` value.
pub const FIND_MATCH: u32 = 0xFF6A3D33;
/// Markdown markers (`**`, `[[`) shown dimmed in the editor.
pub const MARKER: u32 = 0x5C5F68;
/// Code block syntax colors.
pub const SYN_KEYWORD: u32 = 0xC39AF5;
pub const SYN_STRING: u32 = 0x9CCB86;
pub const SYN_COMMENT: u32 = 0x6E727C;
pub const SYN_NUMBER: u32 = 0xF0B072;
pub const SYN_TYPE: u32 = 0x7EC4E6;
/// `==highlighted==` text background.
pub const HIGHLIGHT: u32 = 0x4A2A1E;

/// Bundled fonts (`assets/fonts`, all SIL Open Font License).
pub const UI_FONT: &str = "Inter";
/// Code blocks and plain pages.
pub const MONO_FONT: &str = "JetBrains Mono NL";
/// The "t." logo.
pub const LOGO_FONT: &str = "Newsreader";

pub fn bundled_fonts() -> Vec<std::borrow::Cow<'static, [u8]>> {
    [
        &include_bytes!("../assets/fonts/Inter-Regular.ttf")[..],
        &include_bytes!("../assets/fonts/Inter-Medium.ttf")[..],
        &include_bytes!("../assets/fonts/Inter-SemiBold.ttf")[..],
        &include_bytes!("../assets/fonts/Inter-Bold.ttf")[..],
        &include_bytes!("../assets/fonts/Inter-Italic.ttf")[..],
        &include_bytes!("../assets/fonts/JetBrainsMonoNL-Regular.ttf")[..],
        &include_bytes!("../assets/fonts/JetBrainsMonoNL-Bold.ttf")[..],
        &include_bytes!("../assets/fonts/Newsreader-Italic.ttf")[..],
    ]
    .into_iter()
    .map(std::borrow::Cow::Borrowed)
    .collect()
}

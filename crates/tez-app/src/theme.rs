//! Colors from the design (dark theme). Light theme comes later.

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

/// Selected text (orange, translucent), `rgba` value.
pub const SELECTION: u32 = 0xFF6A3D40;
/// Find matches other than the current one, `rgba` value.
pub const FIND_MATCH: u32 = 0xFF6A3D33;
/// Markdown markers (`**`, `[[`) shown dimmed in the editor.
pub const MARKER: u32 = 0x5C5F68;
/// `==highlighted==` text background.
pub const HIGHLIGHT: u32 = 0x4A2A1E;

/// Code blocks and plain pages. JetBrains Mono gets bundled later.
#[cfg(target_os = "windows")]
pub const MONO_FONT: &str = "Consolas";
#[cfg(target_os = "macos")]
pub const MONO_FONT: &str = "Menlo";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const MONO_FONT: &str = "monospace";

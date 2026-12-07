//! A system notification when an alarm rings, so it is seen while the Tez
//! window is minimized or behind other windows. Alarms still only ring
//! while Tez is running. Windows only (toast); elsewhere the in-app alarm
//! is all there is.

/// Show "`title`: `body`" as a system notification. Never blocks and never
/// fails loudly: the in-app alarm is shown either way.
#[cfg(windows)]
pub fn alarm(title: &str, body: &str) {
    let (title, body) = (title.to_string(), body.to_string());
    std::thread::spawn(move || {
        use tauri_winrt_notification::{Duration, Sound, Toast};
        // Tez is a portable exe without an installer, so it has no
        // registered AppUserModelID; Windows then lists the toast under
        // PowerShell, the usual workaround for unpackaged apps.
        let _ = Toast::new(Toast::POWERSHELL_APP_ID)
            .title(&title)
            .text1(&body)
            .sound(Some(Sound::Reminder))
            .duration(Duration::Long)
            .show();
    });
}

#[cfg(not(windows))]
pub fn alarm(_title: &str, _body: &str) {}

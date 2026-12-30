//! How this copy of Tez got here: from the MSI or as a portable exe.

use std::path::Path;

/// Tez's AppUserModelID: Windows groups the taskbar button and lists
/// notifications under it. The MSI's Start menu shortcut carries the same id
/// (packaging/windows/tez.wxs); never change one without the other.
#[cfg(windows)]
pub const APP_ID: &str = "Tez.Notes";

/// Give the process its AppUserModelID. Must run before the first window.
#[cfg(windows)]
pub fn set_process_app_id() {
    let id = wide(APP_ID);
    // SAFETY: `id` is NUL-terminated UTF-16 and outlives the call.
    unsafe {
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
    }
}

/// True if the MSI installed this very exe. A portable copy on a computer
/// that also has the MSI is still portable.
#[cfg(windows)]
pub fn is_msi_copy() -> bool {
    let (Some(dir), Ok(exe)) = (msi_install_dir(), std::env::current_exe()) else { return false };
    is_directly_in(&exe, &dir)
}

/// `InstallDir` in HKLM\Software\Tez, written by the MSI.
#[cfg(windows)]
fn msi_install_dir() -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

    let (key, name) = (wide("Software\\Tez"), wide("InstallDir"));
    // Longer than any path Windows Installer can install to.
    let mut buf = [0u16; 1024];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    // SAFETY: the names are NUL-terminated UTF-16; `bytes` is the size of
    // `buf`, and RegGetValueW writes no more than that.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0)?;
    (len > 0).then(|| std::ffi::OsString::from_wide(&buf[..len]).into())
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Is `file` in `dir` itself (not in a subfolder)? Both must exist; asking the
/// file system settles letter case, short names and a trailing separator.
fn is_directly_in(file: &Path, dir: &Path) -> bool {
    match (file.canonicalize(), dir.canonicalize()) {
        (Ok(file), Ok(dir)) => file.parent() == Some(dir.as_path()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msi_copy_is_told_from_portable() {
        let root = std::env::temp_dir().join(format!("tez-install-{}", std::process::id()));
        let (installed, portable) = (root.join("Program Files").join("Tez"), root.join("Desktop"));
        for dir in [&installed, &portable, &installed.join("sub")] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("tez.exe"), "").unwrap();
        }
        // The MSI writes InstallDir with a separator at the end.
        let install_dir = std::path::PathBuf::from(format!("{}{}", installed.display(), std::path::MAIN_SEPARATOR));
        assert!(is_directly_in(&installed.join("tez.exe"), &install_dir));
        assert!(is_directly_in(&installed.join("tez.exe"), &installed));
        assert!(!is_directly_in(&portable.join("tez.exe"), &install_dir));
        assert!(!is_directly_in(&installed.join("sub").join("tez.exe"), &install_dir));
        // Left-over registry value, folder gone.
        assert!(!is_directly_in(&portable.join("tez.exe"), &root.join("gone")));
        #[cfg(windows)]
        assert!(is_directly_in(&installed.join("TEZ.EXE"), Path::new(&install_dir.to_string_lossy().to_uppercase())));
        let _ = std::fs::remove_dir_all(&root);
    }
}

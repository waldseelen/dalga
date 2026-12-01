//! Windows open-browser Chromium cookie staging via `OpenOptionsExt::share_mode(0x7)`.
//!
//! When Brave/Chrome/Edge is running on Windows, `yt-dlp --cookies-from-browser` fails with
//! `Could not copy Chrome cookie database`. Opening `Local State` and `Cookies` with
//! `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE` (`0x7`) copies them cleanly into
//! a temporary profile directory so `yt-dlp` can decrypt them without closing the browser.

#[cfg(windows)]
use std::path::{Path, PathBuf};

/// Return the default Windows Chromium `User Data` directory for `browser_key`.
#[cfg(windows)]
fn chromium_user_data_dir(browser_key: &str) -> Option<PathBuf> {
    let local_app = std::env::var_os("LOCALAPPDATA")?;
    let base = PathBuf::from(local_app);
    let rel = match browser_key {
        "brave" => r"BraveSoftware\Brave-Browser\User Data",
        "chrome" => r"Google\Chrome\User Data",
        "edge" => r"Microsoft\Edge\User Data",
        "chromium" => r"Chromium\User Data",
        "vivaldi" => r"Vivaldi\User Data",
        _ => return None,
    };
    let dir = base.join(rel);
    dir.is_dir().then_some(dir)
}

/// Copy a file on Windows even if another process holds an open write lock (zero `unsafe`).
#[cfg(windows)]
fn copy_shared_win32(src: &Path, dst: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_ALL: u32 = 0x0000_0001 | 0x0000_0002 | 0x0000_0004;

    let mut input = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_ALL)
        .open(src)?;
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut output = std::fs::File::create(dst)?;
    std::io::copy(&mut input, &mut output)?;
    Ok(())
}

/// Stage `Local State` and `Default/Network/Cookies` (fallback `Default/Cookies`) into a temp dir.
#[cfg(windows)]
pub(crate) fn stage_chromium_profile(browser_key: &str) -> Option<tempfile::TempDir> {
    let user_data = chromium_user_data_dir(browser_key)?;
    let staged = tempfile::Builder::new()
        .prefix("dalga-browser-stage-")
        .tempdir()
        .ok()?;
    let local_state = user_data.join("Local State");
    if local_state.is_file() {
        copy_shared_win32(&local_state, &staged.path().join("Local State")).ok()?;
    }
    let net_cookies = user_data.join("Default").join("Network").join("Cookies");
    let legacy_cookies = user_data.join("Default").join("Cookies");
    if net_cookies.is_file() {
        copy_shared_win32(
            &net_cookies,
            &staged
                .path()
                .join("Default")
                .join("Network")
                .join("Cookies"),
        )
        .ok()?;
    } else if legacy_cookies.is_file() {
        copy_shared_win32(
            &legacy_cookies,
            &staged.path().join("Default").join("Cookies"),
        )
        .ok()?;
    } else {
        return None;
    }
    Some(staged)
}

#[cfg(not(windows))]
pub(crate) fn stage_chromium_profile(_browser_key: &str) -> Option<tempfile::TempDir> {
    None
}

//! Native Win32 visibility watchdog, reliable show/focus, topmost, and window-coord helpers.
//!
//! On Windows 11 with `winit 0.30`, the initial `HWND` can remain `WS_VISIBLE = 0`, preventing
//! `App::update()` from ever firing, and hidden windows cannot pump `winit` events for tray
//! commands. Storing `MAIN_HWND` lets tray clicks, startup watchdog, and single-instance
//! activation reliably restore and focus the main window directly via Win32.

#[cfg(windows)]
use std::sync::atomic::{AtomicIsize, Ordering};

#[cfg(windows)]
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

/// Handle of the main window, once it is known.
#[cfg(windows)]
pub(crate) fn main_hwnd() -> Option<windows_sys::Win32::Foundation::HWND> {
    let raw = MAIN_HWND.load(Ordering::SeqCst);
    (raw != 0).then_some(raw as windows_sys::Win32::Foundation::HWND)
}

/// Return whether the primary Dalga window is currently visible on Windows.
#[cfg(windows)]
#[must_use]
pub fn is_main_window_visible() -> bool {
    let raw = MAIN_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return false;
    }
    let hwnd = raw as windows_sys::Win32::Foundation::HWND;
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd) != 0 }
}

#[cfg(not(windows))]
#[must_use]
pub fn is_main_window_visible() -> bool {
    true
}

/// Whether the primary window is known to be hidden or minimized (asked of Win32 directly, so it
/// holds when no frames are pumped). `false` while the handle is unknown.
#[cfg(windows)]
#[must_use]
pub fn is_main_window_out_of_sight() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};

    let raw = MAIN_HWND.load(Ordering::SeqCst);
    let hwnd = raw as windows_sys::Win32::Foundation::HWND;
    raw != 0 && unsafe { IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 }
}

#[cfg(not(windows))]
#[must_use]
pub fn is_main_window_out_of_sight() -> bool {
    false
}

/// Reliably restore, reveal, and focus the primary Dalga window on Windows 11.
#[cfg(windows)]
pub fn force_show_and_focus_main_window(reason: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ASFW_ANY, AllowSetForegroundWindow, BringWindowToTop, HWND_TOP, IsWindowVisible,
        SW_RESTORE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos,
        ShowWindow, ShowWindowAsync,
    };

    let raw = MAIN_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        tracing::warn!(reason, "force_show_and_focus_main_window: MAIN_HWND unset");
        return;
    }
    let hwnd = raw as windows_sys::Win32::Foundation::HWND;
    let now_visible = unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
        ShowWindowAsync(hwnd, SW_RESTORE);
        ShowWindow(hwnd, SW_RESTORE);
        SetWindowPos(
            hwnd,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        IsWindowVisible(hwnd)
    };
    tracing::info!(
        reason,
        hwnd = format!("0x{:X}", raw),
        now_visible,
        "Forced Win32 main window reveal and focus"
    );
}

#[cfg(not(windows))]
pub fn force_show_and_focus_main_window(_reason: &str) {}

/// Hide the primary window with a direct `SW_HIDE`.
///
/// `winit` caches its own visible flag; a window that was revealed behind its back (a second
/// launch restoring the running instance, a tray click, the startup watchdog) leaves that cache
/// stale, and `ViewportCommand::Visible(false)` then turns into a silent no-op: the close button
/// "does nothing". The direct call is idempotent and always takes effect.
#[cfg(windows)]
pub fn hide_main_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};

    let raw = MAIN_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe { ShowWindow(raw as windows_sys::Win32::Foundation::HWND, SW_HIDE) };
    }
}

#[cfg(not(windows))]
pub fn hide_main_window() {}

/// Enforce Win32 `HWND_TOPMOST` / `HWND_NOTOPMOST` directly on the Mini Player window.
#[cfg(windows)]
pub fn enforce_mini_player_topmost(always_on_top: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SetWindowPos,
    };

    let title = crate::process_util::to_wide_null("Dalga Mini");
    let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if !hwnd.is_null() {
        let insert_after = if always_on_top {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        unsafe {
            SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

#[cfg(not(windows))]
pub fn enforce_mini_player_topmost(_always_on_top: bool) {}

/// Spawn the native Win32 reveal watchdog from `eframe::CreationContext`.
#[cfg(windows)]
pub fn spawn_windows_visibility_watchdog(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;

    let hwnd_raw = cc.window_handle().ok().and_then(|h| match h.as_raw() {
        RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
        _ => None,
    });

    let Some(hwnd_val) = hwnd_raw else {
        tracing::warn!("Could not extract Win32 HWND from CreationContext");
        return;
    };

    MAIN_HWND.store(hwnd_val, Ordering::SeqCst);
    tracing::info!(
        hwnd = format!("0x{:X}", hwnd_val),
        "Extracted native Win32 HWND"
    );
    let egui_ctx = cc.egui_ctx.clone();

    let _ = std::thread::Builder::new()
        .name("dalga-win-reveal".into())
        .spawn(move || {
            let hwnd = hwnd_val as windows_sys::Win32::Foundation::HWND;
            for delay_ms in [150u64, 400, 900, 1800] {
                std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                let visible = unsafe { IsWindowVisible(hwnd) };
                tracing::info!(delay_ms, visible, "Windows HWND visibility check");
                if visible == 0 {
                    force_show_and_focus_main_window("startup_watchdog");
                    egui_ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
                    egui_ctx.request_repaint();
                } else {
                    break;
                }
            }
        });
}

#[cfg(not(windows))]
pub fn spawn_windows_visibility_watchdog(_cc: &eframe::CreationContext<'_>) {}

/// Reject corrupted or Win32 minimized sentinel coordinates (`-32000`) when restoring positions.
#[must_use]
pub fn sanitize_window_pos(x: f32, y: f32) -> Option<[f32; 2]> {
    if !x.is_finite() || !y.is_finite() || x <= -10_000.0 || y <= -10_000.0 {
        return None;
    }
    Some([x, y])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_win32_minimized_sentinel_coordinates() {
        assert_eq!(sanitize_window_pos(-32000.0, -32000.0), None);
        assert_eq!(sanitize_window_pos(-10001.0, 100.0), None);
        assert_eq!(sanitize_window_pos(f32::NAN, 100.0), None);
        assert_eq!(sanitize_window_pos(120.0, 80.0), Some([120.0, 80.0]));
    }
}

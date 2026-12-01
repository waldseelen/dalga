//! Native Win32 visibility watchdog and window-coordinate sanity helpers (Spec Phase 4).
//!
//! On Windows 11 with `winit 0.30`, the initial `HWND` can remain `WS_VISIBLE = 0`, preventing
//! `App::update()` from ever firing. Arming a background `ShowWindowAsync` watchdog inside
//! `eframe::run_native`'s `CreationContext` closure guarantees the window becomes visible.

/// Spawn the native Win32 reveal watchdog from `eframe::CreationContext`.
#[cfg(windows)]
pub fn spawn_windows_visibility_watchdog(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsWindowVisible, SW_SHOW, SetForegroundWindow, ShowWindowAsync,
    };

    let hwnd_raw = cc.window_handle().ok().and_then(|h| match h.as_raw() {
        RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
        _ => None,
    });

    let Some(hwnd_val) = hwnd_raw else {
        tracing::warn!("Could not extract Win32 HWND from CreationContext");
        return;
    };

    tracing::info!(
        hwnd = format!("0x{:X}", hwnd_val),
        "Extracted native Win32 HWND"
    );
    let egui_ctx = cc.egui_ctx.clone();

    let _ = std::thread::Builder::new()
        .name("dalga-win-reveal".into())
        .spawn(move || {
            let hwnd = hwnd_val as windows_sys::Win32::Foundation::HWND;
            for delay_ms in [150u64, 350, 750] {
                std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                let visible = unsafe { IsWindowVisible(hwnd) };
                tracing::info!(delay_ms, visible, "Windows HWND visibility check");
                if visible == 0 {
                    tracing::warn!(
                        delay_ms,
                        "HWND stuck at WS_VISIBLE=0; forcing ShowWindowAsync(SW_SHOW)"
                    );
                    unsafe {
                        ShowWindowAsync(hwnd, SW_SHOW);
                        SetForegroundWindow(hwnd);
                    }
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

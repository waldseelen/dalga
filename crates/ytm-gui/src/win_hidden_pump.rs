//! Keeps the app running, and cheap, while its window is hidden to the tray on Windows.
//!
//! Windows sends no paint message to a hidden window, and `winit` turns only those into frames. So
//! a repaint request did nothing there (media keys, tray commands and the step to the next track
//! waited until the window was shown), while `eframe` busy-waited for the frame on a full core. A
//! posted `WM_PAINT` does reach `winit`; timers are kept here so `eframe` never waits for one.

use std::time::Duration;

use eframe::egui::Context;

/// Whether the main window was hidden to the tray and is still hidden: run the logic, draw nothing.
pub(crate) fn hidden() -> bool {
    #[cfg(windows)]
    return imp::hidden();
    #[cfg(not(windows))]
    false
}

/// Ask for a frame now, also when the window is hidden.
pub(crate) fn wake(ctx: &Context) {
    ctx.request_repaint();
    #[cfg(windows)]
    if imp::hidden() {
        imp::post_paint();
    }
}

/// `request_repaint_after` that also works while hidden.
pub(crate) fn repaint_after(ctx: &Context, after: Duration) {
    #[cfg(windows)]
    if imp::hidden() {
        imp::schedule(after);
        return;
    }
    ctx.request_repaint_after(after);
}

/// Tell the pump that the main window is now shown or hidden.
pub(crate) fn set_hidden(ctx: &Context, hidden: bool) {
    #[cfg(windows)]
    imp::set_hidden(ctx, hidden);
    #[cfg(not(windows))]
    let _ = (ctx, hidden);
}

/// A second window of ours (the Mini Player) is drawn by the main window's frame, and `eframe`
/// answers its paint request by asking the main window for one, which a hidden window never gets.
/// So watch it, and post that paint ourselves. Nothing runs until the window has something to draw.
pub(crate) fn follow_child(title: &str) {
    #[cfg(windows)]
    imp::follow_child(title);
    #[cfg(not(windows))]
    let _ = title;
}

/// Last step of a frame: egui often wants a second one right away.
pub(crate) fn end_frame(ctx: &Context) {
    #[cfg(windows)]
    if imp::hidden() && ctx.has_requested_repaint() {
        imp::post_paint();
    }
    #[cfg(not(windows))]
    let _ = ctx;
}

#[cfg(windows)]
mod imp {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use eframe::egui::{Context, ViewportId};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, PostMessageW, WM_NCDESTROY, WM_PAINT, WM_SIZE,
    };

    /// How often the pump looks for a due timer or a request from another thread.
    const CHECK: Duration = Duration::from_millis(250);

    static HIDDEN: AtomicBool = AtomicBool::new(false);
    static RUNNING: AtomicBool = AtomicBool::new(false);
    static NEXT_FRAME: Mutex<Option<Instant>> = Mutex::new(None);

    /// A second launch shows the window without telling us, hence the question to Windows.
    pub(super) fn hidden() -> bool {
        HIDDEN.load(Ordering::SeqCst) && !crate::win_reveal::is_main_window_visible()
    }

    pub(super) fn post_paint() {
        if let Some(hwnd) = crate::win_reveal::main_hwnd() {
            unsafe { PostMessageW(hwnd, WM_PAINT, 0, 0) };
        }
    }

    const CHILD_HOOK: usize = 1;

    pub(super) fn follow_child(title: &str) {
        let title = crate::process_util::to_wide_null(title);
        let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        // Fails for another process's window, and a second call changes nothing.
        if !hwnd.is_null() {
            unsafe { SetWindowSubclass(hwnd, Some(child_proc), CHILD_HOOK, 0) };
        }
    }

    /// Input, egui repaint requests and resizes all arrive as one of these two messages.
    fn needs_parent_frame(message: u32) -> bool {
        matches!(message, WM_PAINT | WM_SIZE)
    }

    unsafe extern "system" fn child_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if needs_parent_frame(message) && hidden() {
            post_paint();
        }
        if message == WM_NCDESTROY {
            unsafe { RemoveWindowSubclass(hwnd, Some(child_proc), CHILD_HOOK) };
        }
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }

    pub(super) fn schedule(after: Duration) {
        let at = Instant::now() + after;
        if let Ok(mut next) = NEXT_FRAME.lock() {
            *next = Some(next.map_or(at, |old| old.min(at)));
        }
    }

    fn take_due(next: &mut Option<Instant>, now: Instant) -> bool {
        next.take_if(|at| *at <= now).is_some()
    }

    pub(super) fn set_hidden(ctx: &Context, hidden: bool) {
        HIDDEN.store(hidden, Ordering::SeqCst);
        if !hidden || RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("dalga-hidden-pump".into())
            .spawn(move || pump(&ctx));
        if let Err(err) = spawned {
            RUNNING.store(false, Ordering::SeqCst);
            tracing::warn!(%err, "could not start the hidden-window pump");
        }
    }

    fn pump(ctx: &Context) {
        loop {
            std::thread::sleep(CHECK);
            if !hidden() {
                RUNNING.store(false, Ordering::SeqCst);
                // Hidden again in between: that call found this thread still running.
                if !hidden() || RUNNING.swap(true, Ordering::SeqCst) {
                    return;
                }
            }
            let due = NEXT_FRAME
                .lock()
                .is_ok_and(|mut next| take_due(&mut next, Instant::now()));
            if due || ctx.has_requested_repaint_for(&ViewportId::ROOT) {
                post_paint();
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_timer_fires_once_when_due() {
            let now = Instant::now();
            let mut next = Some(now + CHECK);
            assert!(!take_due(&mut next, now));
            assert!(take_due(&mut next, now + CHECK));
            assert!(!take_due(&mut next, now + CHECK));
        }
    }
}

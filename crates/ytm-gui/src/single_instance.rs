//! Single-instance guard on Windows via a named kernel mutex (`Local\DalgaSingleInstanceMutex`).
//!
//! When a second `dalga.exe` starts, it restores and focuses the existing Dalga window and exits
//! cleanly so two processes never contend for `dalga.sqlite`.

/// Guard that holds the OS single-instance mutex until the process exits.
pub struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: isize,
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(
                    self.handle as windows_sys::Win32::Foundation::HANDLE,
                );
            }
        }
    }
}

/// Acquire the single-instance lock, or activate the existing window and return `None`.
pub fn acquire_or_activate() -> Option<SingleInstanceGuard> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow,
        };

        let name = crate::process_util::to_wide_null("Local\\DalgaSingleInstanceMutex");
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            tracing::warn!("CreateMutexW returned null; continuing without single-instance lock");
            return Some(SingleInstanceGuard { handle: 0 });
        }
        let err = unsafe { GetLastError() };
        if err == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            let title = crate::process_util::to_wide_null(crate::brand::WINDOW_TITLE);
            let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
            if !hwnd.is_null() {
                unsafe {
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                tracing::info!(
                    hwnd = format!("0x{:X}", hwnd as usize),
                    "Another Dalga instance is already running; restored existing window and exiting."
                );
            } else {
                tracing::info!(
                    "Another Dalga instance is already running (window handle not found); exiting."
                );
            }
            return None;
        }
        tracing::info!("Single-instance mutex acquired");
        Some(SingleInstanceGuard {
            handle: handle as isize,
        })
    }

    #[cfg(not(windows))]
    {
        Some(SingleInstanceGuard {})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acquire_guard_succeeds_in_unit_test() {
        let guard = acquire_or_activate();
        assert!(guard.is_some());
    }
}

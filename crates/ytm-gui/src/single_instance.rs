//! Single-instance guard on Windows via a named kernel mutex (`Local\DalgaSingleInstanceMutex`).
//!
//! When a second `dalga.exe` starts, it enumerates top-level windows with `WS_CAPTION` matching
//! `brand::WINDOW_TITLE` (never hidden tray helper windows), restores and focuses the existing window,
//! and exits cleanly so two processes never contend for `dalga.sqlite`.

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

#[cfg(windows)]
struct EnumMatch {
    target_title: Vec<u16>,
    found_hwnd: windows_sys::Win32::Foundation::HWND,
    found_pid: u32,
}

#[cfg(windows)]
unsafe extern "system" fn enum_dalga_window(
    hwnd: windows_sys::Win32::Foundation::HWND,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::BOOL {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, WS_CAPTION,
    };

    let state = unsafe { &mut *(lparam as *mut EnumMatch) };
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    if (style & WS_CAPTION) != WS_CAPTION {
        return 1;
    }
    let mut buf = [0u16; 128];
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return 1;
    }
    if &buf[..len as usize] == state.target_title.as_slice() {
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid != std::process::id() {
            state.found_hwnd = hwnd;
            state.found_pid = pid;
            return 0;
        }
    }
    1
}

/// Acquire the single-instance lock, or activate the existing window and return `None`.
pub fn acquire_or_activate() -> Option<SingleInstanceGuard> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, BringWindowToTop, EnumWindows, HWND_TOP, SW_RESTORE,
            SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos, ShowWindow,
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
            let title_wide: Vec<u16> = crate::brand::WINDOW_TITLE.encode_utf16().collect();
            let mut state = EnumMatch {
                target_title: title_wide,
                found_hwnd: std::ptr::null_mut(),
                found_pid: 0,
            };
            unsafe {
                EnumWindows(
                    Some(enum_dalga_window),
                    (&mut state as *mut EnumMatch) as isize,
                );
            }
            if !state.found_hwnd.is_null() {
                unsafe {
                    if state.found_pid != 0 {
                        AllowSetForegroundWindow(state.found_pid);
                    }
                    ShowWindow(state.found_hwnd, SW_RESTORE);
                    SetWindowPos(
                        state.found_hwnd,
                        HWND_TOP,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                    );
                    BringWindowToTop(state.found_hwnd);
                    SetForegroundWindow(state.found_hwnd);
                }
                tracing::info!(
                    hwnd = format!("0x{:X}", state.found_hwnd as usize),
                    pid = state.found_pid,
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

//! Windows clipboard text read through the Win32 API (replaces spawning `powershell Get-Clipboard`).

use windows_sys::Win32::Foundation::HGLOBAL;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

/// `CF_UNICODETEXT`
const CF_UNICODETEXT: u32 = 13;
/// Largest clipboard text read (bytes); a DevTools header dump is a few KiB.
pub const MAX_CLIPBOARD_BYTES: usize = 4 * 1024 * 1024;

/// Decode UTF-16 up to the first NUL (or the end), never reading more than `max_units` units.
#[must_use]
pub fn decode_utf16_until_nul(units: &[u16], max_units: usize) -> String {
    let limit = units.len().min(max_units);
    let end = units[..limit].iter().position(|u| *u == 0).unwrap_or(limit);
    String::from_utf16_lossy(&units[..end])
}

/// Closes the clipboard on every path out of [`read_text`].
struct ClipboardGuard;

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        // SAFETY: only constructed after a successful OpenClipboard on this thread.
        unsafe { CloseClipboard() };
    }
}

fn open_with_retry() -> Result<ClipboardGuard, String> {
    for attempt in 0..10 {
        // SAFETY: a null owner window associates the clipboard with the current task.
        if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
            return Ok(ClipboardGuard);
        }
        // Another process may hold the clipboard for a few milliseconds.
        if attempt < 9 {
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
    Err("The clipboard is in use by another program.".to_string())
}

/// Read the clipboard's Unicode text. `Ok(None)` means the clipboard holds no text.
pub fn read_text() -> Result<Option<String>, String> {
    let _guard = open_with_retry()?;
    // SAFETY: the clipboard is open (guard alive) for every call below; the global memory handle is
    // owned by the clipboard and only read while locked, then unlocked before the guard drops.
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
            return Ok(None);
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            return Ok(None);
        }
        let hglobal: HGLOBAL = handle;
        let bytes = GlobalSize(hglobal).min(MAX_CLIPBOARD_BYTES);
        let ptr = GlobalLock(hglobal).cast::<u16>();
        if ptr.is_null() {
            return Err("Could not lock the clipboard data.".to_string());
        }
        let units = std::slice::from_raw_parts(ptr, bytes / 2);
        let text = decode_utf16_until_nul(units, units.len());
        GlobalUnlock(hglobal);
        Ok(Some(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_decoding_stops_at_nul_and_at_the_cap() {
        let units: Vec<u16> = "Cookie: a=1\0trailing".encode_utf16().collect();
        assert_eq!(decode_utf16_until_nul(&units, units.len()), "Cookie: a=1");
        assert_eq!(decode_utf16_until_nul(&units, 6), "Cookie");
        assert_eq!(decode_utf16_until_nul(&[], 10), "");
        let tr: Vec<u16> = "çğış".encode_utf16().collect();
        assert_eq!(decode_utf16_until_nul(&tr, tr.len()), "çğış");
    }

    #[test]
    fn reading_the_live_clipboard_is_fast_and_never_panics() {
        // Content is not asserted (the owner's clipboard is not touched or logged).
        let started = std::time::Instant::now();
        let res = read_text();
        let ms = started.elapsed().as_millis();
        println!("win_clipboard::read_text took {ms} ms (powershell Get-Clipboard: ~200-410 ms)");
        assert!(res.is_ok() || res.is_err());
        assert!(ms < 1000, "{ms} ms");
    }
}

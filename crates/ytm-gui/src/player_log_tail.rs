//! Tail of the mpv log file, used to classify playback and spawn failures.

use std::path::Path;

pub(crate) fn read_mpv_log_tail(log_path: &Path) -> String {
    let Ok(bytes) = std::fs::read(log_path) else {
        return String::new();
    };
    let start = bytes.len().saturating_sub(4096);
    String::from_utf8_lossy(&bytes[start..]).into_owned()
}

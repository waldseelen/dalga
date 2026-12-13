//! Bounded process shutdown: once the user quits, the window is hidden at once and a watchdog
//! guarantees the process exits within [`EXIT_DEADLINE`] even when a teardown step hangs.
//!
//! Without the deadline a stuck teardown (mpv IPC, a blocking worker, a driver call) leaves a
//! painted but unresponsive window behind: the exact "the X button does nothing" symptom.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Longest a quit may take after the window was asked to close.
pub const EXIT_DEADLINE: Duration = Duration::from_secs(5);

static ARMED: AtomicBool = AtomicBool::new(false);

/// Start the hard-exit watchdog for this process. Returns `true` only on the first call, so a
/// second close request while the first is still in flight neither re-arms nor delays it.
pub fn arm_exit_deadline() -> bool {
    arm_with(&ARMED, EXIT_DEADLINE, hard_exit)
}

pub(crate) fn arm_with<F>(armed: &'static AtomicBool, deadline: Duration, on_expire: F) -> bool
where
    F: FnOnce() + Send + 'static,
{
    if armed.swap(true, Ordering::SeqCst) {
        return false;
    }
    let spawned = std::thread::Builder::new()
        .name("dalga-exit-deadline".into())
        .spawn(move || {
            std::thread::sleep(deadline);
            on_expire();
        });
    if spawned.is_err() {
        // Could not start the watchdog: allow a later close request to try again.
        armed.store(false, Ordering::SeqCst);
        return false;
    }
    true
}

fn hard_exit() {
    tracing::warn!(
        deadline_secs = EXIT_DEADLINE.as_secs(),
        "Shutdown deadline reached; terminating child processes and exiting"
    );
    kill_child_processes();
    // mpv is also in a kill-on-close job object, so it dies with the process either way.
    std::process::exit(0);
}

/// Terminate every direct child of this process (mpv, yt-dlp, ffmpeg) by pid.
#[cfg(windows)]
fn kill_child_processes() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};

    let me = std::process::id();
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap as isize == -1 {
        return;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut more = unsafe { Process32FirstW(snap, &mut entry) } != 0;
    while more {
        if entry.th32ParentProcessID == me && entry.th32ProcessID != me {
            let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, entry.th32ProcessID) };
            if !handle.is_null() {
                unsafe {
                    TerminateProcess(handle, 1);
                    CloseHandle(handle);
                }
            }
        }
        more = unsafe { Process32NextW(snap, &mut entry) } != 0;
    }
    unsafe { CloseHandle(snap) };
}

#[cfg(not(windows))]
fn kill_child_processes() {}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;
    use std::time::Instant;

    use super::*;

    #[test]
    fn deadline_fires_once_after_the_deadline_and_a_second_arm_is_ignored() {
        static ARMED_T: AtomicBool = AtomicBool::new(false);
        let fired = Arc::new(AtomicUsize::new(0));
        let f1 = Arc::clone(&fired);
        let start = Instant::now();
        assert!(arm_with(&ARMED_T, Duration::from_millis(80), move || {
            f1.fetch_add(1, Ordering::SeqCst);
        }));
        // A repeated close request while the first is in flight must not re-arm.
        let f2 = Arc::clone(&fired);
        assert!(!arm_with(&ARMED_T, Duration::from_millis(1), move || {
            f2.fetch_add(10, Ordering::SeqCst);
        }));
        assert_eq!(fired.load(Ordering::SeqCst), 0, "must not fire early");
        while fired.load(Ordering::SeqCst) == 0 && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(fired.load(Ordering::SeqCst), 1);
        assert!(start.elapsed() >= Duration::from_millis(80));
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(fired.load(Ordering::SeqCst), 1, "second arm never fires");
    }

    #[test]
    fn production_deadline_is_a_few_seconds() {
        assert!(
            EXIT_DEADLINE >= Duration::from_secs(2) && EXIT_DEADLINE <= Duration::from_secs(10)
        );
    }
}

//! Single entry point for spawning child processes without flashing Windows console windows.

use std::ffi::OsStr;
use std::process::Stdio;

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Build a `std::process::Command` with `Stdio::null()` stdin and `CREATE_NO_WINDOW` on Windows.
pub fn silent_std_command<S: AsRef<OsStr>>(program: S) -> std::process::Command {
    let mut cmd = std::process::Command::new(program);
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Why [`run_bounded`] gave up.
#[derive(Debug)]
pub enum BoundedRunError {
    Spawn(std::io::Error),
    TimedOut,
    Cancelled,
}

/// Run `cmd` to completion, but kill it when `timeout` passes or `cancel` turns true.
///
/// stdout/stderr are drained on helper threads so a chatty child cannot block on a full pipe; the
/// child is always killed and reaped on the error paths (no orphan processes). On Windows the
/// processes it started end with it: `yt-dlp.exe` does its work in a second one.
pub fn run_bounded(
    mut cmd: std::process::Command,
    timeout: std::time::Duration,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<std::process::Output, BoundedRunError> {
    use std::io::Read;
    use std::sync::atomic::Ordering;
    use std::time::Instant;

    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(BoundedRunError::Spawn)?;
    #[cfg(windows)]
    let job = WinJobObject::attach_child(&child);
    fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.by_ref().take(1 << 20).read_to_end(&mut buf);
            }
            buf
        })
    }
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Ok(std::process::Output {
                    status,
                    stdout: out.join().unwrap_or_default(),
                    stderr: err.join().unwrap_or_default(),
                });
            }
            Ok(None) => {}
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(BoundedRunError::Spawn(e));
            }
        }
        let stop = if cancel.load(Ordering::Relaxed) {
            Some(BoundedRunError::Cancelled)
        } else if Instant::now() >= deadline {
            Some(BoundedRunError::TimedOut)
        } else {
            None
        };
        if let Some(reason) = stop {
            // Before the joins: a surviving grandchild would keep the pipes open.
            #[cfg(windows)]
            drop(job);
            let _ = child.kill();
            let _ = child.wait();
            let _ = out.join();
            let _ = err.join();
            return Err(reason);
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

/// Build a `tokio::process::Command` with `Stdio::null()` stdin and `CREATE_NO_WINDOW` on Windows.
pub fn silent_tokio_command<S: AsRef<OsStr>>(program: S) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(program);
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[cfg(windows)]
pub fn to_wide_null(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Open a URL with the Windows Shell (`ShellExecuteW`) without spawning `cmd /c start`.
#[cfg(windows)]
pub fn open_url_shell(url: &str) -> std::io::Result<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb = to_wide_null("open");
    let target = to_wide_null(url);
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (rc as isize) > 32 {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "ShellExecuteW failed with code {}",
            rc as isize
        )))
    }
}

/// Win32 Job Object handle configured with `KILL_ON_JOB_CLOSE` so `mpv.exe` never orphans.
#[cfg(windows)]
pub struct WinJobObject(isize);

#[cfg(windows)]
impl WinJobObject {
    /// Attach `child` to a fresh Job Object that kills the child whenever this guard or Dalga exits.
    pub fn attach_child(child: &std::process::Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        Self::attach_handle(child.as_raw_handle())
    }

    /// Same guard for a tokio child; `None` also when it has already been reaped.
    pub fn attach_tokio_child(child: &tokio::process::Child) -> Option<Self> {
        Self::attach_handle(child.raw_handle()?)
    }

    fn attach_handle(proc_handle: std::os::windows::io::RawHandle) -> Option<Self> {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            SetInformationJobObject,
        };

        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return None;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok_set = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if ok_set == 0 {
            unsafe { CloseHandle(job) };
            return None;
        }
        let ok_assign = unsafe { AssignProcessToJobObject(job, proc_handle) };
        if ok_assign == 0 {
            unsafe { CloseHandle(job) };
            return None;
        }
        Some(Self(job as isize))
    }
}

#[cfg(windows)]
impl Drop for WinJobObject {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(
                    self.0 as windows_sys::Win32::Foundation::HANDLE,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_command_builders_construct_without_panicking() {
        let std_cmd = silent_std_command("echo");
        assert_eq!(std_cmd.get_program(), "echo");
        let tokio_cmd = silent_tokio_command("echo");
        assert_eq!(tokio_cmd.as_std().get_program(), "echo");
    }

    fn sleeper() -> std::process::Command {
        // A child that outlives every test deadline, using only tools present on the host.
        #[cfg(windows)]
        let mut cmd = silent_std_command("ping");
        #[cfg(windows)]
        cmd.args(["-n", "30", "127.0.0.1"]);
        #[cfg(not(windows))]
        let mut cmd = silent_std_command("sleep");
        #[cfg(not(windows))]
        cmd.arg("30");
        cmd
    }

    #[test]
    fn run_bounded_kills_a_child_that_outlives_the_deadline() {
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let started = std::time::Instant::now();
        let res = run_bounded(sleeper(), std::time::Duration::from_millis(300), &cancel);
        assert!(matches!(res, Err(BoundedRunError::TimedOut)), "{res:?}");
        // Before the bound a hung yt-dlp blocked its thread for the child's full lifetime (30 s here).
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
    }

    /// `yt-dlp.exe` does its work in a second process that inherits the output pipes.
    #[cfg(windows)]
    #[test]
    fn cancelling_also_ends_the_processes_the_child_started() {
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let later = std::sync::Arc::clone(&cancel);
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(500));
            later.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let mut cmd = silent_std_command("cmd");
        cmd.args(["/C", "ping -n 30 127.0.0.1"]);
        let started = std::time::Instant::now();
        let res = run_bounded(cmd, std::time::Duration::from_secs(20), &cancel);
        assert!(matches!(res, Err(BoundedRunError::Cancelled)), "{res:?}");
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn run_bounded_stops_when_cancelled() {
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let res = run_bounded(sleeper(), std::time::Duration::from_secs(20), &cancel);
        assert!(matches!(res, Err(BoundedRunError::Cancelled)), "{res:?}");
    }

    #[test]
    fn run_bounded_returns_output_of_a_finished_child() {
        let cancel = std::sync::atomic::AtomicBool::new(false);
        #[cfg(windows)]
        let cmd = {
            let mut c = silent_std_command("cmd");
            c.args(["/C", "echo", "hello"]);
            c
        };
        #[cfg(not(windows))]
        let cmd = {
            let mut c = silent_std_command("echo");
            c.arg("hello");
            c
        };
        let out = run_bounded(cmd, std::time::Duration::from_secs(10), &cancel).expect("ran");
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("hello"));
    }
}

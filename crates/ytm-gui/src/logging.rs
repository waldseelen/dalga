//! Portable, line-flushed file logging and fatal-crash reporting for the GUI.
//!
//! Writes `dalga.log` next to `dalga.exe` (falling back to `%LOCALAPPDATA%\dalga\logs`
//! when the executable directory is read-only), flushes on every write so nothing is lost
//! on an abrupt kill, and mirrors panics / fatal errors to `dalga-crash.log` plus a native
//! Windows message box.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use tracing_subscriber::EnvFilter;

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
const DEFAULT_FILTER: &str =
    "info,dalga=debug,ytm_gui=debug,ytm_core=info,ytm_store=info,eframe=info,winit=info";

/// A `Write` impl that flushes the underlying file after every `write` call.
#[derive(Clone)]
pub struct SyncFlushFileWriter(Arc<Mutex<File>>);

impl Write for SyncFlushFileWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut f = self.0.lock().map_err(|_| io::Error::other("log mutex"))?;
        let n = f.write(buf)?;
        f.flush()?;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0
            .lock()
            .map_err(|_| io::Error::other("log mutex"))?
            .flush()
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for SyncFlushFileWriter {
    type Writer = SyncFlushFileWriter;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Resolved log + crash paths plus the shared append handle.
#[derive(Clone)]
pub struct LogPaths {
    pub log: PathBuf,
    pub crash: PathBuf,
    file: Arc<Mutex<File>>,
}

static LOG: OnceLock<LogPaths> = OnceLock::new();

/// Resolve the log directory, preferring `<exe_dir>` and falling back to
/// `%LOCALAPPDATA%\dalga\logs` (or `~/.local/state/dalga/logs`) when read-only.
fn resolve_log_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return dir.to_path_buf();
    }
    if let Some(dirs) = directories::ProjectDirs::from("", "", "dalga") {
        let base = dirs.data_local_dir().join("logs");
        let _ = std::fs::create_dir_all(&base);
        return base;
    }
    std::env::temp_dir().join("dalga-logs")
}

fn open_log_file(dir: &Path) -> Option<(PathBuf, File)> {
    let path = dir.join("dalga.log");
    // Rotate when oversized.
    if let Ok(meta) = std::fs::metadata(&path)
        && meta.len() > MAX_LOG_BYTES
    {
        let _ = std::fs::rename(&path, dir.join("dalga.log.old"));
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok()?;
    Some((path, file))
}

/// Initialize file logging and the tracing subscriber. Safe to call exactly once at startup.
pub fn init() -> LogPaths {
    let primary = resolve_log_dir();
    let (log_path, file) = open_log_file(&primary).unwrap_or_else(|| {
        // Primary exe dir was read-only: fall back to the OS data dir.
        let fallback = directories::ProjectDirs::from("", "", "dalga")
            .map(|d| d.data_local_dir().join("logs"))
            .unwrap_or_else(|| std::env::temp_dir().join("dalga-logs"));
        let _ = std::fs::create_dir_all(&fallback);
        open_log_file(&fallback).expect("open dalga.log in fallback dir")
    });
    let crash_path = log_path.with_file_name("dalga-crash.log");
    let file = Arc::new(Mutex::new(file));
    let paths = LogPaths {
        log: log_path.clone(),
        crash: crash_path,
        file: Arc::clone(&file),
    };
    let _ = LOG.set(paths.clone());

    install_subscriber(SyncFlushFileWriter(file));
    write_session_banner(&paths);
    paths
}

fn install_subscriber(writer: SyncFlushFileWriter) {
    use tracing_subscriber::layer::Layer as _;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(DEFAULT_FILTER))
        .unwrap_or_else(|_| EnvFilter::new("info"));
    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(writer)
        .with_ansi(false)
        .with_filter(filter.clone());

    let registry = tracing_subscriber::registry().with(file_layer);

    #[cfg(any(debug_assertions, not(target_os = "windows")))]
    let registry = registry.with(
        tracing_subscriber::fmt::layer()
            .with_writer(io::stderr)
            .with_filter(filter),
    );

    registry.init();
}

fn write_session_banner(paths: &LogPaths) {
    let exe = std::env::current_exe().unwrap_or_default();
    let cwd = std::env::current_dir().unwrap_or_default();
    let ts = chrono::Utc::now().to_rfc3339();
    let banner = format!(
        "========================================================================\n\
         DALGA SESSION START | version={} | pid={} | ts={}\n\
         exe={} | cwd={} | log_path={} | os={}/{}\n\
         ========================================================================\n",
        env!("CARGO_PKG_VERSION"),
        std::process::id(),
        ts,
        exe.display(),
        cwd.display(),
        paths.log.display(),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    append_line(paths, &banner);
    tracing::info!("logging initialized");
}

fn append_line(paths: &LogPaths, text: &str) {
    if let Ok(mut f) = paths.file.lock() {
        let _ = f.write_all(text.as_bytes());
        let _ = f.flush();
    }
}

/// Append a fatal report to both `dalga.log` and `dalga-crash.log`, then show a message box.
pub fn fatal(message: &str) {
    let ts = chrono::Utc::now().to_rfc3339();
    let report = format!("[{ts}] {message}\n");
    if let Some(paths) = LOG.get() {
        append_line(paths, &report);
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&paths.crash)
        {
            let _ = f.write_all(report.as_bytes());
            let _ = f.flush();
        }
        show_error_box(message, &paths.crash);
    } else {
        let _ = std::fs::write(std::env::temp_dir().join("dalga-crash.log"), &report);
    }
}

/// Install a panic hook that records the full report and shows the crash dialog.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "<non-string panic>".to_string());
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown>".to_string());
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("<unnamed>").to_string();
        let backtrace = std::backtrace::Backtrace::force_capture();
        fatal(&format!(
            "PANIC\n  thread: {thread_name}\n  message: {payload}\n  location: {location}\n  backtrace:\n{backtrace}"
        ));
    }));
}

#[cfg(target_os = "windows")]
fn show_error_box(message: &str, crash_path: &Path) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let body = format!(
        "{message}\n\nCrash report written to:\n{}",
        crash_path.display()
    );
    let title = wide("Dalga - Fatal Error");
    let text = wide(&body);
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn show_error_box(_message: &str, _crash_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_flush_writer_writes_and_flushes() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let path = tmp.path().join("dalga.log");
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .expect("open");
        let mut w = SyncFlushFileWriter(Arc::new(Mutex::new(file)));
        writeln!(w, "hello").expect("write");
        let body = std::fs::read_to_string(&path).expect("read");
        assert_eq!(body, "hello\n");
    }
}

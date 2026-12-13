//! Portable, line-flushed file logging, bounded live ring buffer, and fatal-crash reporting.
//!
//! Log directory priority:
//! 1. User-configured `custom_log_dir` in `config.toml` (for Windows/Linux maintenance)
//! 2. `<exe_dir>` next to `dalga.exe`
//! 3. `%LOCALAPPDATA%\dalga\logs` (or `~/.local/share/dalga/logs`) when `<exe_dir>` is read-only.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use tracing_subscriber::EnvFilter;

use crate::log_ring::RingBuffer;

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
const DEFAULT_FILTER: &str =
    "info,dalga=debug,ytm_gui=debug,ytm_core=info,ytm_store=info,eframe=info,winit=info";

/// A `Write` impl that flushes the underlying file after every write and mirrors lines into
/// a bounded in-memory ring buffer so Settings -> Logs reads live logs with zero UI disk I/O.
#[derive(Clone)]
pub struct SyncFlushFileWriter {
    file: Arc<Mutex<File>>,
    ring: Arc<Mutex<RingBuffer>>,
}

impl SyncFlushFileWriter {
    fn push_ring(&self, buf: &[u8]) {
        let text = String::from_utf8_lossy(buf);
        if let Ok(mut ring) = self.ring.lock() {
            ring.push_str(&text);
        }
    }
}

impl Write for SyncFlushFileWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // Secrets must never reach disk or the live ring: redact every event before it is written.
        let text = String::from_utf8_lossy(buf);
        let clean = ytm_core::redact_secrets(&text);
        let mut f = self
            .file
            .lock()
            .map_err(|_| io::Error::other("log mutex"))?;
        f.write_all(clean.as_bytes())?;
        f.flush()?;
        drop(f);
        self.push_ring(clean.as_bytes());
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file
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

/// Resolved log + crash paths plus shared append handle and live line ring buffer.
#[derive(Clone)]
pub struct LogPaths {
    pub log: PathBuf,
    pub crash: PathBuf,
    file: Arc<Mutex<File>>,
    ring: Arc<Mutex<RingBuffer>>,
}

static LOG: OnceLock<LogPaths> = OnceLock::new();

/// Return active `(dalga.log, dalga-crash.log)` paths if logging has been initialized.
#[must_use]
pub fn active_paths() -> Option<(PathBuf, PathBuf)> {
    LOG.get().map(|p| (p.log.clone(), p.crash.clone()))
}

/// Snapshot the most recent runtime log lines from memory (zero disk I/O).
#[must_use]
pub fn recent_log_lines() -> Vec<String> {
    LOG.get()
        .and_then(|p| {
            p.ring
                .lock()
                .ok()
                .map(|r| r.lines.iter().cloned().collect())
        })
        .unwrap_or_default()
}

fn read_configured_log_dir() -> Option<PathBuf> {
    let paths = ytm_store::AppPaths::from_project_dirs().ok()?;
    let raw = std::fs::read_to_string(paths.config_file()).ok()?;
    let val: toml::Value = toml::from_str(&raw).ok()?;
    let dir = val.get("custom_log_dir")?.as_str()?.trim();
    (!dir.is_empty()).then(|| PathBuf::from(dir))
}

fn open_log_file(dir: &Path) -> Option<(PathBuf, File)> {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("dalga.log");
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
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(custom) = read_configured_log_dir() {
        candidates.push(custom);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.to_path_buf());
    }
    if let Some(dirs) = directories::ProjectDirs::from("", "", "dalga") {
        candidates.push(dirs.data_local_dir().join("logs"));
    }
    candidates.push(std::env::temp_dir().join("dalga-logs"));

    let (log_path, file) = candidates
        .iter()
        .find_map(|dir| open_log_file(dir))
        .expect("open dalga.log in any candidate dir");
    let crash_path = log_path.with_file_name("dalga-crash.log");
    let file = Arc::new(Mutex::new(file));
    let ring = Arc::new(Mutex::new(RingBuffer::new()));
    let paths = LogPaths {
        log: log_path,
        crash: crash_path,
        file: Arc::clone(&file),
        ring: Arc::clone(&ring),
    };
    let _ = LOG.set(paths.clone());

    install_subscriber(SyncFlushFileWriter { file, ring });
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
            .with_writer(crate::log_redact::RedactingStderr)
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
    if let Ok(mut ring) = paths.ring.lock() {
        ring.push_str(text);
    }
}

/// Export a timestamped maintenance diagnostic log bundle into `target_dir` (off UI thread).
pub fn export_maintenance_bundle(target_dir: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(target_dir)?;
    let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let out_path = target_dir.join(format!("dalga-diag-{ts}.log"));
    let mut body = format!(
        "Dalga Maintenance Diagnostic Bundle\n\
         version: {}\n\
         os: {}/{}\n\
         exported_at: {}\n\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        chrono::Utc::now().to_rfc3339(),
    );
    if let Some((log_path, crash_path)) = active_paths() {
        body.push_str(&format!("active_log: {}\n", log_path.display()));
        if let Ok(text) = std::fs::read_to_string(&log_path) {
            body.push_str("\n--- dalga.log ---\n");
            body.push_str(&ytm_core::redact_secrets(&text));
        }
        if let Ok(crash) = std::fs::read_to_string(&crash_path) {
            body.push_str("\n--- dalga-crash.log ---\n");
            body.push_str(&ytm_core::redact_secrets(&crash));
        }
    } else {
        body.push_str("\n--- memory ring ---\n");
        for line in recent_log_lines() {
            body.push_str(&ytm_core::redact_secrets(&line));
            body.push('\n');
        }
    }
    std::fs::write(&out_path, body)?;
    Ok(out_path)
}

/// Append a fatal report to both `dalga.log` and `dalga-crash.log`, then show a message box.
pub fn fatal(message: &str) {
    let ts = chrono::Utc::now().to_rfc3339();
    let report = format!("[{ts}] {}\n", ytm_core::redact_secrets(message));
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
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let body = format!(
        "{message}\n\nCrash report written to:\n{}",
        crash_path.display()
    );
    let title = crate::process_util::to_wide_null("Dalga - Fatal Error");
    let text = crate::process_util::to_wide_null(&body);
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
    use crate::log_ring::MAX_RING_LINES;

    #[test]
    fn sync_flush_writer_flushes_and_caps_ring_buffer() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let path = tmp.path().join("dalga.log");
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .expect("open");
        let ring = Arc::new(Mutex::new(RingBuffer::new()));
        let mut w = SyncFlushFileWriter {
            file: Arc::new(Mutex::new(file)),
            ring: Arc::clone(&ring),
        };
        for i in 0..(MAX_RING_LINES + 25) {
            writeln!(w, "line-{i}").expect("write");
        }
        let captured = ring.lock().unwrap();
        assert_eq!(captured.lines.len(), MAX_RING_LINES);
        assert_eq!(captured.lines.back().map(String::as_str), Some("line-324"));
    }

    #[test]
    fn export_maintenance_bundle_writes_diagnostic_file() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let out = export_maintenance_bundle(tmp.path()).expect("export");
        assert!(out.is_file());
        let text = std::fs::read_to_string(&out).expect("read");
        assert!(text.contains("Dalga Maintenance Diagnostic Bundle"));
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn writer_redacts_cookie_values_before_disk_and_ring() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("t.log");
        let file = Arc::new(Mutex::new(File::create(&path).expect("create")));
        let ring = Arc::new(Mutex::new(RingBuffer::new()));
        let mut w = SyncFlushFileWriter {
            file,
            ring: Arc::clone(&ring),
        };
        let line = "WARN yt-dlp stderr: Cookie: SAPISID=abc123secret; HSID=zzz999\n";
        assert_eq!(w.write(line.as_bytes()).expect("write"), line.len());
        let disk = std::fs::read_to_string(&path).expect("read");
        assert!(
            !disk.contains("abc123secret") && !disk.contains("zzz999"),
            "{disk}"
        );
        let ring_text = ring
            .lock()
            .expect("ring")
            .lines
            .iter()
            .cloned()
            .collect::<String>();
        assert!(!ring_text.contains("abc123secret"), "{ring_text}");
    }
}

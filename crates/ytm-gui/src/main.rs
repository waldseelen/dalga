#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::OpenOptions;
use std::io::Write;

use anyhow::Result;

fn log_fatal_error(msg: &str) {
    if let Ok(paths) = ytm_store::AppPaths::from_project_dirs() {
        let _ = std::fs::create_dir_all(paths.data_dir());
        let log_path = paths.data_dir().join("crash.log");
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path) {
            let ts = chrono::Utc::now().to_rfc3339();
            let _ = writeln!(f, "[{ts}] {msg}");
        }
    }
}

fn main() -> Result<()> {
    std::panic::set_hook(Box::new(|info| {
        log_fatal_error(&format!("PANIC: {info}"));
    }));
    if let Err(err) = ytm_gui::run() {
        log_fatal_error(&format!("FATAL: {err:#}"));
        return Err(err);
    }
    Ok(())
}

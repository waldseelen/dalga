#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::Result;

fn main() -> Result<()> {
    // Line-flushed portable logging + panic hook must be the very first thing.
    let _log = ytm_gui::logging::init();
    ytm_gui::logging::install_panic_hook();

    // The screenshot build shows seeded demo data only, so it may run beside a real Dalga.
    #[cfg(not(feature = "screenshot-harness"))]
    let Some(_instance_guard) = ytm_gui::single_instance::acquire_or_activate() else {
        return Ok(());
    };

    if let Err(err) = ytm_gui::run() {
        ytm_gui::logging::fatal(&format!("FATAL: {err:#}"));
        return Err(err);
    }
    Ok(())
}

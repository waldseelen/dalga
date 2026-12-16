//! Settings diagnostic sub-tabs: embedded Changelog/Version viewer and live Runtime Logs
//! with Windows/Linux maintenance log folder configuration and one-click diagnostic export.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use eframe::egui::{self, RichText, ScrollArea};

use crate::i18n::{Key, ResolvedLang, tr};
use crate::state::{GuiAppConfig, WorkerCmd};

const EMBEDDED_CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");

/// Active sub-tab inside the Settings view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsSubTab {
    #[default]
    General,
    Changelog,
    Logs,
}

/// Render the embedded Changelog & Version sub-tab (zero disk I/O).
pub fn render_changelog_tab(ui: &mut egui::Ui, lang: ResolvedLang) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "{}: Dalga v{}",
            tr(lang, Key::SettingsVersionLabel),
            env!("CARGO_PKG_VERSION")
        ));
        ui.separator();
        ui.small(format!(
            "OS: {}/{}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
    });
    ui.add_space(6.0);
    ui.separator();

    ScrollArea::vertical()
        .id_salt("settings_changelog_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for line in EMBEDDED_CHANGELOG.lines() {
                let trimmed = line.trim_end();
                if let Some(h) = trimmed.strip_prefix("## ") {
                    ui.add_space(8.0);
                    ui.label(crate::fonts::semibold(h).strong().size(15.0));
                } else if let Some(h) = trimmed.strip_prefix("### ") {
                    ui.add_space(4.0);
                    ui.label(
                        crate::fonts::semibold(h)
                            .strong()
                            .color(ui.visuals().selection.stroke.color),
                    );
                } else if let Some(h) = trimmed.strip_prefix("# ") {
                    ui.heading(h);
                } else if trimmed.is_empty() {
                    ui.add_space(3.0);
                } else {
                    ui.label(trimmed);
                }
            }
        });
}

/// Render the live Runtime Logs & Maintenance export sub-tab (zero UI-thread disk I/O).
pub fn render_logs_tab(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    cfg: &mut GuiAppConfig,
    cmd_tx: &Sender<WorkerCmd>,
) {
    let active_paths = crate::logging::active_paths();
    let lines = crate::logging::recent_log_lines();

    if let Some((log_path, crash_path)) = &active_paths {
        ui.horizontal_wrapped(|ui| {
            ui.small(format!("{}:", tr(lang, Key::SettingsActiveLogPath)));
            ui.label(
                RichText::new(log_path.display().to_string())
                    .small()
                    .monospace(),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.small(format!("{}:", tr(lang, Key::SettingsCrashLogPath)));
            ui.label(
                RichText::new(crash_path.display().to_string())
                    .small()
                    .monospace(),
            );
        });
    }

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr(lang, Key::SettingsCopyLogs)).clicked() {
            ui.ctx().copy_text(lines.join("\n"));
        }
        if let Some((log_path, _)) = &active_paths
            && let Some(dir) = log_path.parent()
            && ui.button(tr(lang, Key::SettingsOpenLogFolder)).clicked()
        {
            let _ = crate::browser_launch::open_url_in_browser(&dir.to_string_lossy(), None);
        }
    });

    ui.add_space(6.0);
    ui.separator();
    ui.label(crate::fonts::semibold(tr(lang, Key::SettingsMaintDirLabel)).strong());
    let mut dir_buf = cfg.custom_log_dir.clone().unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        if ui
            .add(
                egui::TextEdit::singleline(&mut dir_buf)
                    .hint_text(tr(lang, Key::SettingsMaintDirHint))
                    .desired_width(340.0),
            )
            .changed()
        {
            let trimmed = dir_buf.trim();
            cfg.custom_log_dir = (!trimmed.is_empty()).then(|| trimmed.to_string());
        }
        if ui.button(tr(lang, Key::SettingsSave)).clicked() {
            let _ = cmd_tx.send(WorkerCmd::UpdateGuiConfig(cfg.clone()));
        }
        if ui.button(tr(lang, Key::SettingsExportLogBtn)).clicked() {
            let target_dir = cfg
                .custom_log_dir
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .or_else(|| {
                    active_paths
                        .as_ref()
                        .and_then(|(p, _)| p.parent().map(PathBuf::from))
                })
                .unwrap_or_else(std::env::temp_dir);
            let _ = cmd_tx.send(WorkerCmd::ExportMaintenanceLog { target_dir });
        }
    });

    ui.add_space(6.0);
    ui.separator();

    if lines.is_empty() {
        ui.label(
            RichText::new(tr(lang, Key::SettingsLogsEmpty)).color(ui.visuals().weak_text_color()),
        );
        return;
    }

    ScrollArea::vertical()
        .id_salt("settings_runtime_logs_scroll")
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show_rows(ui, 16.0, lines.len(), |ui, range| {
            for idx in range {
                ui.add(egui::Label::new(RichText::new(&lines[idx]).small().monospace()).truncate());
            }
        });
}

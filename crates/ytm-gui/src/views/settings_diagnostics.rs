//! Settings diagnostic sections: live Runtime Logs (with maintenance export) and embedded
//! Changelog / Version info (zero UI-thread disk I/O).

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use eframe::egui::{self, RichText, ScrollArea};

use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::state::{GuiAppConfig, WorkerCmd};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_frame::{setting_row, status_notice};

const EMBEDDED_CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");

/// Active sub-tab enum kept exported for compatibility with legacy callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsSubTab {
    #[default]
    General,
    Changelog,
    Logs,
}

/// Render the embedded Changelog & Version section inline (zero disk I/O).
pub(crate) fn render_changelog_section(ui: &mut egui::Ui, lang: ResolvedLang, pal: &Palette) {
    setting_row(
        ui,
        pal,
        tr(lang, Key::SettingsVersionLabel),
        Some(&format!(
            "OS: {}/{}",
            std::env::consts::OS,
            std::env::consts::ARCH
        )),
        |ui| {
            ui.label(
                RichText::new(format!("Dalga v{}", env!("CARGO_PKG_VERSION")))
                    .color(pal.text_primary),
            );
        },
    );
    egui::CollapsingHeader::new(tr(lang, Key::SettingsTabChangelog))
        .id_salt("settings_changelog_disclosure")
        .default_open(false)
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("settings_changelog_scroll")
                .max_height(260.0)
                .show(ui, |ui| {
                    render_changelog_lines(ui, pal);
                });
        });
}

/// Render the embedded Changelog & Version sub-tab (legacy entry point).
pub fn render_changelog_tab(ui: &mut egui::Ui, lang: ResolvedLang) {
    let pal = crate::views::tool_frame::current_palette(ui);
    render_changelog_section(ui, lang, &pal);
}

fn render_changelog_lines(ui: &mut egui::Ui, pal: &Palette) {
    for line in EMBEDDED_CHANGELOG.lines() {
        let trimmed = line.trim_end();
        if let Some(h) = trimmed.strip_prefix("## ") {
            ui.add_space(tokens::SPACE_MD);
            ui.label(
                RichText::new(h)
                    .font(egui::FontId::new(
                        tokens::FONT_BODY,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            );
        } else if let Some(h) = trimmed.strip_prefix("### ") {
            ui.add_space(tokens::SPACE_XS);
            ui.label(RichText::new(h).small().color(pal.text_muted));
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            ui.label(
                RichText::new(h)
                    .font(egui::FontId::new(
                        tokens::FONT_SECTION,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            );
        } else if trimmed.is_empty() {
            ui.add_space(tokens::SPACE_XS);
        } else {
            ui.add(egui::Label::new(RichText::new(trimmed).small().color(pal.text_muted)).wrap());
        }
    }
}

/// Render the live Runtime Logs & Maintenance export section inline (zero UI-thread disk I/O).
pub(crate) fn render_logs_section(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    cfg: &mut GuiAppConfig,
    cmd_tx: &Sender<WorkerCmd>,
) {
    let active_paths = crate::logging::active_paths();
    let lines = crate::logging::recent_log_lines();

    let mut dir_buf = cfg.custom_log_dir.clone().unwrap_or_default();
    setting_row(
        ui,
        pal,
        tr(lang, Key::SettingsMaintDirLabel),
        Some(tr(lang, Key::SettingsMaintDirHint)),
        |ui| {
            let w = ui.available_width().clamp(120.0, 220.0);
            if ui
                .add(
                    egui::TextEdit::singleline(&mut dir_buf)
                        .id_salt("settings_custom_log_dir")
                        .hint_text(tr(lang, Key::SettingsMaintDirHint))
                        .desired_width(w),
                )
                .changed()
            {
                let trimmed = dir_buf.trim();
                cfg.custom_log_dir = (!trimmed.is_empty()).then(|| trimmed.to_string());
            }
        },
    );

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        if buttons::secondary(
            ui,
            pal,
            None,
            tr(lang, Key::SettingsCopyLogs),
            !lines.is_empty(),
        )
        .clicked()
        {
            ui.ctx().copy_text(lines.join("\n"));
        }
        if let Some((log_path, _)) = &active_paths
            && let Some(dir) = log_path.parent()
            && buttons::secondary(ui, pal, None, tr(lang, Key::SettingsOpenLogFolder), true)
                .clicked()
        {
            let _ = crate::browser_launch::open_url_in_browser(&dir.to_string_lossy(), None);
        }
        if buttons::secondary(ui, pal, None, tr(lang, Key::SettingsExportLogBtn), true).clicked() {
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

    if let Some((log_path, crash_path)) = &active_paths {
        ui.add_space(tokens::SPACE_SM);
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "{}: {}",
                    tr(lang, Key::SettingsActiveLogPath),
                    log_path.display()
                ))
                .small()
                .color(pal.text_subtle),
            )
            .wrap(),
        );
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "{}: {}",
                    tr(lang, Key::SettingsCrashLogPath),
                    crash_path.display()
                ))
                .small()
                .color(pal.text_subtle),
            )
            .wrap(),
        );
    }

    ui.add_space(tokens::SPACE_SM);
    egui::CollapsingHeader::new(txt(lang, "Çalışma zamanı günlükleri", "Runtime logs"))
        .id_salt("settings_runtime_logs_disclosure")
        .default_open(false)
        .show(ui, |ui| {
            if lines.is_empty() {
                status_notice(
                    ui,
                    crate::icons::Icon::Activity,
                    pal.text_muted,
                    tr(lang, Key::SettingsLogsEmpty),
                );
                return;
            }
            ScrollArea::vertical()
                .id_salt("settings_runtime_logs_scroll")
                .max_height(220.0)
                .stick_to_bottom(true)
                .show_rows(ui, 16.0, lines.len(), |ui, range| {
                    for idx in range {
                        ui.add(
                            egui::Label::new(RichText::new(&lines[idx]).small().monospace())
                                .truncate(),
                        );
                    }
                });
        });
}

/// Render the live Runtime Logs sub-tab (legacy entry point).
pub fn render_logs_tab(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    cfg: &mut GuiAppConfig,
    cmd_tx: &Sender<WorkerCmd>,
) {
    let pal = crate::views::tool_frame::current_palette(ui);
    render_logs_section(ui, lang, &pal, cfg, cmd_tx);
}

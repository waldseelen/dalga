//! Sign-in import panel: browser import next to the manual paths (paste headers / cookies.txt).

use std::sync::mpsc::Sender;

use eframe::egui;

use crate::browser_launch::SessionRefreshState;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, icon_text_button};
use crate::state::{BrowserKind, WorkerCmd};
use crate::theme::Palette;
use crate::views::layout_helpers::section_card;

/// UI-owned state edited by the import panel.
pub struct ImportFields<'a> {
    pub raw_input: &'a mut String,
    pub browser: &'a mut BrowserKind,
    pub import_error: &'a mut Option<String>,
}

pub struct ImportPanel<'a> {
    pub lang: ResolvedLang,
    pub pal: Palette,
    pub fields: ImportFields<'a>,
    pub refresh_state: &'a SessionRefreshState,
}

/// `true` when the pasted text is a lone file path rather than headers/cookies to import.
pub(crate) fn looks_like_path(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty() && !t.contains('\n') && !t.contains('=') && !t.contains(": ") && t.len() < 400
}

/// Draw both import paths; returns `true` when the guided session refresh was requested.
pub fn show(ui: &mut egui::Ui, panel: ImportPanel<'_>, cmd_tx: &Sender<WorkerCmd>) -> bool {
    let ImportPanel {
        lang,
        pal,
        fields:
            ImportFields {
                raw_input,
                browser,
                import_error,
            },
        refresh_state,
    } = panel;
    let mut trigger_refresh = false;

    section_card(ui, Some(tr(lang, Key::AuthBrowserTitle)), &pal, |ui| {
        ui.label(tr(lang, Key::AuthBrowserNote));
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("auth_browser_combo")
                .selected_text(browser.label())
                .show_ui(ui, |ui| {
                    for kind in BrowserKind::ALL {
                        ui.selectable_value(browser, kind, kind.label());
                    }
                });
            if ui.button(tr(lang, Key::AuthImportBrowser)).clicked() {
                *import_error = None;
                let _ = cmd_tx.send(WorkerCmd::ImportBrowserAuth(*browser));
            }
            if icon_text_button(
                ui,
                Icon::Refresh,
                tr(lang, Key::AuthRefreshSession),
                13.0,
                !refresh_state.is_busy(),
            )
            .clicked()
            {
                trigger_refresh = true;
            }
        });
        match refresh_state {
            SessionRefreshState::WaitingToImport { .. } | SessionRefreshState::Opening => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr(lang, Key::AuthRefreshingWait));
                });
            }
            SessionRefreshState::Importing => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr(lang, Key::AuthImporting));
                });
            }
            SessionRefreshState::Failed(err) => {
                ui.colored_label(ui.visuals().error_fg_color, err);
            }
            _ => {}
        }
    });

    ui.add_space(8.0);
    section_card(ui, Some(tr(lang, Key::AuthManualTitle)), &pal, |ui| {
        ui.label(tr(lang, Key::AuthHowStep1));
        ui.label(tr(lang, Key::AuthHowStep2));
        ui.label(tr(lang, Key::AuthHowStep3));
        ui.label(tr(lang, Key::AuthHowFile));
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .id_salt("auth_paste_scroll")
            .max_height(180.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(raw_input)
                        .id_salt("auth_paste_box")
                        .hint_text(tr(lang, Key::AuthPasteHint))
                        .desired_width(f32::INFINITY)
                        .desired_rows(6),
                );
            });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let can_verify = !raw_input.trim().is_empty();
            if ui
                .add_enabled(can_verify, egui::Button::new(tr(lang, Key::AuthVerifySave)))
                .clicked()
            {
                *import_error = None;
                let _ = cmd_tx.send(WorkerCmd::ImportAuth(raw_input.clone()));
            }
            if ui
                .button(tr(lang, Key::AuthExtConnect))
                .on_hover_text(tr(lang, Key::AuthExtHint))
                .clicked()
            {
                *import_error = None;
                let _ = cmd_tx.send(WorkerCmd::ConnectWithExtension);
            }
            if ui
                .button(tr(lang, Key::AuthImportFile))
                .on_hover_text(tr(lang, Key::AuthFileHover))
                .clicked()
            {
                *import_error = None;
                if looks_like_path(raw_input) {
                    let _ = cmd_tx.send(WorkerCmd::ImportAuthFile(raw_input.trim().to_string()));
                } else {
                    let _ = cmd_tx.send(WorkerCmd::PickAuthFile);
                }
            }
            if ui
                .button(tr(lang, Key::AuthImportClipboard))
                .on_hover_text(tr(lang, Key::AuthClipboardHover))
                .clicked()
            {
                *import_error = None;
                let _ = cmd_tx.send(WorkerCmd::ImportClipboardAuth);
            }
            if ui.button(tr(lang, Key::AuthClear)).clicked() {
                raw_input.clear();
                *import_error = None;
            }
        });
        ui.small(tr(lang, Key::AuthTip));
    });

    show_import_error(ui, lang, import_error);
    trigger_refresh
}

/// Selectable, copyable error text (read-only `TextEdit`) with copy/dismiss actions.
fn show_import_error(ui: &mut egui::Ui, lang: ResolvedLang, import_error: &mut Option<String>) {
    let Some(message) = import_error.clone() else {
        return;
    };
    ui.add_space(8.0);
    ui.colored_label(ui.visuals().error_fg_color, tr(lang, Key::AuthErrorHeading));
    let mut view: &str = message.as_str();
    ui.add(
        egui::TextEdit::multiline(&mut view)
            .id_salt("auth_import_error_text")
            .desired_width(f32::INFINITY)
            .desired_rows(3),
    );
    ui.horizontal(|ui| {
        if ui.button(tr(lang, Key::AuthCopyError)).clicked() {
            ui.ctx().copy_text(message);
        }
        if ui.button(tr(lang, Key::AuthDismissError)).clicked() {
            *import_error = None;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::looks_like_path;

    #[test]
    fn lone_paths_are_paths_but_pasted_headers_and_cookies_are_not() {
        assert!(looks_like_path(r"C:\Users\me\Downloads\cookies.txt"));
        assert!(looks_like_path("  /tmp/headers.txt \n"));
        assert!(!looks_like_path(""));
        assert!(!looks_like_path("SID=a; SAPISID=b"));
        assert!(!looks_like_path("cookie: SID=a"));
        assert!(!looks_like_path("curl 'https://x'\n -H 'a: b'"));
    }
}

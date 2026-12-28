//! Sign-in import panel: calm collapsible alternatives (browser import, paste headers /
//! cookies.txt, file, clipboard). Secrets are never displayed outside the edit field or logged.

use std::sync::mpsc::Sender;

use eframe::egui;

use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::state::{BrowserKind, WorkerCmd};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_frame::{calm_card, status_notice};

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
}

/// `true` when the pasted text is a lone file path rather than headers/cookies to import.
pub(crate) fn looks_like_path(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty() && !t.contains('\n') && !t.contains('=') && !t.contains(": ") && t.len() < 400
}

/// The other ways to sign in, collapsed: browser import, paste, file, clipboard.
pub fn show(ui: &mut egui::Ui, panel: ImportPanel<'_>, cmd_tx: &Sender<WorkerCmd>) {
    let ImportPanel {
        lang,
        pal,
        fields:
            ImportFields {
                raw_input,
                browser,
                import_error,
            },
    } = panel;
    egui::CollapsingHeader::new(
        egui::RichText::new(tr(lang, Key::AccountOtherWays)).color(pal.text_muted),
    )
    .id_salt("account_other_ways")
    .default_open(false)
    .show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_MD;
        browser_card(ui, lang, &pal, browser, import_error, cmd_tx);
        manual_card(ui, lang, &pal, raw_input, import_error, cmd_tx);
    });
    // Outside the fold, so a failure is never hidden.
    show_import_error(ui, lang, &pal, import_error);
}

fn browser_card(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    browser: &mut BrowserKind,
    import_error: &mut Option<String>,
    cmd_tx: &Sender<WorkerCmd>,
) {
    calm_card(ui, pal, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_SM;
        ui.label(
            egui::RichText::new(tr(lang, Key::AuthBrowserTitle))
                .font(egui::FontId::new(
                    tokens::FONT_BODY,
                    crate::fonts::semibold_family(),
                ))
                .color(pal.text_primary),
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(tr(lang, Key::AuthBrowserNote))
                    .small()
                    .color(pal.text_muted),
            )
            .wrap(),
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
            egui::ComboBox::from_id_salt("auth_browser_combo")
                .selected_text(browser.label())
                .show_ui(ui, |ui| {
                    for kind in BrowserKind::ALL {
                        ui.selectable_value(browser, kind, kind.label());
                    }
                });
            if buttons::secondary(ui, pal, None, tr(lang, Key::AuthImportBrowser), true).clicked() {
                *import_error = None;
                let _ = cmd_tx.send(WorkerCmd::ImportBrowserAuth(*browser));
            }
        });
    });
}

fn manual_card(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    raw_input: &mut String,
    import_error: &mut Option<String>,
    cmd_tx: &Sender<WorkerCmd>,
) {
    calm_card(ui, pal, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_SM;
        ui.label(
            egui::RichText::new(tr(lang, Key::AuthManualTitle))
                .font(egui::FontId::new(
                    tokens::FONT_BODY,
                    crate::fonts::semibold_family(),
                ))
                .color(pal.text_primary),
        );
        for step in [
            Key::AuthHowStep1,
            Key::AuthHowStep2,
            Key::AuthHowStep3,
            Key::AuthHowFile,
        ] {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(tr(lang, step))
                        .small()
                        .color(pal.text_muted),
                )
                .wrap(),
            );
        }
        egui::ScrollArea::vertical()
            .id_salt("auth_paste_scroll")
            .max_height(160.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(raw_input)
                        .id_salt("auth_paste_box")
                        .password(true)
                        .hint_text(tr(lang, Key::AuthPasteHint))
                        .desired_width(f32::INFINITY)
                        .desired_rows(5),
                );
            });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
            let can_verify = !raw_input.trim().is_empty();
            if buttons::secondary(ui, pal, None, tr(lang, Key::AuthVerifySave), can_verify)
                .clicked()
            {
                *import_error = None;
                let payload = std::mem::take(raw_input);
                let _ = cmd_tx.send(WorkerCmd::ImportAuth(payload));
            }
            if buttons::secondary(ui, pal, None, tr(lang, Key::AuthImportFile), true)
                .on_hover_text(tr(lang, Key::AuthFileHover))
                .clicked()
            {
                *import_error = None;
                if looks_like_path(raw_input) {
                    let path = raw_input.trim().to_string();
                    raw_input.clear();
                    let _ = cmd_tx.send(WorkerCmd::ImportAuthFile(path));
                } else {
                    let _ = cmd_tx.send(WorkerCmd::PickAuthFile);
                }
            }
            if buttons::secondary(ui, pal, None, tr(lang, Key::AuthImportClipboard), true)
                .on_hover_text(tr(lang, Key::AuthClipboardHover))
                .clicked()
            {
                *import_error = None;
                let _ = cmd_tx.send(WorkerCmd::ImportClipboardAuth);
            }
            if buttons::quiet(
                ui,
                pal,
                None,
                tr(lang, Key::AuthClear),
                !raw_input.is_empty(),
            )
            .clicked()
            {
                raw_input.clear();
                *import_error = None;
            }
        });
        ui.add(
            egui::Label::new(
                egui::RichText::new(tr(lang, Key::AuthTip))
                    .small()
                    .color(pal.text_subtle),
            )
            .wrap(),
        );
    });
}

/// Selectable, copyable error text (read-only `TextEdit`) with copy/dismiss actions.
fn show_import_error(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    import_error: &mut Option<String>,
) {
    let Some(message) = import_error.clone() else {
        return;
    };
    let message = crate::notices::localize(lang, &message).into_owned();
    ui.add_space(tokens::SPACE_SM);
    calm_card(ui, pal, |ui| {
        status_notice(
            ui,
            Icon::Warn,
            pal.status_err,
            tr(lang, Key::AuthErrorHeading),
        );
        ui.add_space(tokens::SPACE_XS);
        let mut view: &str = message.as_str();
        ui.add(
            egui::TextEdit::multiline(&mut view)
                .id_salt("auth_import_error_text")
                .desired_width(f32::INFINITY)
                .desired_rows(3),
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
            if buttons::secondary(ui, pal, None, tr(lang, Key::AuthCopyError), true).clicked() {
                ui.ctx().copy_text(message);
            }
            if buttons::quiet(ui, pal, None, tr(lang, Key::AuthDismissError), true).clicked() {
                *import_error = None;
            }
        });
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

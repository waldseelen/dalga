use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::SessionStatus;

use crate::auth_store::AudioQuality;
use crate::browser_launch::SessionRefreshState;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, icon_text_button};
use crate::state::{AsyncState, BrowserKind, WorkerCmd};
use crate::theme::Palette;
use crate::views::async_banner;
use crate::views::layout_helpers::{centered_container, page_header};

pub struct AuthAudioConfig<'a> {
    pub quality: &'a mut AudioQuality,
    pub cookie_bridge_active: bool,
    pub pending_quality: Option<AudioQuality>,
    pub refresh_state: &'a SessionRefreshState,
    pub pal: Palette,
}

pub fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    session: &AsyncState<SessionStatus>,
    raw_input: &mut String,
    browser: &mut BrowserKind,
    audio: AuthAudioConfig<'_>,
    cmd_tx: &Sender<WorkerCmd>,
) -> (bool, bool) {
    centered_container(ui, crate::tokens::CONTENT_MAX_NARROW, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("auth_panel_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_inner(ui, lang, session, raw_input, browser, audio, cmd_tx)
            })
            .inner
    })
}

fn show_inner(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    session: &AsyncState<SessionStatus>,
    raw_input: &mut String,
    browser: &mut BrowserKind,
    audio: AuthAudioConfig<'_>,
    cmd_tx: &Sender<WorkerCmd>,
) -> (bool, bool) {
    let mut trigger_refresh = false;
    page_header(
        ui,
        &audio.pal,
        Some(Icon::User),
        tr(lang, Key::AuthTitle),
        |_| {},
    );
    match session {
        AsyncState::Ready(s) => {
            ui.colored_label(
                ui.visuals().selection.stroke.color,
                format!(
                    "{} {} ({}) | authuser={} | page_id={}",
                    tr(lang, Key::AuthActiveSession),
                    s.account_name
                        .as_deref()
                        .unwrap_or(tr(lang, Key::SysUnknown)),
                    s.channel_handle.as_deref().unwrap_or("-"),
                    s.auth_user,
                    s.brand_page_id.as_deref().unwrap_or("-")
                ),
            );
        }
        AsyncState::Failed(err) => async_banner(ui, None, Some(err)),
        AsyncState::Loading(msg) => async_banner(ui, Some(msg), None),
        AsyncState::Idle => {}
    }

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.strong(tr(lang, Key::AuthAutoImport));
        egui::ComboBox::from_id_salt("auth_browser_combo")
            .selected_text(browser.label())
            .show_ui(ui, |ui| {
                for kind in BrowserKind::ALL {
                    ui.selectable_value(browser, kind, kind.label());
                }
            });
        if ui.button(tr(lang, Key::AuthImportBrowser)).clicked() {
            let _ = cmd_tx.send(WorkerCmd::ImportBrowserAuth(*browser));
        }
        if icon_text_button(
            ui,
            Icon::Refresh,
            tr(lang, Key::AuthRefreshSession),
            13.0,
            !audio.refresh_state.is_busy(),
        )
        .clicked()
        {
            trigger_refresh = true;
        }
    });
    match audio.refresh_state {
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

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.strong(tr(lang, Key::AuthAudioQuality));
        let prev_quality = *audio.quality;
        egui::ComboBox::from_id_salt("audio_quality_combo")
            .selected_text(audio.quality.label())
            .show_ui(ui, |ui| {
                for preset in AudioQuality::ALL {
                    ui.selectable_value(audio.quality, preset, preset.label());
                }
            });
        if *audio.quality != prev_quality {
            let _ = cmd_tx.send(WorkerCmd::SetAudioQuality(*audio.quality));
        }
        if audio.cookie_bridge_active {
            ui.colored_label(
                ui.visuals().selection.stroke.color,
                tr(lang, Key::AuthBridgeActive),
            );
        } else {
            ui.weak(tr(lang, Key::AuthBridgeAnon));
        }
    });
    let mut apply_now = false;
    if let Some(pq) = audio.pending_quality {
        ui.horizontal(|ui| {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                tr(lang, Key::AuthPendingFmt).replace("{}", pq.label()),
            );
            if ui.button(tr(lang, Key::AuthApplyNow)).clicked() {
                apply_now = true;
            }
        });
    }

    ui.add_space(8.0);
    ui.label(tr(lang, Key::AuthDevtools));
    egui::ScrollArea::vertical()
        .max_height(220.0)
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(raw_input)
                    .desired_width(f32::INFINITY)
                    .desired_rows(10),
            );
        });

    let err_id = egui::Id::new("auth_file_err");
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(tr(lang, Key::AuthImportClipboard))
            .on_hover_text(tr(lang, Key::AuthClipboardHover))
            .clicked()
        {
            ui.ctx().memory_mut(|m| m.data.remove::<String>(err_id));
            let _ = cmd_tx.send(WorkerCmd::ImportClipboardAuth);
        }
        if ui
            .add_enabled(
                !raw_input.trim().is_empty(),
                egui::Button::new(tr(lang, Key::AuthVerifySave)),
            )
            .clicked()
        {
            ui.ctx().memory_mut(|m| m.data.remove::<String>(err_id));
            let _ = cmd_tx.send(WorkerCmd::ImportAuth(raw_input.clone()));
        }
        if ui.button(tr(lang, Key::AuthClear)).clicked() {
            raw_input.clear();
            ui.ctx().memory_mut(|m| m.data.remove::<String>(err_id));
        }
        if ui.button(tr(lang, Key::AuthImportFile)).clicked() {
            let trimmed = raw_input.trim();
            if trimmed.is_empty() {
                ui.ctx().memory_mut(|m| {
                    m.data
                        .insert_temp(err_id, tr(lang, Key::AuthNeedPath).to_string());
                });
            } else {
                ui.ctx().memory_mut(|m| m.data.remove::<String>(err_id));
                let _ = cmd_tx.send(WorkerCmd::ImportAuthFile(trimmed.to_string()));
            }
        }
    });
    if let Some(file_err) = ui.ctx().memory(|m| m.data.get_temp::<String>(err_id)) {
        ui.colored_label(ui.visuals().error_fg_color, file_err);
    }
    ui.small(tr(lang, Key::AuthTip));
    (apply_now, trigger_refresh)
}

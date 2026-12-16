use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::SessionStatus;

use crate::account_state::SessionError;
use crate::auth_store::AudioQuality;
use crate::browser_launch::SessionRefreshState;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::state::{AsyncState, WorkerCmd};
use crate::theme::Palette;
use crate::views::async_banner;
pub use crate::views::auth_import::ImportFields;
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
    session: &AsyncState<SessionStatus, SessionError>,
    fields: ImportFields<'_>,
    audio: AuthAudioConfig<'_>,
    cmd_tx: &Sender<WorkerCmd>,
) -> (bool, bool) {
    centered_container(ui, crate::tokens::CONTENT_MAX_NARROW, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("auth_panel_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_inner(ui, lang, session, fields, audio, cmd_tx)
            })
            .inner
    })
}

fn show_inner(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    session: &AsyncState<SessionStatus, SessionError>,
    fields: ImportFields<'_>,
    audio: AuthAudioConfig<'_>,
    cmd_tx: &Sender<WorkerCmd>,
) -> (bool, bool) {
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
        AsyncState::Failed(err) => {
            let text = format!("{} ({})", tr(lang, err.key()), err.detail());
            async_banner(ui, None, Some(&text));
        }
        AsyncState::Loading(msg) => async_banner(ui, Some(msg), None),
        AsyncState::Idle => {}
    }

    ui.add_space(8.0);
    let trigger_refresh = crate::views::auth_import::show(
        ui,
        crate::views::auth_import::ImportPanel {
            lang,
            pal: audio.pal,
            fields,
            refresh_state: audio.refresh_state,
        },
        cmd_tx,
    );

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

    (apply_now, trigger_refresh)
}

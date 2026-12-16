use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::SessionStatus;

use crate::account_state::SessionError;
use crate::account_view::{AccountAction, AccountView};
use crate::auth_store::AudioQuality;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::state::{AsyncState, WorkerCmd};
use crate::theme::Palette;
pub use crate::views::auth_import::ImportFields;
use crate::views::layout_helpers::{centered_container, page_header};

pub struct AuthAudioConfig<'a> {
    pub quality: &'a mut AudioQuality,
    pub cookie_bridge_active: bool,
    pub pending_quality: Option<AudioQuality>,
    pub pal: Palette,
}

pub(crate) fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    account: (&AsyncState<SessionStatus, SessionError>, AccountView),
    fields: ImportFields<'_>,
    audio: AuthAudioConfig<'_>,
    cmd_tx: &Sender<WorkerCmd>,
) -> (bool, Option<AccountAction>) {
    centered_container(ui, crate::tokens::CONTENT_MAX_NARROW, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("auth_panel_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                show_inner(ui, lang, account, fields, audio, cmd_tx)
            })
            .inner
    })
}

fn show_inner(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    (session, view): (&AsyncState<SessionStatus, SessionError>, AccountView),
    fields: ImportFields<'_>,
    audio: AuthAudioConfig<'_>,
    cmd_tx: &Sender<WorkerCmd>,
) -> (bool, Option<AccountAction>) {
    page_header(
        ui,
        &audio.pal,
        Some(Icon::User),
        tr(lang, Key::AuthTitle),
        |_| {},
    );
    let action = account_status(ui, lang, &audio.pal, session, view);

    ui.add_space(8.0);
    crate::views::auth_import::show(
        ui,
        crate::views::auth_import::ImportPanel {
            lang,
            pal: audio.pal,
            fields,
        },
        cmd_tx,
    );

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(crate::fonts::semibold(tr(lang, Key::AuthAudioQuality)).strong());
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

    (apply_now, action)
}

/// Who is signed in, or what is wrong, with the same action the strip offers. A working
/// account can still connect again, to switch accounts.
fn account_status(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    session: &AsyncState<SessionStatus, SessionError>,
    view: AccountView,
) -> Option<AccountAction> {
    match (view, session) {
        (AccountView::Connected, AsyncState::Ready(s)) => {
            let name = s
                .account_name
                .as_deref()
                .unwrap_or(tr(lang, Key::SysUnknown));
            let text = match s.channel_handle.as_deref() {
                Some(handle) => format!("{}: {name} ({handle})", tr(lang, view.label())),
                None => format!("{}: {name}", tr(lang, view.label())),
            };
            ui.colored_label(pal.accent_primary, crate::fonts::semibold(text));
            connect_button(ui, lang)
        }
        (AccountView::Unknown, _) => connect_button(ui, lang),
        _ => {
            let action = crate::views::account_strip::status_row(ui, lang, pal, view);
            if let AsyncState::Failed(err) = session {
                ui.weak(err.detail());
            }
            action
        }
    }
}

fn connect_button(ui: &mut egui::Ui, lang: ResolvedLang) -> Option<AccountAction> {
    ui.button(tr(lang, Key::AccountConnect))
        .on_hover_text(tr(lang, Key::AuthExtHint))
        .clicked()
        .then_some(AccountAction::Connect)
}

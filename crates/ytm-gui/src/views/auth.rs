//! Account settings & sign-in page (V1 / V6 / V12): calm centered layout, plain words,
//! one filled primary button, and audio quality controls.

use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::SessionStatus;

use crate::account_state::SessionError;
use crate::account_view::{AccountAction, AccountView};
use crate::auth_store::AudioQuality;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::state::{AsyncState, WorkerCmd};
use crate::theme::Palette;
use crate::tokens;
pub use crate::views::auth_import::ImportFields;
use crate::views::buttons;
use crate::views::layout_helpers::centered_container;
use crate::views::tool_frame::{
    calm_card, page_title, player_clearance, setting_row, status_notice,
};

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
    centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("auth_panel_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let out = show_inner(ui, lang, account, fields, audio, cmd_tx);
                player_clearance(ui);
                out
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
    let pal = audio.pal;
    ui.spacing_mut().item_spacing.y = tokens::SPACE_LG;

    page_title(
        ui,
        &pal,
        tr(lang, Key::AuthTitle),
        Some(txt(
            lang,
            "YouTube Music hesabınızı bağlayın ve akış kalitesini seçin.",
            "Connect your YouTube Music account and choose stream quality.",
        )),
    );

    let action = calm_card(ui, &pal, |ui| account_status(ui, lang, &pal, session, view));

    crate::views::auth_import::show(
        ui,
        crate::views::auth_import::ImportPanel { lang, pal, fields },
        cmd_tx,
    );

    let mut apply_now = false;
    calm_card(ui, &pal, |ui| {
        let bridge_note = if audio.cookie_bridge_active {
            tr(lang, Key::AuthBridgeActive)
        } else {
            tr(lang, Key::AuthBridgeAnon)
        };
        setting_row(
            ui,
            &pal,
            tr(lang, Key::AuthAudioQuality),
            Some(bridge_note),
            |ui| {
                let prev_quality = *audio.quality;
                egui::ComboBox::from_id_salt("audio_quality_combo")
                    .selected_text(audio.quality.label(lang))
                    .show_ui(ui, |ui| {
                        for preset in AudioQuality::ALL {
                            ui.selectable_value(audio.quality, preset, preset.label(lang));
                        }
                    });
                if *audio.quality != prev_quality {
                    let _ = cmd_tx.send(WorkerCmd::SetAudioQuality(*audio.quality));
                }
            },
        );
        if let Some(pq) = audio.pending_quality {
            ui.horizontal_wrapped(|ui| {
                status_notice(
                    ui,
                    Icon::Warn,
                    pal.status_warn,
                    &tr(lang, Key::AuthPendingFmt).replace("{}", pq.label(lang)),
                );
                if buttons::secondary(ui, &pal, None, tr(lang, Key::AuthApplyNow), true).clicked() {
                    apply_now = true;
                }
            });
        }
    });

    (apply_now, action)
}

/// Calm account status summary with plain words and the single primary Connect button.
fn account_status(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    session: &AsyncState<SessionStatus, SessionError>,
    view: AccountView,
) -> Option<AccountAction> {
    let mut action = None;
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
            ui.spacing_mut().interact_size.y = tokens::CONTROL_H;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::SPACE_MD;
                status_notice(ui, Icon::Check, pal.status_ok, &text);
                if buttons::secondary(
                    ui,
                    pal,
                    None,
                    txt(lang, "Yeniden bağlan", "Reconnect"),
                    true,
                )
                .on_hover_text(tr(lang, Key::AuthExtHint))
                .clicked()
                {
                    action = Some(AccountAction::Reconnect);
                }
            });
        }
        (AccountView::Unknown, _) => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::SPACE_MD;
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(txt(
                            lang,
                            "Henüz bağlı hesap yok. Radyo ve yerel dosyalar hesap olmadan çalışır.",
                            "No account connected yet. Radio and local files work without signing in.",
                        ))
                        .small()
                        .color(pal.text_muted),
                    )
                    .wrap(),
                );
                if buttons::primary(ui, pal, None, tr(lang, Key::AccountConnect), true)
                    .on_hover_text(tr(lang, Key::AuthExtHint))
                    .clicked()
                {
                    action = Some(AccountAction::Connect);
                }
            });
        }
        _ => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = tokens::SPACE_SM;
                let msg = tr(lang, view.message());
                if matches!(view, AccountView::Connecting(_) | AccountView::Checking) {
                    crate::views::tool_frame::loading_state(ui, pal, msg);
                } else {
                    status_notice(ui, Icon::Warn, pal.status_warn, msg);
                }
                if let AsyncState::Failed(err) = session {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(crate::notices::localize(lang, err.detail()))
                                .small()
                                .color(pal.text_subtle),
                        )
                        .wrap(),
                    );
                }
                if let Some(act) = view.action()
                    && buttons::primary(ui, pal, None, tr(lang, act.key()), true)
                        .on_hover_text(tr(lang, Key::AuthExtHint))
                        .clicked()
                {
                    action = Some(act);
                }
            });
        }
    }
    action
}

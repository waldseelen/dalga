//! Global banner for a failed session check or offline browsing.

use eframe::egui;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, icon_text_button, paint_icon};
use crate::state::{AsyncState, WorkerCmd};
use crate::theme::Palette;

/// Only an expired session offers to sign in again; anything else offers a re-check.
pub(crate) fn show_session_offline_banner(
    ctx: &egui::Context,
    app: &mut YtmGuiApp,
    palette: &Palette,
    lang: ResolvedLang,
) {
    let (message, expired) = match &app.session {
        AsyncState::Failed(err) => (err.key(), err.is_expired()),
        _ if app.offline_mode => (Key::OfflineUsingCache, false),
        _ => return,
    };
    let (action, enabled) = if expired {
        (Key::AuthRefreshSession, !app.session_refresh.is_busy())
    } else {
        (Key::AuthTryAgain, true)
    };
    let mut clicked = false;
    egui::TopBottomPanel::top("session_offline_banner").show(ctx, |ui| {
        ui.horizontal(|ui| {
            let banner_col = palette.status_warn;
            paint_icon(ui, Icon::Warn, 14.0, banner_col);
            ui.colored_label(banner_col, tr(lang, message));
            clicked =
                icon_text_button(ui, Icon::Refresh, tr(lang, action), 13.0, enabled).clicked();
        });
    });
    if !clicked {
        return;
    }
    if expired {
        app.trigger_session_refresh();
    } else {
        app.session = AsyncState::Loading(tr(lang, Key::AuthChecking).to_string());
        let _ = app.cmd_tx.send(WorkerCmd::RecheckSession);
    }
}

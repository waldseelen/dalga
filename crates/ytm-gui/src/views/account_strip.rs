//! The account widgets: the slim strip on YouTube tabs and the top-bar button.

use eframe::egui;

use crate::account_state::ConnectStage;
use crate::account_view::{AccountAction, AccountView};
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::{Icon, paint_icon};
use crate::theme::Palette;
use crate::views::buttons;

/// What a click on the top-bar account control asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccountClick {
    Action(AccountAction),
    OpenAccount,
}

pub(crate) fn reconnect_confirm_id() -> egui::Id {
    egui::Id::new("reconnect_account_confirm")
}

pub(crate) fn reconnect_confirmation_open(ctx: &egui::Context) -> bool {
    ctx.data(|data| {
        data.get_temp::<bool>(reconnect_confirm_id())
            .unwrap_or(false)
    })
}

/// Room the top bar keeps for the account button, which has a label when it can reconnect.
pub(crate) const fn top_button_width(view: AccountView) -> f32 {
    match view {
        AccountView::Connected | AccountView::Expired => 120.0,
        _ => 36.0,
    }
}

/// The state's action button, if it has one.
pub(crate) fn action_button(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    view: AccountView,
) -> Option<AccountAction> {
    let action = view.action()?;
    let mut response = ui.button(tr(lang, action.key()));
    if matches!(action, AccountAction::Connect | AccountAction::Reconnect) {
        response = response.on_hover_text(tr(lang, Key::AuthExtHint));
    }
    response.clicked().then_some(action)
}

/// State sentence, spinner while connecting, and the one action.
pub(crate) fn status_row(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    palette: &Palette,
    view: AccountView,
) -> Option<AccountAction> {
    ui.horizontal_wrapped(|ui| {
        match view {
            AccountView::Connecting(ConnectStage::NoExtensionAnswer) => {
                paint_icon(ui, Icon::Warn, 14.0, palette.status_warn);
            }
            AccountView::Connecting(_) | AccountView::Checking => {
                ui.spinner();
            }
            AccountView::Connected => {
                paint_icon(ui, Icon::User, 14.0, palette.text_muted);
            }
            _ => {
                paint_icon(ui, Icon::Warn, 14.0, palette.status_warn);
            }
        }
        ui.label(tr(lang, view.message()));
        action_button(ui, lang, view)
    })
    .inner
}

/// Persistent account status next to Settings, with confirmation for a healthy session.
pub(crate) fn top_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    view: AccountView,
    tooltip: &str,
    show_warnings: bool,
    compact: bool,
) -> Option<AccountClick> {
    if view == AccountView::Connected {
        let label = txt(lang, "Oturum açık", "Signed in");
        let response = buttons::quiet(ui, pal, Some(Icon::User), label, true)
            .on_hover_text(format!("{tooltip} · {}", tr(lang, Key::AccountReconnect)));
        if response.clicked() {
            ui.ctx()
                .data_mut(|data| data.insert_temp(reconnect_confirm_id(), true));
        }
        if !reconnect_confirmation_open(ui.ctx()) {
            return None;
        }
        let modal = egui::Modal::new(reconnect_confirm_id()).show(ui.ctx(), |ui| {
            ui.label(txt(
                lang,
                "Yeniden bağlanmak istiyor musunuz?",
                "Would you like to reconnect?",
            ));
            ui.horizontal(|ui| {
                let cancel = buttons::secondary(ui, pal, None, txt(lang, "Vazgeç", "Cancel"), true)
                    .clicked();
                let confirm =
                    buttons::primary(ui, pal, None, tr(lang, Key::AccountReconnect), true)
                        .clicked();
                (cancel, confirm)
            })
            .inner
        });
        let (cancel, confirm) = modal.inner;
        if cancel || confirm || modal.should_close() {
            ui.ctx()
                .data_mut(|data| data.remove::<bool>(reconnect_confirm_id()));
        }
        return confirm.then_some(AccountClick::Action(AccountAction::Reconnect));
    }
    ui.ctx()
        .data_mut(|data| data.remove::<bool>(reconnect_confirm_id()));
    if view == AccountView::Expired {
        return buttons::secondary(
            ui,
            pal,
            Some(Icon::User),
            tr(lang, Key::AccountReconnect),
            true,
        )
        .on_hover_text(tooltip)
        .clicked()
        .then_some(AccountClick::Action(AccountAction::Reconnect));
    }
    let quiet =
        !show_warnings || compact || matches!(view, AccountView::Unknown | AccountView::Checking);
    if quiet {
        let tip = if !show_warnings {
            tr(lang, Key::AuthTitle)
        } else {
            tooltip
        };
        return buttons::icon_button(ui, pal, Icon::User, tip, false, true)
            .clicked()
            .then_some(AccountClick::OpenAccount);
    }
    let mut click = None;
    // The top bar lays these out right to left: the action is added first, so it sits last.
    if let Some(action) = view.action()
        && buttons::secondary(ui, pal, None, tr(lang, action.key()), true).clicked()
    {
        click = Some(AccountClick::Action(action));
    }
    if buttons::quiet(ui, pal, Some(Icon::User), tr(lang, view.label()), true)
        .on_hover_text(tooltip)
        .clicked()
    {
        click = Some(AccountClick::OpenAccount);
    }
    click
}

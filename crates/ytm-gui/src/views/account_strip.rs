//! The account widgets: the slim strip on YouTube tabs and the top-bar button.

use eframe::egui;

use crate::account_state::ConnectStage;
use crate::account_view::{AccountAction, AccountView};
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::theme::Palette;
use crate::views::buttons;

/// What a click on the top-bar account control asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccountClick {
    Action(AccountAction),
    OpenAccount,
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

/// Top-bar account control: a quiet frameless icon when healthy or when the user does not use
/// YouTube; state and action appear only when YouTube is active and needs attention (and space allows).
pub(crate) fn top_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    view: AccountView,
    tooltip: &str,
    show_warnings: bool,
    compact: bool,
) -> Option<AccountClick> {
    let quiet = !show_warnings
        || compact
        || matches!(
            view,
            AccountView::Unknown | AccountView::Checking | AccountView::Connected
        );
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

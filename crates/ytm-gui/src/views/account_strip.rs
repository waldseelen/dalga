//! The account widgets: the slim strip on YouTube tabs and the top-bar button.

use eframe::egui;

use crate::account_state::ConnectStage;
use crate::account_view::{AccountAction, AccountView};
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, icon_button, paint_icon};
use crate::theme::Palette;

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
                paint_icon(ui, Icon::User, 14.0, palette.accent_primary);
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

/// Top-bar account control: an icon when all is well, otherwise the state and its action.
pub(crate) fn top_button(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    view: AccountView,
    tooltip: &str,
) -> Option<AccountClick> {
    if matches!(
        view,
        AccountView::Unknown | AccountView::Checking | AccountView::Connected
    ) {
        return icon_button(ui, Icon::User, 15.0, true, tooltip)
            .clicked()
            .then_some(AccountClick::OpenAccount);
    }
    let mut click = None;
    // The top bar lays these out right to left: the action is added first, so it sits last.
    if let Some(action) = view.action()
        && ui.small_button(tr(lang, action.key())).clicked()
    {
        click = Some(AccountClick::Action(action));
    }
    let state = egui::Button::image_and_text(
        Icon::User.image(14.0, ui.visuals().text_color()),
        crate::fonts::semibold(tr(lang, view.label())),
    );
    if ui.add(state).on_hover_text(tooltip).clicked() {
        click = Some(AccountClick::OpenAccount);
    }
    click
}

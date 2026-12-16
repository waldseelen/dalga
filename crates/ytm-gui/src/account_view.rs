//! One pure mapping from account facts to what the top-bar button, the account strip, the
//! connect card and the Account page show.

use std::sync::mpsc::Sender;

use ytm_core::SessionStatus;

use crate::account_state::{ConnectStage, SessionError};
use crate::app::YtmGuiApp;
use crate::contracts::StatusCategory;
use crate::i18n::Key;
use crate::state::{AsyncState, GuiTab, WorkerCmd};
use crate::views::account_strip::AccountClick;

/// The one thing the user can do about the current account state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccountAction {
    Connect,
    Reconnect,
    TryAgain,
    Cancel,
}

impl AccountAction {
    pub(crate) const fn key(self) -> Key {
        match self {
            Self::Connect => Key::AccountConnect,
            Self::Reconnect => Key::AccountReconnect,
            Self::TryAgain => Key::AuthTryAgain,
            Self::Cancel => Key::AccountCancel,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccountView {
    /// Nothing was checked (Radio / Local mode).
    Unknown,
    Checking,
    Connected,
    NotConnected,
    Expired,
    /// The sign-in check got no usable answer from YouTube.
    Unreachable,
    /// The sign-in check failed for another reason.
    CheckFailed,
    /// Signed in (or not yet checked), but requests fail: the cache is on screen.
    Offline,
    /// A connect or credential import is running.
    Connecting(ConnectStage),
}

/// Whether `stage` still waits on the browser, so the user can cancel it.
const fn awaits_browser(stage: ConnectStage) -> bool {
    matches!(
        stage,
        ConnectStage::Listening
            | ConnectStage::WaitingForBrowser
            | ConnectStage::NoExtensionAnswer
            | ConnectStage::ExtensionSeen
            | ConnectStage::WaitingForSignIn
    )
}

/// Whether `stage` is a connect or import that has not ended yet.
pub(crate) const fn in_progress(stage: Option<ConnectStage>) -> bool {
    match stage {
        Some(ConnectStage::Received | ConnectStage::Verifying) => true,
        Some(stage) => awaits_browser(stage),
        None => false,
    }
}

pub(crate) fn account_view(
    session: &AsyncState<SessionStatus, SessionError>,
    no_account: bool,
    offline: bool,
    stage: Option<ConnectStage>,
) -> AccountView {
    if let Some(stage) = stage
        && in_progress(Some(stage))
    {
        return AccountView::Connecting(stage);
    }
    match session {
        AsyncState::Failed(SessionError::Expired(_)) => AccountView::Expired,
        AsyncState::Failed(SessionError::Unreachable(_)) => AccountView::Unreachable,
        AsyncState::Failed(SessionError::Other(_)) => AccountView::CheckFailed,
        _ if no_account => AccountView::NotConnected,
        AsyncState::Loading(_) => AccountView::Checking,
        _ if offline => AccountView::Offline,
        AsyncState::Ready(_) => AccountView::Connected,
        AsyncState::Idle => AccountView::Unknown,
    }
}

impl AccountView {
    /// Whether the account strip has something to say on a YouTube tab.
    pub(crate) const fn needs_strip(self) -> bool {
        !matches!(self, Self::Unknown | Self::Checking | Self::Connected)
    }

    /// Short state name for the top-bar button and the Account page.
    pub(crate) const fn label(self) -> Key {
        match self {
            Self::Unknown => Key::AuthTitle,
            Self::Checking => Key::AuthChecking,
            Self::Connected => Key::AccountConnected,
            Self::NotConnected => Key::AccountNotConnected,
            Self::Expired => Key::AccountExpired,
            Self::Unreachable | Self::Offline => Key::AccountUnreachable,
            Self::CheckFailed => Key::AuthCheckFailed,
            Self::Connecting(ConnectStage::NoExtensionAnswer) => Key::AccountNoAnswer,
            Self::Connecting(_) => Key::AccountConnecting,
        }
    }

    /// The full sentence for the strip.
    pub(crate) const fn message(self) -> Key {
        match self {
            Self::NotConnected => Key::NoAccountBody,
            Self::Expired => Key::AuthBannerExpired,
            Self::Unreachable => Key::AuthUnreachable,
            Self::Offline => Key::OfflineUsingCache,
            Self::Connecting(ConnectStage::Listening) => Key::AccountOpeningBrowser,
            Self::Connecting(ConnectStage::WaitingForBrowser) => Key::AccountWaitingBrowser,
            Self::Connecting(ConnectStage::NoExtensionAnswer) => Key::AccountNoExtension,
            Self::Connecting(ConnectStage::ExtensionSeen) => Key::AccountConfirmBrowser,
            Self::Connecting(ConnectStage::WaitingForSignIn) => Key::AccountSignInBrowser,
            Self::Connecting(_) => Key::AccountVerifying,
            other => other.label(),
        }
    }

    /// The offered action. Only a lost or absent sign-in offers to sign in; only a pending
    /// browser hand-over can be cancelled.
    pub(crate) const fn action(self) -> Option<AccountAction> {
        match self {
            Self::NotConnected => Some(AccountAction::Connect),
            Self::Expired => Some(AccountAction::Reconnect),
            Self::Unreachable | Self::CheckFailed | Self::Offline => Some(AccountAction::TryAgain),
            Self::Connecting(stage) if awaits_browser(stage) => Some(AccountAction::Cancel),
            Self::Unknown | Self::Checking | Self::Connected | Self::Connecting(_) => None,
        }
    }
}

impl YtmGuiApp {
    pub(crate) fn account_view(&self) -> AccountView {
        account_view(
            &self.session,
            self.no_account,
            self.offline_mode,
            self.connect_stage,
        )
    }

    pub(crate) fn on_account_click(&mut self, click: Option<AccountClick>) {
        match click {
            Some(AccountClick::Action(action)) => self.run_account_action(action),
            Some(AccountClick::OpenAccount) => self.active_tab = GuiTab::Auth,
            None => {}
        }
    }

    pub(crate) fn run_account_action(&mut self, action: AccountAction) {
        match action {
            AccountAction::Connect | AccountAction::Reconnect => self.start_connect(),
            AccountAction::TryAgain => {
                let checking = crate::i18n::tr(self.lang(), Key::AuthChecking);
                self.session = AsyncState::Loading(checking.to_string());
                send(&self.cmd_tx, WorkerCmd::RecheckSession);
            }
            AccountAction::Cancel => send(&self.cmd_tx, WorkerCmd::CancelConnect),
        }
    }

    /// Start the browser-extension connect; ignored while one is already running.
    pub(crate) fn start_connect(&mut self) {
        if in_progress(self.connect_stage) {
            return;
        }
        // Shown before the worker answers, so a second click cannot queue another connect.
        self.on_connect_progress(ConnectStage::Listening);
        send(&self.cmd_tx, WorkerCmd::ConnectWithExtension);
    }

    /// Keep the latest stage; a new attempt drops the previous attempt's errors.
    pub(crate) fn on_connect_progress(&mut self, stage: ConnectStage) {
        // A browser report that raced a cancel must not restart the ended connect.
        let from_browser = matches!(
            stage,
            ConnectStage::NoExtensionAnswer
                | ConnectStage::ExtensionSeen
                | ConnectStage::WaitingForSignIn
        );
        if from_browser && !in_progress(self.connect_stage) {
            return;
        }
        if matches!(stage, ConnectStage::Listening | ConnectStage::Verifying) {
            self.status_bus.clear_category(StatusCategory::Auth);
            self.auth_import_error = None;
        }
        self.connect_stage = Some(stage);
    }
}

fn send(tx: &Sender<WorkerCmd>, cmd: WorkerCmd) {
    let _ = tx.send(cmd);
}

#[cfg(test)]
#[path = "account_view_tests.rs"]
mod tests;

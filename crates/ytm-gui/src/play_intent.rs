//! Pure decisions behind click-to-play rows and the loading/buffering status labels.

use eframe::egui;

use crate::i18n::Key;
use crate::media_source::{MediaSource, PlayableItem};
use crate::player::PlayerState;

/// Pointer distance under which a second click of a double-click counts as a repeat.
const REPEAT_CLICK_SLOP: f32 = 8.0;

/// What a click on a playable row does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClickIntent {
    Play,
    NoOp,
}

/// A row click on the current item does nothing while it is loading, playing, buffering, paused
/// or retrying (the transport control owns pause/resume). Every other click plays.
#[must_use]
pub(crate) fn click_intent(is_current: bool, state: &PlayerState) -> ClickIntent {
    if is_current && state.is_active() {
        ClickIntent::NoOp
    } else {
        ClickIntent::Play
    }
}

/// Playback status shown by the radio row and the player bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatusLabel {
    Connecting,
    Retrying,
    Buffering,
    Offline,
    Live,
    None,
}

impl StatusLabel {
    /// Text key for the in-between states; `Live` and `None` have no translated text.
    #[must_use]
    pub(crate) const fn key(self) -> Option<Key> {
        match self {
            Self::Connecting => Some(Key::PlayerConnecting),
            Self::Retrying => Some(Key::RadioRetryingBadge),
            Self::Buffering => Some(Key::PlayerBuffering),
            Self::Offline => Some(Key::RadioOfflineBadge),
            Self::Live | Self::None => None,
        }
    }
}

#[must_use]
pub(crate) const fn status_label(state: &PlayerState) -> StatusLabel {
    match state {
        PlayerState::Loading { .. } => StatusLabel::Connecting,
        PlayerState::Retrying { .. } => StatusLabel::Retrying,
        PlayerState::Offline => StatusLabel::Offline,
        PlayerState::Buffering { .. } => StatusLabel::Buffering,
        PlayerState::Playing { .. } => StatusLabel::Live,
        PlayerState::Stopped | PlayerState::Paused { .. } | PlayerState::Error(_) => {
            StatusLabel::None
        }
    }
}

/// True when the player's loaded source is the local file at `path`.
#[must_use]
pub(crate) fn is_current_file(current: Option<&MediaSource>, path: &str) -> bool {
    matches!(current, Some(MediaSource::LocalFile { path: p }) if p == path)
}

/// True when an album/artist row is what is loaded: the queue holds exactly its files and the
/// player is on one of them.
#[must_use]
pub(crate) fn is_current_group(
    current: Option<&MediaSource>,
    paths: &[&str],
    queue: &[PlayableItem],
) -> bool {
    paths.iter().any(|p| is_current_file(current, p))
        && queue.len() == paths.len()
        && queue
            .iter()
            .all(|item| paths.iter().any(|p| is_current_file(Some(&item.source), p)))
}

/// True for the second or third click of a multi-click on the same spot. egui counts clicks by
/// time only, so the position keeps a quick click on another row from being swallowed.
#[must_use]
fn is_repeat_click(previous: Option<egui::Pos2>, pos: Option<egui::Pos2>, multi: bool) -> bool {
    multi
        && previous
            .zip(pos)
            .is_some_and(|(a, b)| a.distance(b) <= REPEAT_CLICK_SLOP)
}

/// Row click that should be acted on. A double-click counts once, so a list that reorders after
/// the first click (Recent stations) cannot start whatever moved under the pointer.
pub(crate) fn row_activated(ui: &egui::Ui, resp: &egui::Response) -> bool {
    if !resp.clicked() {
        return false;
    }
    let id = egui::Id::new("play_row_last_click");
    let pos = resp.interact_pointer_pos();
    let previous = ui.data(|d| d.get_temp::<egui::Pos2>(id));
    if let Some(p) = pos {
        ui.data_mut(|d| d.insert_temp(id, p));
    }
    !is_repeat_click(
        previous,
        pos,
        resp.double_clicked() || resp.triple_clicked(),
    )
}

#[cfg(test)]
#[path = "play_intent_tests.rs"]
mod tests;

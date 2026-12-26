//! Which YouTube row a person is about to play. One rule for every list of playable tracks: a
//! click, or the pointer or keyboard focus resting on a row for a moment, asks the player to
//! resolve its stream before the play.
//!
//! Lists only [`mark`] their rows; [`run`] decides once a frame.

use std::time::{Duration, Instant};

use eframe::egui;

use crate::app::YtmGuiApp;
use crate::media_source::PlayableItem;
use crate::player::PlayerState;
use crate::player_preload::Urgency;

/// How long a pointer or focus has to rest on a row.
const DWELL: Duration = Duration::from_millis(250);
/// Resting starts at most one resolve per this long, so reading down a list starts no chain.
const DWELL_GAP: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Focus,
    Hover,
    Click,
}

#[derive(Debug, Clone)]
struct Mark {
    video_id: String,
    rank: Rank,
}

fn mark_slot() -> egui::Id {
    egui::Id::new("play_ahead_mark")
}

/// Report a row (or card) that plays `video_id`. Costs nothing unless it is pointed at.
pub(crate) fn mark(response: &egui::Response, video_id: &str) {
    let rank = if response.clicked() {
        Rank::Click
    } else if response.contains_pointer() {
        Rank::Hover
    } else if response.has_focus() {
        Rank::Focus
    } else {
        return;
    };
    put(&response.ctx, video_id, rank);
}

/// Report the row that a list's own keyboard cursor is on.
pub(crate) fn mark_focused(ctx: &egui::Context, video_id: &str) {
    put(ctx, video_id, Rank::Focus);
}

fn put(ctx: &egui::Context, video_id: &str, rank: Rank) {
    ctx.data_mut(|d| {
        if d.get_temp::<Mark>(mark_slot())
            .is_none_or(|m| m.rank <= rank)
        {
            let video_id = video_id.to_string();
            d.insert_temp(mark_slot(), Mark { video_id, rank });
        }
    });
}

fn take_mark(ctx: &egui::Context) -> Option<Mark> {
    ctx.data_mut(|d| {
        let mark = d.get_temp::<Mark>(mark_slot());
        d.remove::<Mark>(mark_slot());
        mark
    })
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Nothing,
    /// Look again after this long.
    Wait(Duration),
    Resolve(Urgency),
}

#[derive(Default)]
struct Tracker {
    resting: Option<(String, Instant)>,
    /// The row already asked for, so a resting pointer asks once.
    sent: Option<String>,
    last_dwell: Option<Instant>,
}

impl Tracker {
    fn step(&mut self, mark: Option<&Mark>, now: Instant) -> Step {
        let Some(Mark { video_id, rank }) = mark else {
            self.resting = None;
            self.sent = None;
            return Step::Nothing;
        };
        if *rank == Rank::Click {
            self.resting = None;
            self.sent = Some(video_id.clone());
            return Step::Resolve(Urgency::Click);
        }
        if self.sent.as_ref() == Some(video_id) {
            return Step::Nothing;
        }
        let since = match &self.resting {
            Some((id, since)) if id == video_id => *since,
            _ => {
                self.resting = Some((video_id.clone(), now));
                now
            }
        };
        let due = self
            .last_dwell
            .map_or(since + DWELL, |last| (since + DWELL).max(last + DWELL_GAP));
        if now < due {
            return Step::Wait(due - now);
        }
        self.sent = Some(video_id.clone());
        self.last_dwell = Some(now);
        Step::Resolve(Urgency::Dwell)
    }
}

/// What the app keeps between frames for resolving ahead.
#[derive(Default)]
pub(crate) struct Ahead {
    tracker: Tracker,
    /// The track restored from the last run, until it has been asked for.
    restored: Option<String>,
}

/// Radio and Local use never touches YouTube until a YouTube tab was opened.
fn youtube_in_use(app: &YtmGuiApp) -> bool {
    app.gui_config
        .app_mode
        .is_some_and(|mode| mode.yt_enabled() || app.session.data().is_some())
}

/// The queue was restored from the last run. Its track is wanted if the app opened on YouTube or
/// the saved mode uses it.
pub(crate) fn restored(app: &mut YtmGuiApp) {
    let wanted = app
        .gui_config
        .app_mode
        .is_some_and(|mode| mode.yt_enabled() || app.active_tab.requires_account());
    if wanted {
        app.recall.ahead.restored = app
            .play_queue
            .current_track()
            .and_then(PlayableItem::video_id)
            .map(str::to_string);
    }
}

/// Once a frame, after every list has marked its rows.
pub(crate) fn run(app: &mut YtmGuiApp, ctx: &egui::Context) {
    let mark = take_mark(ctx);
    let now = Instant::now();
    let out_of_sight = !app.mini_player.open
        && (!app.main_window_visible || ctx.input(|i| i.viewport().minimized == Some(true)));
    if out_of_sight || !youtube_in_use(app) {
        app.recall.ahead.tracker.step(None, now);
        return;
    }
    if let Some(video_id) = app.recall.ahead.restored.take()
        && app.player.snapshot().state == PlayerState::Stopped
    {
        app.player.resolve_ahead(&video_id, Urgency::Click);
    }
    match app.recall.ahead.tracker.step(mark.as_ref(), now) {
        Step::Nothing => {}
        Step::Wait(after) => ctx.request_repaint_after(after),
        Step::Resolve(urgency) => {
            if let Some(mark) = mark {
                app.player.resolve_ahead(&mark.video_id, urgency);
            }
        }
    }
}

#[cfg(test)]
#[path = "play_ahead_tests.rs"]
mod tests;

//! What every part of the app is doing, read from state the UI already holds. Nothing here asks
//! the network, and a part that was never used says so instead of claiming to be fine.

use std::borrow::Cow;

use ytm_media::JobState;

use crate::account_view::AccountView;
use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::media_source::MediaSource;
use crate::notices::localize;
use crate::player::{PlayerSnapshot, PlayerState};
use crate::state::AsyncState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    /// Never checked, or not in use.
    Quiet,
    Ok,
    Busy,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub(crate) struct StatusLine {
    pub area: Key,
    pub level: Level,
    pub text: Cow<'static, str>,
}

/// What the status ribbon needs for one frame.
#[derive(Debug, Default)]
pub(crate) struct SystemStatus {
    /// Shown while there is no message.
    pub activity: Option<StatusLine>,
    /// Every part of the app; only filled while the popup is open.
    pub lines: Vec<StatusLine>,
}

pub(crate) fn for_frame(app: &YtmGuiApp, ctx: &eframe::egui::Context) -> SystemStatus {
    SystemStatus {
        activity: activity(app),
        lines: if crate::status_ribbon::popup_open(ctx) {
            collect(app)
        } else {
            Vec::new()
        },
    }
}

fn line(area: Key, level: Level, text: impl Into<Cow<'static, str>>) -> StatusLine {
    StatusLine {
        area,
        level,
        text: text.into(),
    }
}

/// Fill the `{}` slots of a translated template.
fn fill(template: &str, values: &[usize]) -> String {
    let mut parts = template.split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    for (i, part) in parts.enumerate() {
        if let Some(value) = values.get(i) {
            out.push_str(&value.to_string());
        }
        out.push_str(part);
    }
    out
}

/// One line per part, in reading order.
fn collect(app: &YtmGuiApp) -> Vec<StatusLine> {
    let lang = app.lang();
    vec![
        account(lang, app.account_view()),
        youtube(lang, app),
        library(lang, app),
        playback(lang, &app.player.snapshot()),
        radio_list(lang, app),
        local(lang, app),
        downloads(lang, app),
        cache(lang, app),
        tasks(lang, app),
    ]
}

/// The activity worth showing in the ribbon while it has no message.
fn activity(app: &YtmGuiApp) -> Option<StatusLine> {
    let lang = app.lang();
    let snap = app.player.snapshot();
    let current = playback(lang, &snap);
    let playback_matters = current.level == Level::Busy || current.level >= Level::Warn;
    playback_matters
        .then_some(current)
        .or_else(|| (app.local_lib.scanning).then(|| local(lang, app)))
        .or_else(|| Some(downloads(lang, app)).filter(|l| l.level == Level::Busy))
        .or_else(|| Some(library(lang, app)).filter(|l| l.level == Level::Busy))
        .or_else(|| Some(youtube(lang, app)).filter(|l| l.level >= Level::Warn))
}

fn account(lang: ResolvedLang, view: AccountView) -> StatusLine {
    let (level, key) = match view {
        AccountView::Unknown => (Level::Quiet, Key::StatusUnchecked),
        AccountView::NotConnected => (Level::Quiet, view.label()),
        AccountView::Checking | AccountView::Connecting(_) => (Level::Busy, view.label()),
        AccountView::Connected => (Level::Ok, view.label()),
        AccountView::Unreachable | AccountView::CheckFailed | AccountView::Offline => {
            (Level::Warn, view.label())
        }
        AccountView::Expired => (Level::Error, view.label()),
    };
    line(Key::StatusAccount, level, tr(lang, key))
}

/// YouTube as a server: only real answers count as proof that it works.
fn youtube(lang: ResolvedLang, app: &YtmGuiApp) -> StatusLine {
    let area = Key::StatusYouTube;
    if app.offline_mode {
        return line(area, Level::Warn, tr(lang, Key::StatusFailing));
    }
    if app.session.data().is_none() {
        return line(area, Level::Quiet, tr(lang, Key::StatusUnchecked));
    }
    let answering = tr(lang, Key::StatusAnswering);
    match app.search_controller.last_suggestion_latency_ms {
        Some(ms) => {
            let latency = tr(lang, Key::StatusSearchMsFmt).replace("{}", &ms.to_string());
            line(area, Level::Ok, format!("{answering} · {latency}"))
        }
        None => line(area, Level::Ok, answering),
    }
}

fn library(lang: ResolvedLang, app: &YtmGuiApp) -> StatusLine {
    let area = Key::StatusLibrary;
    match &app.library {
        AsyncState::Idle => line(area, Level::Quiet, tr(lang, Key::StatusUnchecked)),
        AsyncState::Loading(_) => line(area, Level::Busy, tr(lang, Key::BrowseLoading)),
        AsyncState::Ready(list) => {
            let text = fill(tr(lang, Key::StatusPlaylistsFmt), &[list.len()]);
            line(area, Level::Ok, text)
        }
        AsyncState::Failed(e) => line(area, Level::Error, localize(lang, e).into_owned()),
    }
}

fn playback(lang: ResolvedLang, snap: &PlayerSnapshot) -> StatusLine {
    let (level, text): (Level, Cow<'static, str>) = match &snap.state {
        PlayerState::Stopped => (Level::Quiet, tr(lang, Key::StatusStopped).into()),
        PlayerState::Loading { .. } => (Level::Busy, tr(lang, Key::PlayerConnecting).into()),
        PlayerState::Buffering { .. } => (Level::Busy, tr(lang, Key::PlayerBuffering).into()),
        PlayerState::Playing { .. } => (Level::Ok, tr(lang, Key::StatusPlaying).into()),
        PlayerState::Paused { .. } => (Level::Quiet, tr(lang, Key::StatusPaused).into()),
        PlayerState::Retrying { attempt, .. } => (
            Level::Warn,
            format!(
                "{} ({attempt}/{})",
                tr(lang, Key::RadioRetryingBadge),
                crate::playback_retry::MAX_RADIO_RETRIES
            )
            .into(),
        ),
        PlayerState::Offline => {
            let reason = snap
                .last_error_kind
                .as_ref()
                .map(|k| localize(lang, &k.user_message()).into_owned());
            let label = tr(lang, Key::RadioOfflineBadge);
            (
                Level::Error,
                reason.map_or(label.into(), |r| format!("{label}: {r}").into()),
            )
        }
        PlayerState::Error(e) => (Level::Error, localize(lang, e).into_owned().into()),
    };
    let radio = matches!(snap.current_source, Some(MediaSource::Radio { .. }))
        && snap.state != PlayerState::Stopped;
    let text = if radio {
        format!("{} · {text}", tr(lang, Key::RadioTitle)).into()
    } else {
        text
    };
    line(Key::StatusMusic, level, text)
}

fn radio_list(lang: ResolvedLang, app: &YtmGuiApp) -> StatusLine {
    let area = Key::StatusRadioList;
    match &app.radio.country_stations {
        AsyncState::Idle => line(area, Level::Quiet, tr(lang, Key::StatusUnchecked)),
        AsyncState::Loading(_) => line(area, Level::Busy, tr(lang, Key::BrowseLoading)),
        AsyncState::Ready(list) => {
            let count = fill(tr(lang, Key::StatusStationsFmt), &[list.len()]);
            line(
                area,
                Level::Ok,
                format!("{} · {count}", app.radio.selected_country),
            )
        }
        AsyncState::Failed(e) => line(area, Level::Error, localize(lang, e).into_owned()),
    }
}

fn local(lang: ResolvedLang, app: &YtmGuiApp) -> StatusLine {
    let area = Key::StatusLocal;
    if app.local_lib.scanning {
        return line(area, Level::Busy, tr(lang, Key::StatusScanning));
    }
    let count = app.local_lib.tracks.len();
    if count == 0 && app.local_lib.last_report.is_none() {
        return line(area, Level::Quiet, tr(lang, Key::StatusUnchecked));
    }
    let tracks = format!("{count} {}", tr(lang, Key::LocalTracksSuffix));
    match &app.local_lib.last_report {
        Some(report) => line(area, Level::Ok, format!("{tracks} · {report}")),
        None => line(area, Level::Ok, tracks),
    }
}

fn downloads(lang: ResolvedLang, app: &YtmGuiApp) -> StatusLine {
    let count = |want: fn(&JobState) -> bool| {
        let jobs = &app.media_dl.jobs;
        jobs.iter().filter(|j| want(&j.state)).count()
    };
    let running = count(|s| matches!(s, JobState::Running { .. }));
    let waiting = count(|s| matches!(s, JobState::Queued));
    let failed = count(|s| matches!(s, JobState::Failed { .. }));
    let level = if running > 0 {
        Level::Busy
    } else if failed > 0 {
        Level::Warn
    } else {
        Level::Quiet
    };
    let text: Cow<'static, str> = if running + waiting + failed == 0 {
        tr(lang, Key::StatusNothing).into()
    } else {
        fill(
            tr(lang, Key::StatusDownloadsFmt),
            &[running, waiting, failed],
        )
        .into()
    };
    line(Key::StatusDownloads, level, text)
}

fn cache(lang: ResolvedLang, app: &YtmGuiApp) -> StatusLine {
    if app.browse_from_cache {
        return line(
            Key::StatusCache,
            Level::Warn,
            tr(lang, Key::StatusSavedPage),
        );
    }
    let count = app.playlist_cache.len();
    let level = if count > 0 { Level::Ok } else { Level::Quiet };
    let text = fill(tr(lang, Key::StatusPlaylistsFmt), &[count]);
    line(Key::StatusCache, level, text)
}

fn tasks(lang: ResolvedLang, app: &YtmGuiApp) -> StatusLine {
    let area = Key::StatusTasks;
    if let Some((done, total, message)) = &app.batch_progress {
        return line(area, Level::Busy, format!("{message} ({done}/{total})"));
    }
    if let Some(kind) = app.dep_installing {
        return line(area, Level::Busy, format!("{} ...", kind.binary_name()));
    }
    if !app.loading_playlists.is_empty() {
        let text = fill(
            tr(lang, Key::StatusPlaylistsFmt),
            &[app.loading_playlists.len()],
        );
        let loading = tr(lang, Key::BrowseLoading);
        return line(area, Level::Busy, format!("{loading} {text}"));
    }
    if !app.sync_queue.is_empty() {
        let text = fill(tr(lang, Key::StatusStagedFmt), &[app.sync_queue.len()]);
        return line(area, Level::Quiet, text);
    }
    line(area, Level::Quiet, tr(lang, Key::StatusNothing))
}

#[cfg(test)]
#[path = "system_status_tests.rs"]
mod tests;

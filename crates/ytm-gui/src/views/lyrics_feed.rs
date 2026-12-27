//! Lyrics requests and worker answers: each source is asked once per track and the panel shows
//! the pinned source when it answered, otherwise the automatic best.

use ytm_core::lyrics::lrclib::TrackQuery;
use ytm_core::{LyricsPayload, LyricsProvider};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::media_source::MediaSource;
use crate::state::{AsyncState, WorkerCmd};
use crate::views::lyrics_panel_model::is_radio_source;

/// Put the selected candidate on screen (clones only when the selection changed).
pub(super) fn refresh_displayed(app: &mut YtmGuiApp) {
    let Some((_, payload)) = app.lyrics_ui.selected() else {
        return;
    };
    if !matches!(&app.lyrics_payload, AsyncState::Ready(Some(shown)) if shown == payload) {
        app.lyrics_payload = AsyncState::Ready(Some(payload.clone()));
        app.lyrics_ui.payload_rev = app.lyrics_ui.payload_rev.wrapping_add(1);
        app.lyrics_ui.last_active = None;
    }
}

/// Worker answer for one source.
pub(crate) fn payload_loaded(
    app: &mut YtmGuiApp,
    video_id: &str,
    provider: LyricsProvider,
    result: Result<Option<LyricsPayload>, String>,
) {
    let current = app.play_queue.current_track();
    if !current.is_some_and(|t| t.source.has_lyrics_key(video_id))
        || app.lyrics_ui.video_id.as_deref() != Some(video_id)
    {
        return;
    }
    app.lyrics_ui.record_tried(provider);
    match result {
        Ok(Some(payload)) => {
            app.lyrics_ui.offer(provider, payload);
            refresh_displayed(app);
        }
        Ok(None) if app.lyrics_ui.candidates.is_empty() => {
            app.lyrics_payload = AsyncState::Ready(None);
        }
        Err(err)
            if app.lyrics_ui.candidates.is_empty()
                && matches!(
                    app.lyrics_payload,
                    AsyncState::Idle | AsyncState::Loading(_)
                ) =>
        {
            app.lyrics_payload = AsyncState::Failed(err);
        }
        Ok(None) | Err(_) => {}
    }
}

/// Saved per-track settings (timing offset and pinned source).
pub(crate) fn meta_loaded(
    app: &mut YtmGuiApp,
    video_id: &str,
    offset_ms: i64,
    pin: Option<LyricsProvider>,
) {
    if app.lyrics_ui.video_id.as_deref() == Some(video_id) {
        app.lyrics_ui.offset_ms = offset_ms;
        app.lyrics_ui.pin = pin;
        refresh_displayed(app);
    }
}

/// Ask each source once per track; user files and LRCLIB need no account, YouTube Music needs
/// the lyrics tab id from watch-next. Local files use their own sidecar, tag and LRCLIB lookup
/// and never contact YouTube. Live radio streams never request lyrics.
pub(super) fn request_providers(app: &mut YtmGuiApp, lang: ResolvedLang) {
    if let Some(track) = app.play_queue.current_track()
        && is_radio_source(track)
    {
        if app.lyrics_ui.video_id.is_some() || !matches!(app.lyrics_payload, AsyncState::Idle) {
            app.lyrics_ui.reset_for(None);
            app.lyrics_payload = AsyncState::Idle;
        }
        return;
    }
    let source = app.play_queue.current_track().map(|t| &t.source);
    let unchanged = match (source, app.lyrics_ui.video_id.as_deref()) {
        (Some(source), Some(key)) => source.has_lyrics_key(key),
        (source, None) => source.and_then(MediaSource::lyrics_key).is_none(),
        (None, Some(_)) => false,
    };
    if !unchanged {
        let key = source.and_then(MediaSource::lyrics_key);
        app.lyrics_ui.reset_for(key.as_deref());
        app.lyrics_payload = AsyncState::Idle;
    }
    let Some(track) = app.play_queue.current_track() else {
        return;
    };
    let Some(key) = app.lyrics_ui.video_id.as_deref() else {
        return;
    };
    if !app.lyrics_ui.account_free_requested {
        app.lyrics_ui.account_free_requested = true;
        let query = TrackQuery {
            title: track.title.clone(),
            artist: track.primary_artist_name().unwrap_or_default().to_string(),
            album: track.album.as_ref().map(|a| a.name.clone()),
            duration_sec: track.duration_sec,
            segmented: false,
        };
        let force = std::mem::take(&mut app.lyrics_ui.force_lookup);
        let cmd = match &track.source {
            MediaSource::LocalFile { path } => WorkerCmd::LoadLocalFileLyrics {
                track_key: key.to_string(),
                path: path.into(),
                query,
                force,
            },
            _ => WorkerCmd::LoadLyricsAccountFree {
                video_id: key.to_string(),
                query,
                force,
            },
        };
        let _ = app.cmd_tx.send(cmd);
        if matches!(app.lyrics_payload, AsyncState::Idle) {
            app.lyrics_payload = AsyncState::Loading(tr(lang, Key::LyricsLoading).to_string());
        }
    }
    if !app.lyrics_ui.ytm_requested
        && let Some(video_id) = track.video_id()
        && let Some(browse_id) = app.lyrics_browse_id.as_ref()
    {
        app.lyrics_ui.ytm_requested = true;
        let _ = app.cmd_tx.send(WorkerCmd::LoadLyricsPayload {
            video_id: video_id.to_string(),
            browse_id: browse_id.clone(),
        });
    }
}

#[cfg(test)]
#[path = "lyrics_feed_tests.rs"]
mod tests;

//! Lyrics requests and worker answers: each source is asked once per track and the panel shows
//! the pinned source when it answered, otherwise the automatic best.

use ytm_core::lyrics::lrclib::TrackQuery;
use ytm_core::{LyricsPayload, LyricsProvider};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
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
    let current = app.play_queue.current_track().and_then(|t| t.video_id());
    if current != Some(video_id) || app.lyrics_ui.video_id.as_deref() != Some(video_id) {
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
/// the lyrics tab id from watch-next. Live radio streams never request lyrics.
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
    let current = app.play_queue.current_track().and_then(|t| t.video_id());
    if current != app.lyrics_ui.video_id.as_deref() {
        app.lyrics_ui.reset_for(current);
        app.lyrics_payload = AsyncState::Idle;
    }
    let Some(track) = app.play_queue.current_track() else {
        return;
    };
    let Some(video_id) = track.video_id() else {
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
        let _ = app.cmd_tx.send(WorkerCmd::LoadLyricsAccountFree {
            video_id: video_id.to_string(),
            query,
            force: std::mem::take(&mut app.lyrics_ui.force_lookup),
        });
        if matches!(app.lyrics_payload, AsyncState::Idle) {
            app.lyrics_payload = AsyncState::Loading(tr(lang, Key::LyricsLoading).to_string());
        }
    }
    if !app.lyrics_ui.ytm_requested
        && let Some(browse_id) = app.lyrics_browse_id.as_ref()
    {
        app.lyrics_ui.ytm_requested = true;
        let _ = app.cmd_tx.send(WorkerCmd::LoadLyricsPayload {
            video_id: video_id.to_string(),
            browse_id: browse_id.clone(),
        });
    }
}

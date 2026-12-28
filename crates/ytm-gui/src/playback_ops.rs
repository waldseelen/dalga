use std::time::Instant;

use ytm_core::Track;

use crate::app::YtmGuiApp;
use crate::media_source::{MediaSource, PlayableItem};
use crate::navigation::ToastState;
use crate::play_origin::ListOrigin;
use crate::playback_favorites::{dispatch_local_favorite, handle_toggle_like};
use crate::reveal::{MetadataLinkTarget, open_track_link, reveal_playing_entry};
use crate::state::{AsyncState, GuiTab, WorkerCmd};
use crate::sync_queue::StagedOp;
use crate::views::player_bar::PlayerBarOutcome;

#[path = "playback_origin.rs"]
mod origin_ops;
pub(crate) use origin_ops::step_queue;
pub use origin_ops::toggle_mute_state;
use origin_ops::{play_list_with_origin, play_shuffled_with_origin};

/// High-level playback or navigation intent emitted by table rows, cards, or player bar.
#[derive(Debug, Clone)]
pub enum PlayAction {
    PlayFromList {
        tracks: Vec<Track>,
        start_idx: usize,
    },
    PlayFromOrigin {
        tracks: Vec<Track>,
        origin: ListOrigin,
        start_idx: usize,
    },
    PlayPlaylistShuffled {
        tracks: Vec<Track>,
    },
    PlayPlaylistShuffledFrom {
        tracks: Vec<Track>,
        origin: ListOrigin,
    },
    /// Reveal the currently playing entry in its origin list (V5).
    RevealCurrent,
    /// Open an artist (by index) or album link from a track with V5 fallbacks.
    OpenTrackLink {
        item: PlayableItem,
        target: MetadataLinkTarget,
    },
    /// Toggle play/pause on the currently active track without restarting it.
    TogglePause,
    /// Navigate directly to another workspace tab (used by per-playlist tools in `…`).
    OpenTab(GuiTab),
    PlayNext(Track),
    AppendQueue(Track),
    ToggleLike(Track),
    StartRadio(Track),
    HarvestArtist {
        artist_id: String,
        artist_name: String,
    },
    OpenBrowse(String),
    OpenBrowseWithParams {
        browse_id: String,
        params: Option<String>,
    },
    SearchMyLibrary(String),
    PlayLocalTrack(ytm_store::LocalTrack),
    PlayRadioStation(ytm_core::RadioStation),
    OpenDownloadUrl(String),
}

/// Dispatch playback, queue, like, radio, and browse intents onto `app`.
pub fn dispatch_play_actions(actions: Vec<PlayAction>, app: &mut YtmGuiApp) {
    for action in actions {
        match action {
            PlayAction::PlayFromList { tracks, start_idx } => {
                play_list_with_origin(tracks, ListOrigin::None, start_idx, app);
            }
            PlayAction::PlayFromOrigin {
                tracks,
                origin,
                start_idx,
            } => {
                play_list_with_origin(tracks, origin, start_idx, app);
            }
            PlayAction::PlayPlaylistShuffled { tracks } => {
                play_shuffled_with_origin(tracks, ListOrigin::None, app);
            }
            PlayAction::PlayPlaylistShuffledFrom { tracks, origin } => {
                play_shuffled_with_origin(tracks, origin, app);
            }
            PlayAction::RevealCurrent => reveal_playing_entry(app),
            PlayAction::OpenTrackLink { item, target } => open_track_link(&item, target, app),
            PlayAction::TogglePause => crate::transport::play_pause(app),
            PlayAction::OpenTab(tab) => app.active_tab = tab,
            PlayAction::PlayNext(track) => {
                let title = track.title.clone();
                let item = PlayableItem::from(&track);
                if app.play_queue.play_next(track) {
                    start_playing_item(&item, app);
                }
                app.toast = Some(ToastState::info(true, format!("Queued next: {title}")));
            }
            PlayAction::AppendQueue(track) => {
                let title = track.title.clone();
                let item = PlayableItem::from(&track);
                if app.play_queue.append(track) {
                    start_playing_item(&item, app);
                }
                app.toast = Some(ToastState::info(true, format!("Added to queue: {title}")));
            }
            PlayAction::ToggleLike(track) => {
                handle_toggle_like(
                    track,
                    app.mutation_policy,
                    &mut app.play_queue,
                    &mut app.sync_queue,
                    &mut app.toast,
                    &app.cmd_tx,
                );
            }
            PlayAction::StartRadio(track) => {
                if app
                    .play_queue
                    .current_track()
                    .and_then(PlayableItem::video_id)
                    != Some(track.video_id.as_str())
                {
                    app.play_queue.start_with(vec![track.clone()], 0, 1);
                    start_item(&PlayableItem::from(&track), app, true);
                } else {
                    let _ = app.cmd_tx.send(WorkerCmd::LoadWatchNext {
                        video_id: track.video_id,
                        playlist_id: None,
                        seed_radio: true,
                    });
                }
                app.toast = Some(ToastState::info(true, "Fetching Radio station tracks..."));
            }
            PlayAction::HarvestArtist {
                artist_id,
                artist_name,
            } => {
                let _ = app.cmd_tx.send(WorkerCmd::HarvestArtist {
                    artist_id,
                    options: ytm_core::ArtistHarvestOptions::default(),
                });
                app.toast = Some(ToastState::info(
                    true,
                    format!("Harvesting all releases for {artist_name}..."),
                ));
            }
            PlayAction::OpenBrowse(browse_id) => {
                open_browse_target(browse_id, None, app);
            }
            PlayAction::OpenBrowseWithParams { browse_id, params } => {
                open_browse_target(browse_id, params, app);
            }
            PlayAction::SearchMyLibrary(query) => {
                app.search_controller.query = query.clone();
                app.catalog_query = query;
                app.active_tab = GuiTab::Search;
            }
            PlayAction::PlayLocalTrack(lt) => {
                let item = PlayableItem::from_local_track(&lt);
                app.play_queue.start_with_items(vec![item.clone()], 0, 1);
                start_playing_item(&item, app);
            }
            PlayAction::PlayRadioStation(station) => {
                crate::views::radio::play_radio_station(station, app);
            }
            PlayAction::OpenDownloadUrl(url) => {
                app.media_dl.url_input = url;
                app.active_tab = GuiTab::Download;
            }
        }
    }
}

pub(crate) fn open_browse_target(browse_id: String, params: Option<String>, app: &mut YtmGuiApp) {
    app.browse_target = browse_id.clone();
    app.browse_state = AsyncState::Loading(
        crate::i18n::tr(app.lang(), crate::i18n::Key::BrowseLoading).to_string(),
    );
    app.active_tab = GuiTab::Browse;
    let _ = app.cmd_tx.send(WorkerCmd::LoadBrowse { browse_id, params });
}

/// Start playback of `item`, reset lyrics state, persist playback session, and request watch-next metadata.
pub fn start_playing_item(item: &PlayableItem, app: &mut YtmGuiApp) {
    start_item(item, app, false);
}

/// `seed_radio` fills the queue from the same watch-next answer that names the lyrics.
fn start_item(item: &PlayableItem, app: &mut YtmGuiApp, seed_radio: bool) {
    app.last_ended_counter = app.player.snapshot().ended_counter;
    app.last_prefetched_video_id = None;
    app.lyrics_browse_id = None;
    app.lyrics_state = AsyncState::Idle;
    app.lyrics_payload = AsyncState::Idle;
    // Forget what was asked for the previous play so the panel requests lyrics again; without
    // this the cleared payload stayed empty whenever the requests had already gone out.
    app.lyrics_ui = crate::views::lyrics_panel::LyricsUi::default();
    app.lyrics_video_id = item.video_id().map(str::to_string);
    crate::radio_vet::begin_playback(item, app);
    if !matches!(item.source, MediaSource::Radio { .. }) {
        app.radio_ctx = None; // stale radio context never leaks to YouTube/local playback (H-D4)
    }
    let snap = app.play_queue.to_snapshot(app.player.snapshot().volume);
    let _ = app
        .cmd_tx
        .send(WorkerCmd::SavePlaybackSession(Box::new(snap)));
    // Record play history + fetch watch-next only for YouTube items (radio has no video_id).
    if let Some(vid) = item.video_id() {
        let artists_json =
            serde_json::to_string(&item.artists.iter().map(|a| &a.name).collect::<Vec<_>>())
                .unwrap_or_default();
        let _ = app.cmd_tx.send(WorkerCmd::RecordPlayHistory {
            video_id: vid.to_string(),
            title: item.title.clone(),
            artists_json,
            album: item.album.as_ref().map(|a| a.name.clone()),
            duration_sec: item.duration_sec,
        });
        let _ = app.cmd_tx.send(WorkerCmd::LoadWatchNext {
            video_id: vid.to_string(),
            playlist_id: None,
            seed_radio,
        });
    } else if !matches!(item.source, MediaSource::LocalFile { .. }) {
        // A local file starts its own lookup, which may already be running for this very track.
        let _ = app.cmd_tx.send(WorkerCmd::CancelLyrics);
    }
}

/// Auto-advance queue on `mpv` EOF, drive retry reloads, and pre-resolve next track once Playing.
pub fn poll_track_end_advance(app: &mut YtmGuiApp) {
    let snap = app.player.snapshot();
    if let Some(at) = snap.retry_at
        && Instant::now() >= at
    {
        app.player.reload();
    }
    if snap.ended_counter > app.last_ended_counter {
        app.last_ended_counter = snap.ended_counter;
        if snap.sleeping(Instant::now()) {
            // Sleep timer: the next press of play gets the next track; nothing starts now.
            app.play_queue.advance();
            app.player.stop();
        } else if let Some(next_item) = app.play_queue.advance().cloned() {
            start_playing_item(&next_item, app);
        } else {
            app.player.stop();
        }
        return;
    }
    if matches!(snap.state, crate::player::PlayerState::Playing { .. }) {
        app.status_bus
            .clear_category(crate::contracts::StatusCategory::Playback);
        if let Some(next) = app.play_queue.peek_next().cloned()
            && let Some(vid) = next.video_id()
            && app.last_prefetched_video_id.as_deref() != Some(vid)
        {
            app.last_prefetched_video_id = Some(vid.to_string());
            app.player.prefetch_next(vid);
        }
    }
}

/// Apply transport, seek, volume, mute, stage-add, shuffle/repeat, and tab-jump actions from `player_bar`.
pub fn apply_player_bar_outcome(out: PlayerBarOutcome, app: &mut YtmGuiApp) {
    if out.toggle_pause {
        crate::transport::play_pause(app);
    }
    if out.stop {
        app.player.stop();
    }
    if let Some(sec) = out.seek_to {
        app.player.seek_absolute(sec);
    }
    if let Some(vol) = out.volume_to {
        app.muted = vol <= 0.1;
        if vol > 0.1 {
            app.prev_volume = vol;
        }
        app.player.set_volume(vol);
    }
    if out.toggle_mute {
        if app.muted {
            app.player.set_volume(app.prev_volume.max(10.0));
            app.muted = false;
        } else {
            app.prev_volume = app.player.snapshot().volume;
            app.player.set_volume(0.0);
            app.muted = true;
        }
    }
    if let Some((pid, ptitle, track)) = out.stage_add {
        let title = track.title.clone();
        let eid = app.sync_queue.push(StagedOp::AddTracks {
            playlist_id: pid,
            playlist_title: ptitle.clone(),
            tracks: vec![track],
            allow_duplicates: false,
        });
        app.toast = Some(ToastState::staged(
            format!("Added '{title}' to Changes for '{ptitle}'."),
            Some(eid),
        ));
    }
    if out.toggle_shuffle {
        app.play_queue.toggle_shuffle(current_unix_secs());
    }
    if out.cycle_repeat {
        app.play_queue.cycle_repeat();
    }
    if out.previous {
        step_queue(app, false);
    }
    if out.next {
        step_queue(app, true);
    }
    if out.toggle_queue_drawer {
        app.right_drawer.toggle_queue();
    }
    if out.toggle_lyrics_drawer {
        app.right_drawer.toggle_lyrics();
    }
    // Audio effects
    if let Some(filters) = out.apply_audio_filters {
        app.audio_effects.eq_preset = crate::audio_fx::EqPreset::ALL
            .iter()
            .find(|p| p.filter_string() == filters)
            .copied()
            .unwrap_or_default();
        app.player.set_audio_filters(filters);
    }
    if let Some(speed) = out.set_speed {
        app.audio_effects.speed = crate::audio_fx::PlaybackSpeed::new(speed);
        app.player.set_playback_speed(speed);
    }
    if let Some(duration) = out.set_sleep_timer {
        app.player.set_sleep_timer(duration);
        app.toast = Some(crate::navigation::ToastState::info(
            true,
            format!("Sleep timer set for {} min.", duration.as_secs() / 60),
        ));
    }
    if out.cancel_sleep_timer {
        app.player.cancel_sleep_timer();
        app.toast = Some(crate::navigation::ToastState::info(
            true,
            "Sleep timer cancelled.",
        ));
    }
    if out.open_lightbox
        && let Some(track) = app.play_queue.current_track()
        && let Some(url) = track.effective_thumbnail_url()
    {
        let sub = track.primary_artist_name().unwrap_or_default().to_string();
        app.lightbox.open(track.title.clone(), sub, url);
    }
    if let Some(url) = out.open_ytm_url {
        let browser = app.gui_config.preferred_external_browser.as_deref();
        if let Err(err) = crate::browser_launch::open_url_in_browser(&url, browser) {
            app.toast = Some(ToastState::info(
                false,
                format!("Open browser failed: {err}"),
            ));
        }
    }
    if let Some(url) = out.copy_ytm_url {
        app.pending_copy_url = Some(url);
        app.toast = Some(ToastState::info(
            true,
            crate::i18n::tr(app.lang(), crate::i18n::Key::LinkCopiedToast),
        ));
    }
    if out.apply_pending_configure {
        app.player.apply_pending_configure();
    }
    if out.toggle_video_mode {
        let next = !app.player.snapshot().video_mode;
        app.player.set_video_mode(next);
    }
    if let Some(source) = out.toggle_local_favorite {
        dispatch_local_favorite(source, app);
    }
    dispatch_play_actions(out.actions, app);
}

fn current_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(7, |d| d.as_secs())
}

#[cfg(test)]
#[path = "playback_ops_tests.rs"]
mod tests;

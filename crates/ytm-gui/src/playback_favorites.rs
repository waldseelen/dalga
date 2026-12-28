use std::sync::mpsc::Sender;

use ytm_core::Track;

use crate::app::YtmGuiApp;
use crate::media_source::MediaSource;
use crate::navigation::ToastState;
use crate::play_queue::PlayQueue;
use crate::state::{MutationPolicy, WorkerCmd};
use crate::sync_queue::{StagedOp, SyncQueue};

/// Enforces `MutationPolicy` when toggling like/unlike status for a track.
pub(crate) fn handle_toggle_like(
    track: Track,
    policy: MutationPolicy,
    play_queue: &mut PlayQueue,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    cmd_tx: &Sender<WorkerCmd>,
) {
    if track.video_id.is_empty() {
        return; // radio/local items must never touch the YT Music account or SyncQueue (H-D1)
    }
    let next_liked = !play_queue.is_liked(&track.video_id);
    match policy {
        MutationPolicy::StrictLock => {
            let title = track.title.clone();
            let eid = sync_queue.push(StagedOp::SetLikeStatus {
                video_id: track.video_id,
                title: track.title,
                liked: next_liked,
            });
            *toast = Some(ToastState::staged(
                if next_liked {
                    format!("Added to Changes: like '{title}'.")
                } else {
                    format!("Added to Changes: unlike '{title}'.")
                },
                Some(eid),
            ));
        }
        MutationPolicy::QuickLike => {
            play_queue.set_liked(&track.video_id, next_liked);
            let _ = cmd_tx.send(WorkerCmd::SetLikeStatus {
                video_id: track.video_id,
                liked: next_liked,
            });
        }
    }
}

/// Route a non-YouTube favorite toggle to the matching radio/local store (H-D1).
pub(crate) fn dispatch_local_favorite(source: MediaSource, app: &mut YtmGuiApp) {
    match source {
        MediaSource::Radio { stationuuid, .. } => {
            let station = app
                .radio
                .selected_station
                .as_ref()
                .filter(|s| s.stationuuid == stationuuid)
                .or_else(|| {
                    app.radio
                        .favorites
                        .iter()
                        .find(|s| s.stationuuid == stationuuid)
                })
                .or_else(|| {
                    app.radio
                        .recent
                        .iter()
                        .find(|s| s.stationuuid == stationuuid)
                })
                .cloned();
            if let Some(station) = station {
                let _ = app.cmd_tx.send(WorkerCmd::RadioToggleFavorite(station));
            }
        }
        MediaSource::LocalFile { path } => {
            let _ = app.cmd_tx.send(WorkerCmd::LocalToggleFavorite { path });
        }
        MediaSource::YouTube { .. } | MediaSource::Video { .. } => {}
    }
}

/// Returns `true` if a radio station step was handled (caller then skips the `PlayQueue`).
pub(crate) fn step_radio(app: &mut YtmGuiApp, forward: bool) -> bool {
    let is_radio = matches!(
        app.player.snapshot().current_source,
        Some(MediaSource::Radio { .. })
    );
    if !is_radio {
        return false;
    }
    let Some(station) = app
        .radio_ctx
        .as_mut()
        .and_then(|c| c.step(forward))
        .cloned()
    else {
        return false;
    };
    crate::views::radio::play_radio_station(station, app);
    true
}

/// Immediately start shuffled playback of `pl_id` if cached, or arm `pending_shuffle_playlist_id`.
pub(crate) fn handle_sidebar_shuffle_play(pl_id: String, app: &mut YtmGuiApp) {
    if let Some(tracks) = app.playlist_cache.get(&pl_id).map(|p| p.tracks.clone()) {
        app.pending_shuffle_playlist_id = None;
        crate::playback_ops::dispatch_play_actions(
            vec![crate::playback_ops::PlayAction::PlayPlaylistShuffledFrom {
                tracks,
                origin: crate::play_origin::ListOrigin::YouTubePlaylist { playlist_id: pl_id },
            }],
            app,
        );
    } else {
        app.pending_shuffle_playlist_id = Some(pl_id);
    }
}

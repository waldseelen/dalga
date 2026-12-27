//! Remote lyrics providers for YouTube tracks: manual YouTube captions (never auto-generated),
//! native YouTube Music lyrics, and LRCLIB fallback, all under hard per-provider timeouts.

use std::sync::mpsc::Sender;
use std::sync::{Arc, OnceLock};

use eframe::egui;
use ytm_core::lyrics::http::{LyricsTransport, ReqwestLyricsTransport};
use ytm_core::lyrics::lrclib::{LRCLIB_USER_AGENT, TrackQuery, fetch_lrclib};
use ytm_core::lyrics::race::PROVIDER_TIMEOUT;
use ytm_core::{HttpTransport, InnerTubeClient, InnerTubeClientTrait, LyricsProvider};
use ytm_store::SqliteStore;

use super::state::{LyricsCoordinator, coordinator};
use super::{emit_if_current, provider_of, save_if_better};
use crate::worker_msgs::WorkerEvent;

const CAPTIONS_USER_AGENT: &str = concat!(
    "Dalga/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/waldseelen/dalga)"
);

pub(crate) fn lrclib_transport() -> Option<Arc<ReqwestLyricsTransport>> {
    static CLIENT: OnceLock<Option<Arc<ReqwestLyricsTransport>>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            ReqwestLyricsTransport::new(LRCLIB_USER_AGENT)
                .map(Arc::new)
                .ok()
        })
        .clone()
}

pub(crate) fn captions_transport() -> Option<Arc<ReqwestLyricsTransport>> {
    static CLIENT: OnceLock<Option<Arc<ReqwestLyricsTransport>>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            ReqwestLyricsTransport::new_no_redirect(CAPTIONS_USER_AGENT)
                .map(Arc::new)
                .ok()
        })
        .clone()
}

/// Fetch LRCLIB under a hard timeout using the shared LRCLIB client.
pub(crate) async fn fetch_lrclib_bounded(
    query: &TrackQuery,
) -> Result<Option<ytm_core::LyricsPayload>, String> {
    let Some(http) = lrclib_transport() else {
        return Err("lyrics HTTP client could not be created".to_string());
    };
    tokio::time::timeout(PROVIDER_TIMEOUT, fetch_lrclib(http.as_ref(), query))
        .await
        .map_or_else(
            |_| Err("lrclib request timed out".to_string()),
            |r| r.map_err(|e| e.to_string()),
        )
}

/// Shared target passed to [`run_captions_lookup`].
pub(crate) struct CaptionLookup<'a> {
    pub(crate) coord: &'a LyricsCoordinator,
    pub(crate) store: &'a SqliteStore,
    pub(crate) video_id: &'a str,
    pub(crate) req_gen: u64,
    pub(crate) ui_lang: &'a str,
    pub(crate) tx: &'a Sender<WorkerEvent>,
}

/// Fetch manual YouTube captions under a hard timeout (injectable for tests).
/// Only emits usable payloads (`Ok(Some(_))`) so a failing or empty caption lookup never flashes
/// an error or hides LRCLIB / YouTube Music while they are still racing.
pub(crate) async fn run_captions_lookup<T: HttpTransport>(
    ctx: CaptionLookup<'_>,
    client: &InnerTubeClient<T>,
    http: &dyn LyricsTransport,
) -> bool {
    if !ctx.coord.is_current(ctx.video_id, ctx.req_gen) {
        return false;
    }
    let result = tokio::time::timeout(PROVIDER_TIMEOUT, async {
        let player = client.get_player_response(ctx.video_id).await?;
        if !ctx.coord.is_current(ctx.video_id, ctx.req_gen) {
            return Ok(None);
        }
        ytm_core::lyrics::fetch_captions_from_player(&player, http, ctx.ui_lang).await
    })
    .await
    .map_or_else(
        |_| Err("captions request timed out".to_string()),
        |r| r.map_err(|e| e.to_string()),
    );
    if !ctx.coord.is_current(ctx.video_id, ctx.req_gen) {
        return false;
    }
    match result {
        Ok(Some(payload)) => {
            save_if_better(ctx.store, ctx.video_id, None, &payload);
            emit_if_current(
                ctx.coord,
                ctx.tx,
                ctx.video_id,
                ctx.req_gen,
                LyricsProvider::YouTubeCaptions,
                Ok(Some(payload)),
            )
        }
        Ok(None) => false,
        Err(err) => {
            tracing::debug!(video_id = ctx.video_id, error = %err, "manual captions unavailable");
            false
        }
    }
}

/// Fetch YouTube Music native lyrics under a hard timeout using a pre-allocated generation
/// token, dropping stale answers and retiming only on a display copy (cache keeps the raw payload).
pub(crate) fn spawn_ytm_lyrics_lookup<T: HttpTransport + 'static>(
    client: Arc<InnerTubeClient<T>>,
    store: Arc<SqliteStore>,
    video_id: String,
    browse_id: String,
    req_gen: u64,
    tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) {
    let coord = coordinator();
    let vid_for_task = video_id.clone();
    let handle = tokio::spawn(async move {
        if let Ok(Some(cached)) = store.load_cached_lyrics(&video_id)
            && emit_if_current(
                coord,
                &tx,
                &video_id,
                req_gen,
                provider_of(&cached),
                Ok(Some(cached)),
            )
        {
            ctx.request_repaint();
        }
        let res = tokio::time::timeout(PROVIDER_TIMEOUT, client.get_lyrics_payload(&browse_id))
            .await
            .map_or_else(
                |_| Err("lyrics request timed out".to_string()),
                |r| r.map_err(|e| e.to_string()),
            );
        if !coord.is_current(&video_id, req_gen) {
            return;
        }
        if let Ok(Some(payload)) = &res {
            save_if_better(&store, &video_id, Some(&browse_id), payload);
        }
        if (res.is_ok() || store.load_cached_lyrics(&video_id).ok().flatten().is_none())
            && emit_if_current(
                coord,
                &tx,
                &video_id,
                req_gen,
                LyricsProvider::YouTubeMusic,
                res,
            )
        {
            ctx.request_repaint();
        }
    });
    coord.track_task(&vid_for_task, req_gen, handle.abort_handle());
}

//! Shared V4 track rows for Home shelves, Browse/Artist/Album pages, and Search results.
//!
//! Reads an optional per-frame [`RowListContext`] stashed by `tab_router.rs` so callers like
//! `views/search.rs` (owned by another lane) automatically gain origin playback, playing-state
//! toggle, column preferences, and one-shot reveal highlight without changing their signature.

use eframe::egui;
use ytm_core::Track;

use crate::contracts::AccentPalette;
use crate::media_source::PlayableItem;
use crate::play_origin::ListOrigin;
use crate::playback_ops::PlayAction;
use crate::reveal::MetadataLinkTarget;
use crate::theme::Palette;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu_ex};
use crate::views::home_cards::ShelfUiEnv;
use crate::views::inspect_helpers::fmt_duration_buf;
use crate::views::track_row::{
    RowPlayState, TrackRowAction, TrackRowFields, TrackRowInput, track_row,
};
use crate::views::track_row_scroll::paint_reveal_highlight;

/// Optional per-frame context stashed in `egui::Context` temp data before rendering Browse/Search.
#[derive(Debug, Clone)]
pub(crate) struct RowListContext {
    pub pal: Palette,
    pub fields: TrackRowFields,
    pub origin: ListOrigin,
    pub playing_video_id: Option<String>,
    pub is_playing: bool,
    pub reveal_scroll_to: Option<usize>,
    pub reveal_highlight: Option<usize>,
}

impl RowListContext {
    const ID: &'static str = "browse_rows_list_ctx";

    pub(crate) fn stash(ctx: &egui::Context, val: Self) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(Self::ID), val));
    }

    pub(crate) fn clear(ctx: &egui::Context) {
        ctx.data_mut(|d| d.remove::<Self>(egui::Id::new(Self::ID)));
    }

    fn load(ctx: &egui::Context) -> Option<Self> {
        ctx.data(|d| d.get_temp::<Self>(egui::Id::new(Self::ID)))
    }

    pub(crate) fn current_row_height(ctx: &egui::Context) -> f32 {
        Self::load(ctx).map_or(crate::tokens::ROW_HEIGHT, |c| c.fields.row_height())
    }

    /// Stash context (including one-shot reveal resolution) for the active Browse page.
    pub(crate) fn stash_for_browse(ctx: &egui::Context, app: &mut crate::app::YtmGuiApp) {
        let bid = app.browse_target.clone();
        let now = std::time::Instant::now();
        let tracks: &[Track] = app
            .browse_state
            .data()
            .map(|p| {
                if !p.tracks.is_empty() {
                    p.tracks.as_slice()
                } else {
                    p.sections
                        .iter()
                        .find(|s| !s.tracks.is_empty())
                        .map_or(&[][..], |s| s.tracks.as_slice())
                }
            })
            .unwrap_or(&[]);
        let (scroll_to, hl_row) = resolve_reveal_for(
            &mut app.reveal,
            tracks,
            now,
            ctx,
            |o| matches!(o, ListOrigin::Browse { browse_id, .. } if browse_id == &bid),
        );
        Self::stash_common(
            ctx,
            app,
            ListOrigin::Browse {
                browse_id: bid,
                params: None,
            },
            scroll_to,
            hl_row,
        );
    }

    /// Stash context (including one-shot reveal resolution) for the active Search results page.
    pub(crate) fn stash_for_search(ctx: &egui::Context, app: &mut crate::app::YtmGuiApp) {
        let query = app.catalog_query.clone();
        let now = std::time::Instant::now();
        let tracks: &[Track] = app
            .catalog_results
            .data()
            .map_or(&[], |p| p.tracks.as_slice());
        let (scroll_to, hl_row) = resolve_reveal_for(
            &mut app.reveal,
            tracks,
            now,
            ctx,
            |o| matches!(o, ListOrigin::Search { query: q } if q == &query),
        );
        Self::stash_common(ctx, app, ListOrigin::Search { query }, scroll_to, hl_row);
    }

    fn stash_common(
        ctx: &egui::Context,
        app: &crate::app::YtmGuiApp,
        origin: ListOrigin,
        reveal_scroll_to: Option<usize>,
        reveal_highlight: Option<usize>,
    ) {
        let snap = app.player.snapshot();
        Self::stash(
            ctx,
            Self {
                pal: app.theme_state.palette,
                fields: app.gui_config.inspect_columns.to_track_row_fields(),
                origin,
                playing_video_id: app
                    .play_queue
                    .current_track()
                    .and_then(PlayableItem::video_id)
                    .map(str::to_string),
                is_playing: matches!(snap.state, crate::player::PlayerState::Playing { .. }),
                reveal_scroll_to,
                reveal_highlight,
            },
        );
    }
}

fn resolve_reveal_for<F>(
    reveal: &mut crate::reveal::RevealState,
    tracks: &[Track],
    now: std::time::Instant,
    ctx: &egui::Context,
    matches: F,
) -> (Option<usize>, Option<usize>)
where
    F: Fn(&ListOrigin) -> bool,
{
    if let Some(target) = reveal.consume_matching(now, &matches)
        && let Some(idx) = target.entry.find_in_track_slice(tracks)
    {
        ctx.request_repaint_after(crate::reveal::REVEAL_HIGHLIGHT_DURATION);
        return (Some(idx), Some(idx));
    }
    if let Some((entry, remaining)) = reveal.active_highlight(now, &matches) {
        if let Some(idx) = entry.find_in_track_slice(tracks) {
            ctx.request_repaint_after(remaining);
            return (None, Some(idx));
        }
    }
    (None, None)
}

pub(crate) fn render_track_row(
    ui: &mut egui::Ui,
    track: &Track,
    list: &[Track],
    idx: usize,
    env: &mut ShelfUiEnv<'_>,
) {
    let list_ctx = RowListContext::load(ui.ctx());
    let pal = list_ctx.as_ref().map_or_else(
        || {
            if ui.visuals().dark_mode {
                Palette::ultra_dark(AccentPalette::Emerald)
            } else {
                Palette::light(AccentPalette::Emerald)
            }
        },
        |c| c.pal,
    );
    let fields = list_ctx
        .as_ref()
        .map_or_else(TrackRowFields::default, |c| c.fields);
    let origin = list_ctx
        .as_ref()
        .map_or(ListOrigin::None, |c| c.origin.clone());
    let matched = !track.video_id.is_empty()
        && list_ctx
            .as_ref()
            .and_then(|c| c.playing_video_id.as_deref())
            == Some(track.video_id.as_str());
    let play_state = if !matched {
        RowPlayState::Idle
    } else if list_ctx.as_ref().is_some_and(|c| c.is_playing) {
        RowPlayState::Playing
    } else {
        RowPlayState::Paused
    };

    let artwork_id = if fields.cover {
        track
            .effective_thumbnail_url()
            .and_then(|url| env.artwork.texture_for(ui.ctx(), &url))
            .map(egui::TextureHandle::id)
    } else {
        None
    };

    let mut artist_buf: Vec<&str> = Vec::with_capacity(track.artists.len());
    for a in &track.artists {
        artist_buf.push(a.name.as_str());
    }
    let mut dur_buf = [0u8; 16];
    let dur_str = track
        .duration_sec
        .map(|d| fmt_duration_buf(u64::from(d), &mut dur_buf));

    let row_id = ui.id().with(("browse_v4_row", idx, &track.video_id));
    let row_in = TrackRowInput {
        id: row_id,
        number: Some(idx + 1),
        artwork: artwork_id,
        title: &track.title,
        artists: &artist_buf,
        album: track.album.as_ref().map(|a| a.name.as_str()),
        duration: dur_str,
        media_type: Some(track.music_video_type.short_label()),
        track_id: Some(track.video_id.as_str()),
        play_state,
        unavailable: !track.availability.is_available(),
        selected: false,
        fields,
    };

    let row_out = track_row(ui, &pal, env.lang, &row_in);
    let resp = &row_out.response;
    crate::play_ahead::mark(resp, &track.video_id);

    if let Some(c) = &list_ctx {
        if c.reveal_scroll_to == Some(idx) {
            resp.scroll_to_me(Some(egui::Align::Center));
        }
        if c.reveal_highlight == Some(idx) {
            paint_reveal_highlight(ui, resp.rect, &pal);
        }
    }

    let mut open_menu = false;
    match row_out.action {
        TrackRowAction::None | TrackRowAction::RowClicked { .. } => {}
        TrackRowAction::PlayPause => {
            if play_state != RowPlayState::Idle {
                env.actions.push(PlayAction::TogglePause);
            } else {
                env.actions.push(PlayAction::PlayFromOrigin {
                    tracks: list.to_vec(),
                    origin,
                    start_idx: idx,
                });
            }
        }
        TrackRowAction::RowDoubleClicked => {
            env.actions.push(PlayAction::PlayFromOrigin {
                tracks: list.to_vec(),
                origin,
                start_idx: idx,
            });
        }
        TrackRowAction::ArtistClicked(artist_idx) => {
            env.actions.push(PlayAction::OpenTrackLink {
                item: PlayableItem::from(track),
                target: MetadataLinkTarget::Artist(artist_idx),
            });
        }
        TrackRowAction::AlbumClicked => {
            env.actions.push(PlayAction::OpenTrackLink {
                item: PlayableItem::from(track),
                target: MetadataLinkTarget::Album,
            });
        }
        TrackRowAction::MenuRequested => {
            open_menu = true;
        }
    }

    attach_context_menu_ex(
        ui,
        resp,
        open_menu,
        || ContextTarget::Track {
            track: track.clone(),
            queue_list: std::sync::Arc::from(list.to_vec()),
            row_idx: idx,
        },
        ContextMenuEnv {
            lang: env.lang,
            playlists: env.playlists,
            sync_queue: env.sync_queue,
            toast: env.toast,
            actions: env.actions,
        },
        None,
        None,
    );
}

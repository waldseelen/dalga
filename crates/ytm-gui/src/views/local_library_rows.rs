//! Shared V4 track row renderer for local songs, favorites, album/artist details, and playlists.

use std::sync::Arc;
use std::time::Instant;

use eframe::egui;
use ytm_store::LocalTrack;

use super::LocalDetail;

pub(crate) fn names_match(a: &str, b: &str) -> bool {
    let a = a.trim();
    let b = b.trim();
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

#[derive(Clone)]
struct CachedDetailIndices {
    lib_ptr: usize,
    lib_len: usize,
    detail: LocalDetail,
    indices: Arc<[usize]>,
}

/// Cached subset of track indexes matching a local Album/Artist detail view.
pub(crate) fn cached_detail_indices(
    ctx: &egui::Context,
    all: &Arc<[LocalTrack]>,
    detail: &LocalDetail,
) -> Arc<[usize]> {
    let cache_id = egui::Id::new("local_detail_indices_cache");
    let lib_ptr = Arc::as_ptr(all) as *const () as usize;
    let lib_len = all.len();
    if let Some(hit) = ctx.data(|d| d.get_temp::<CachedDetailIndices>(cache_id))
        && hit.lib_ptr == lib_ptr
        && hit.lib_len == lib_len
        && hit.detail == *detail
    {
        return hit.indices;
    }
    let indices: Arc<[usize]> = all
        .iter()
        .enumerate()
        .filter_map(|(i, t)| match detail {
            LocalDetail::Album { album, artist } => (names_match(&t.album, album)
                && (artist.is_empty() || names_match(&t.artist, artist)))
            .then_some(i),
            LocalDetail::Artist { artist } => names_match(&t.artist, artist).then_some(i),
            LocalDetail::Playlist { .. } => None,
        })
        .collect();
    ctx.data_mut(|d| {
        d.insert_temp(
            cache_id,
            CachedDetailIndices {
                lib_ptr,
                lib_len,
                detail: detail.clone(),
                indices: Arc::clone(&indices),
            },
        );
    });
    indices
}

use crate::app::YtmGuiApp;
use crate::i18n::ResolvedLang;
use crate::local_state::play_local_items;
use crate::media_source::PlayableItem;
use crate::play_intent::{ClickIntent, click_intent, is_current_file};
use crate::play_origin::ListOrigin;
use crate::reveal::{MetadataLinkTarget, open_track_link};
use crate::theme::Palette;
use crate::tokens;
use crate::views::inspect_helpers::fmt_duration_buf;
use crate::views::track_row::{
    RowPlayState, TrackRowAction, TrackRowFields, TrackRowInput, track_row, track_row_header,
};
use crate::views::track_row_scroll::{paint_reveal_highlight, scroll_rows_with_clearance};

/// Borrowed source of local tracks avoiding per-frame `Vec<&LocalTrack>` allocations.
pub(crate) enum RowSource<'a> {
    Refs(&'a [&'a LocalTrack]),
    Owned(&'a [LocalTrack]),
    Indexed {
        all: &'a [LocalTrack],
        indices: &'a [usize],
    },
}

impl<'a> RowSource<'a> {
    #[inline]
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Refs(s) => s.len(),
            Self::Owned(s) => s.len(),
            Self::Indexed { indices, .. } => indices.len(),
        }
    }

    #[inline]
    pub(crate) fn get(&self, idx: usize) -> &'a LocalTrack {
        match self {
            Self::Refs(s) => s[idx],
            Self::Owned(s) => &s[idx],
            Self::Indexed { all, indices } => &all[indices[idx]],
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &'a LocalTrack> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }

    pub(crate) fn to_playable_vec(&self) -> Vec<PlayableItem> {
        self.iter().map(PlayableItem::from_local_track).collect()
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn show_local_track_rows(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    id_salt: impl std::hash::Hash,
    tracks: RowSource<'_>,
    fields: TrackRowFields,
    origin: ListOrigin,
    app: &mut YtmGuiApp,
) {
    let now = Instant::now();
    let mut scroll_to = None;
    let mut highlight_row = None;
    let find_pos = |item_id: &str| tracks.iter().position(|t| t.path == item_id);

    if let Some(target) = app.reveal.consume_matching(now, |o| o == &origin)
        && let Some(idx) = find_pos(&target.entry.item_id)
    {
        scroll_to = Some(idx);
        highlight_row = Some(idx);
        ui.ctx()
            .request_repaint_after(crate::reveal::REVEAL_HIGHLIGHT_DURATION);
    } else if let Some((entry, remaining)) = app.reveal.active_highlight(now, |o| o == &origin) {
        highlight_row = find_pos(&entry.item_id);
        ui.ctx().request_repaint_after(remaining);
    }

    let snap = app.player.snapshot();
    let is_playing_state = matches!(snap.state, crate::player::PlayerState::Playing { .. });
    let current_src = snap.current_source.clone();

    track_row_header(ui, pal, lang, fields, true);

    let mut play_idx: Option<usize> = None;
    let mut toggle_pause = false;
    let mut open_link: Option<(PlayableItem, MetadataLinkTarget)> = None;

    scroll_rows_with_clearance(
        ui,
        id_salt,
        fields.row_height(),
        tracks.len(),
        scroll_to,
        tokens::PLAYER_CLEARANCE,
        |ui, range| {
            let mut dur_buf = [0u8; 16];
            for idx in range {
                let t = tracks.get(idx);
                let current = is_current_file(current_src.as_ref(), &t.path);
                let play_state = if !current {
                    RowPlayState::Idle
                } else if is_playing_state {
                    RowPlayState::Playing
                } else {
                    RowPlayState::Paused
                };
                let artwork_id = if fields.cover {
                    t.cover_path
                        .as_deref()
                        .and_then(|p| app.artwork.texture_for(ui.ctx(), p))
                        .map(egui::TextureHandle::id)
                } else {
                    None
                };
                let artists = [t.artist.as_str()];
                let row_in = TrackRowInput {
                    id: egui::Id::new(("local_v4_row", idx, &t.path)),
                    number: Some(idx + 1),
                    artwork: artwork_id,
                    title: &t.title,
                    artists: &artists,
                    album: (!t.album.is_empty()).then_some(t.album.as_str()),
                    duration: t
                        .duration_sec
                        .map(|d| fmt_duration_buf(u64::from(d), &mut dur_buf)),
                    media_type: Some("Local"),
                    track_id: Some(t.path.as_str()),
                    play_state,
                    unavailable: false,
                    selected: false,
                    fields,
                };
                let out = track_row(ui, pal, lang, &row_in);
                if highlight_row == Some(idx) {
                    paint_reveal_highlight(ui, out.response.rect, pal);
                }
                match out.action {
                    TrackRowAction::None
                    | TrackRowAction::RowClicked { .. }
                    | TrackRowAction::MenuRequested => {}
                    TrackRowAction::PlayPause => {
                        if current {
                            toggle_pause = true;
                        } else {
                            play_idx = Some(idx);
                        }
                    }
                    TrackRowAction::RowDoubleClicked => {
                        play_idx = Some(idx);
                    }
                    TrackRowAction::ArtistClicked(i) => {
                        open_link = Some((
                            PlayableItem::from_local_track(t),
                            MetadataLinkTarget::Artist(i),
                        ));
                    }
                    TrackRowAction::AlbumClicked => {
                        open_link =
                            Some((PlayableItem::from_local_track(t), MetadataLinkTarget::Album));
                    }
                }
            }
        },
    );

    if toggle_pause {
        crate::transport::play_pause(app);
    } else if let Some(idx) = play_idx {
        let current = is_current_file(snap.current_source.as_ref(), &tracks.get(idx).path);
        if click_intent(current, &snap.state) == ClickIntent::Play || !current {
            play_local_items(app, tracks.to_playable_vec(), origin, idx);
        }
    }
    if let Some((item, target)) = open_link {
        open_track_link(&item, target, app);
    }
}

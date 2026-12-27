//! Shared V4 track row renderer for local songs, favorites, album/artist details, and playlists.

use std::time::Instant;

use eframe::egui;
use ytm_store::LocalTrack;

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

#[allow(clippy::too_many_arguments)]
pub(crate) fn show_local_track_rows(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    id_salt: impl std::hash::Hash,
    tracks: &[&LocalTrack],
    fields: TrackRowFields,
    origin: ListOrigin,
    app: &mut YtmGuiApp,
) {
    let now = Instant::now();
    let mut scroll_to = None;
    let mut highlight_row = None;
    // Only built while a reveal is active, never on an ordinary frame.
    let path_ids = || -> Vec<&str> { tracks.iter().map(|t| t.path.as_str()).collect() };

    if let Some(target) = app.reveal.consume_matching(now, |o| o == &origin)
        && let Some(idx) = target.entry.find_in_ids(&path_ids())
    {
        scroll_to = Some(idx);
        highlight_row = Some(idx);
        ui.ctx()
            .request_repaint_after(crate::reveal::REVEAL_HIGHLIGHT_DURATION);
    } else if let Some((entry, remaining)) = app.reveal.active_highlight(now, |o| o == &origin) {
        highlight_row = entry.find_in_ids(&path_ids());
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
                let t = &tracks[idx];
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
        let current = is_current_file(snap.current_source.as_ref(), &tracks[idx].path);
        if click_intent(current, &snap.state) == ClickIntent::Play || !current {
            let items: Vec<PlayableItem> = tracks
                .iter()
                .map(|t| PlayableItem::from_local_track(t))
                .collect();
            play_local_items(app, items, origin, idx);
        }
    }
    if let Some((item, target)) = open_link {
        open_track_link(&item, target, app);
    }
}

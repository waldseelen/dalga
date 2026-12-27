//! Shared V4 track rows for the Search page (YouTube, cached library, and local files).
//!
//! Click selects, double-click plays, artist and album are links, and `…` holds the other actions.

use eframe::egui;
use ytm_core::{PlaylistSummary, Track};
use ytm_store::LocalTrack;

use crate::artwork::ArtworkCache;
use crate::i18n::{ResolvedLang, txt};
use crate::media_source::PlayableItem;
use crate::navigation::ToastState;
use crate::play_origin::{ListOrigin, PlayOrigin};
use crate::playback_ops::PlayAction;
use crate::reveal::MetadataLinkTarget;
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu_ex};
use crate::views::inspect_helpers::fmt_duration_buf;
use crate::views::track_row::{
    RowPlayState, TrackRowAction, TrackRowFields, TrackRowInput, track_row,
};
use crate::views::track_row_scroll::paint_reveal_highlight;

/// Temp single-row selection for the Search page (no extra field needed on `YtmGuiApp`).
#[derive(Debug, Clone, Default)]
pub(crate) struct SearchSelection {
    selected: Option<egui::Id>,
}

impl SearchSelection {
    const ID: &'static str = "dalga_search_row_selection";

    pub fn load(ctx: &egui::Context) -> Option<egui::Id> {
        ctx.data(|d| d.get_temp::<Self>(egui::Id::new(Self::ID)))
            .and_then(|s| s.selected)
    }

    pub fn set(ctx: &egui::Context, id: egui::Id) {
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new(Self::ID), Self { selected: Some(id) });
        });
    }
}

pub(crate) struct PlayWithOrigins {
    pub tracks: Vec<Track>,
    pub origins: Vec<PlayOrigin>,
    pub start_idx: usize,
}

pub(crate) struct TrackRowEnv<'a> {
    pub lang: ResolvedLang,
    pub pal: &'a Palette,
    pub fields: TrackRowFields,
    pub playing_video_id: Option<&'a str>,
    pub playing_local_path: Option<&'a str>,
    pub is_playing: bool,
    pub playlists: &'a [PlaylistSummary],
    pub sync_queue: &'a mut SyncQueue,
    pub artwork: &'a mut ArtworkCache,
    pub toast: &'a mut Option<ToastState>,
    pub actions: &'a mut Vec<PlayAction>,
    pub play_with_origins: &'a mut Option<PlayWithOrigins>,
}

pub(crate) enum OriginRef<'a> {
    Search(&'a str),
    PlaylistEntries(&'a [(String, Track)]),
}

fn queue_track_list(list: &[Track], idx: usize, origin: &OriginRef<'_>, env: &mut TrackRowEnv<'_>) {
    match *origin {
        OriginRef::Search(query) => {
            env.actions.push(PlayAction::PlayFromOrigin {
                tracks: list.to_vec(),
                origin: ListOrigin::Search {
                    query: query.to_string(),
                },
                start_idx: idx,
            });
        }
        OriginRef::PlaylistEntries(entries) => {
            *env.play_with_origins = Some(PlayWithOrigins {
                tracks: list.to_vec(),
                origins: crate::play_origin::origins_for_playlist_tracks(entries),
                start_idx: idx,
            });
        }
    }
}

pub(crate) struct TrackRowMeta<'a> {
    pub row_id: egui::Id,
    pub number: usize,
    pub origin: OriginRef<'a>,
    pub reveal_scroll: bool,
    pub reveal_highlight: bool,
}

/// Render a YouTube or cached-library track using the shared V4 track row.
pub(crate) fn render_track_row(
    ui: &mut egui::Ui,
    track: &Track,
    list: &[Track],
    idx: usize,
    meta: TrackRowMeta<'_>,
    env: &mut TrackRowEnv<'_>,
) {
    let matched =
        !track.video_id.is_empty() && env.playing_video_id == Some(track.video_id.as_str());
    let play_state = if !matched {
        RowPlayState::Idle
    } else if env.is_playing {
        RowPlayState::Playing
    } else {
        RowPlayState::Paused
    };
    let artwork_id = if env.fields.cover {
        track
            .effective_thumbnail_url()
            .and_then(|url| env.artwork.texture_for(ui.ctx(), &url))
            .map(egui::TextureHandle::id)
    } else {
        None
    };
    let artist_buf: Vec<&str> = track.artists.iter().map(|a| a.name.as_str()).collect();
    let mut dur_buf = [0u8; 16];
    let dur_str = track
        .duration_sec
        .map(|d| fmt_duration_buf(u64::from(d), &mut dur_buf));
    let selected = SearchSelection::load(ui.ctx()) == Some(meta.row_id);
    let row_in = TrackRowInput {
        id: meta.row_id,
        number: Some(meta.number),
        artwork: artwork_id,
        title: &track.title,
        artists: &artist_buf,
        album: track.album.as_ref().map(|a| a.name.as_str()),
        duration: dur_str,
        media_type: Some(track.music_video_type.short_label()),
        track_id: Some(track.video_id.as_str()),
        play_state,
        unavailable: !track.availability.is_available(),
        selected,
        fields: env.fields,
    };

    let row_out = track_row(ui, env.pal, env.lang, &row_in);
    let resp = &row_out.response;
    crate::play_ahead::mark(resp, &track.video_id);
    if meta.reveal_scroll {
        resp.scroll_to_me(Some(egui::Align::Center));
    }
    if meta.reveal_highlight {
        paint_reveal_highlight(ui, resp.rect, env.pal);
    }

    let mut open_menu = false;
    match row_out.action {
        TrackRowAction::None => {}
        TrackRowAction::RowClicked { .. } => SearchSelection::set(ui.ctx(), meta.row_id),
        TrackRowAction::PlayPause => {
            if play_state != RowPlayState::Idle {
                env.actions.push(PlayAction::TogglePause);
            } else {
                queue_track_list(list, idx, &meta.origin, env);
            }
        }
        TrackRowAction::RowDoubleClicked => {
            SearchSelection::set(ui.ctx(), meta.row_id);
            queue_track_list(list, idx, &meta.origin, env);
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
            SearchSelection::set(ui.ctx(), meta.row_id);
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

/// Render a local file match using the exact same shared V4 track row.
pub(crate) fn render_local_track_row(
    ui: &mut egui::Ui,
    lt: &LocalTrack,
    idx: usize,
    env: &mut TrackRowEnv<'_>,
) {
    let row_id = ui.id().with(("search_local_row", idx, &lt.path));
    let matched = env.playing_local_path == Some(lt.path.as_str());
    let play_state = if !matched {
        RowPlayState::Idle
    } else if env.is_playing {
        RowPlayState::Playing
    } else {
        RowPlayState::Paused
    };
    let artwork_id = if env.fields.cover {
        lt.cover_path
            .as_deref()
            .and_then(|p| env.artwork.texture_for(ui.ctx(), p))
            .map(egui::TextureHandle::id)
    } else {
        None
    };
    let artists = [lt.artist.as_str()];
    let mut dur_buf = [0u8; 16];
    let dur_str = lt
        .duration_sec
        .map(|d| fmt_duration_buf(u64::from(d), &mut dur_buf));
    let selected = SearchSelection::load(ui.ctx()) == Some(row_id);
    let row_in = TrackRowInput {
        id: row_id,
        number: Some(idx + 1),
        artwork: artwork_id,
        title: &lt.title,
        artists: if lt.artist.is_empty() { &[] } else { &artists },
        album: (!lt.album.is_empty()).then_some(lt.album.as_str()),
        duration: dur_str,
        media_type: Some(txt(env.lang, "Yerel", "Local")),
        track_id: Some(lt.path.as_str()),
        play_state,
        unavailable: false,
        selected,
        fields: env.fields,
    };

    let row_out = track_row(ui, env.pal, env.lang, &row_in);
    let resp = &row_out.response;
    let mut open_menu = false;
    match row_out.action {
        TrackRowAction::None => {}
        TrackRowAction::RowClicked { .. } => SearchSelection::set(ui.ctx(), row_id),
        TrackRowAction::PlayPause => {
            if play_state != RowPlayState::Idle {
                env.actions.push(PlayAction::TogglePause);
            } else {
                env.actions.push(PlayAction::PlayLocalTrack(lt.clone()));
            }
        }
        TrackRowAction::RowDoubleClicked => {
            SearchSelection::set(ui.ctx(), row_id);
            env.actions.push(PlayAction::PlayLocalTrack(lt.clone()));
        }
        TrackRowAction::ArtistClicked(artist_idx) => {
            env.actions.push(PlayAction::OpenTrackLink {
                item: PlayableItem::from_local_track(lt),
                target: MetadataLinkTarget::Artist(artist_idx),
            });
        }
        TrackRowAction::AlbumClicked => {
            env.actions.push(PlayAction::OpenTrackLink {
                item: PlayableItem::from_local_track(lt),
                target: MetadataLinkTarget::Album,
            });
        }
        TrackRowAction::MenuRequested => {
            SearchSelection::set(ui.ctx(), row_id);
            open_menu = true;
        }
    }

    let popup_id = row_id.with("local_ctx");
    if open_menu {
        ui.memory_mut(|m| m.open_popup(popup_id));
    }
    let play_label = txt(env.lang, "Çal", "Play");
    resp.context_menu(|ui| {
        crate::interaction::mark_context_menu_open(ui.ctx());
        if ui.button(play_label).clicked() {
            env.actions.push(PlayAction::PlayLocalTrack(lt.clone()));
            ui.close_menu();
        }
    });
    egui::popup_below_widget(
        ui,
        popup_id,
        resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            if ui.button(play_label).clicked() {
                env.actions.push(PlayAction::PlayLocalTrack(lt.clone()));
                ui.memory_mut(|m| m.close_popup());
            }
        },
    );
}

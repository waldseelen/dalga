//! V4 virtualized playlist rows built on [`crate::views::track_row::track_row`]:
//! no grid lines, zebra stripes, permanent handles, or checkboxes.

use std::collections::HashSet;

use eframe::egui;
use ytm_core::{Playlist, PlaylistSummary, Track};

use crate::artwork::ArtworkCache;
use crate::i18n::{ResolvedLang, txt};
use crate::interaction::{apply_range_select, auto_scroll_on_drag, paint_drag_ghost};
use crate::media_source::PlayableItem;
use crate::navigation::ToastState;
use crate::play_origin::{ListOrigin, PlayOrigin};
use crate::playback_ops::PlayAction;
use crate::reveal::MetadataLinkTarget;
use crate::state::DragTrackPayload;
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::context_menu::{
    ContextMenuEnv, ContextTarget, InspectorContextExtras, attach_context_menu_ex,
};
use crate::views::inspect_helpers::fmt_duration_buf;
use crate::views::tool_frame::current_lang;
use crate::views::track_row::{
    RowPlayState, TrackRowAction, TrackRowFields, TrackRowInput, track_row,
};
use crate::views::track_row_scroll::{paint_reveal_highlight, scroll_rows_with_clearance};

#[path = "inspect_row_drag.rs"]
mod drag;
use drag::picked_tracks;

/// Playing track context used to highlight the exact playing row (duplicate-safe).
#[derive(Debug, Clone, Copy, Default)]
pub struct PlayingRowCtx<'a> {
    pub origin: Option<&'a PlayOrigin>,
    pub video_id: Option<&'a str>,
    pub is_playing: bool,
}

impl<'a> PlayingRowCtx<'a> {
    pub(crate) fn state_for_playlist_track(
        self,
        pl_id: &str,
        track: &Track,
        idx: usize,
    ) -> RowPlayState {
        let matched = if let Some(origin) = self.origin
            && origin.list.is_playlist(pl_id)
        {
            if let Some(svid) = origin
                .entry
                .set_video_id
                .as_deref()
                .filter(|s| !s.is_empty())
            {
                track.set_video_id.as_deref() == Some(svid)
            } else {
                track.video_id == origin.entry.item_id
                    && (track.position == origin.entry.position || idx == origin.entry.position)
            }
        } else {
            !track.video_id.is_empty() && self.video_id == Some(track.video_id.as_str())
        };
        if !matched {
            RowPlayState::Idle
        } else if self.is_playing {
            RowPlayState::Playing
        } else {
            RowPlayState::Paused
        }
    }
}

/// Per-frame output collected from rendering track rows.
pub struct RowRenderOutcome {
    pub intra_reorder: Option<(Vec<String>, usize)>,
    pub batch_copy_move: Option<(String, String, Vec<Track>, bool)>,
    pub remove_single: Option<Track>,
    pub filter_artist: Option<String>,
    pub play_actions: Vec<PlayAction>,
}

pub(crate) struct InspectRowsEnv<'a> {
    pub lang: ResolvedLang,
    pub pal: &'a Palette,
    pub pl: &'a Playlist,
    pub visible: &'a [usize],
    pub fields: TrackRowFields,
    pub show_number: bool,
    pub editable: bool,
    pub can_drag_reorder: bool,
    pub playlists: &'a [PlaylistSummary],
    pub selected_positions: &'a mut HashSet<usize>,
    pub last_clicked: &'a mut Option<usize>,
    pub focused_row: &'a mut Option<usize>,
    pub kb_selection: &'a mut bool,
    pub scroll_target_row: Option<usize>,
    pub highlight_row: Option<usize>,
    pub playing: PlayingRowCtx<'a>,
    pub sync_queue: &'a mut SyncQueue,
    pub artwork: &'a mut ArtworkCache,
    pub toast: &'a mut Option<ToastState>,
}

pub(crate) fn render_inspect_rows(
    ui: &mut egui::Ui,
    env: &mut InspectRowsEnv<'_>,
) -> RowRenderOutcome {
    let mut out = RowRenderOutcome {
        intra_reorder: None,
        batch_copy_move: None,
        remove_single: None,
        filter_artist: None,
        play_actions: Vec::new(),
    };
    let clip = ui.available_rect_before_wrap();
    auto_scroll_on_drag(ui, clip);

    if let Some(payload) = egui::DragAndDrop::payload::<DragTrackPayload>(ui.ctx()) {
        let label = if payload.tracks.len() > 1 {
            format!(
                "{} {}",
                payload.tracks.len(),
                txt(current_lang(ui.ctx()), "şarkı", "songs")
            )
        } else if let Some(first) = payload.tracks.first() {
            first.title.clone()
        } else {
            "Track".to_string()
        };
        paint_drag_ghost(ui.ctx(), &label);
    }

    let row_h = env.fields.row_height();
    let total = env.visible.len();
    scroll_rows_with_clearance(
        ui,
        ("inspect_tracks_scroll", &env.pl.id),
        row_h,
        total,
        env.scroll_target_row,
        tokens::PLAYER_CLEARANCE,
        |ui, range| {
            let mut artist_buf: Vec<&str> = Vec::with_capacity(4);
            let mut dur_buf = [0u8; 16];
            for idx in range {
                let t = &env.pl.tracks[env.visible[idx]];
                let checked = env.selected_positions.contains(&t.position);
                let is_focused = *env.focused_row == Some(idx);
                let whole_selection = checked && env.selected_positions.len() > 1;
                let play_state = env.playing.state_for_playlist_track(&env.pl.id, t, idx);

                artist_buf.clear();
                for a in &t.artists {
                    artist_buf.push(a.name.as_str());
                }
                let artwork_id = if env.fields.cover {
                    t.effective_thumbnail_url()
                        .and_then(|u| env.artwork.texture_for(ui.ctx(), &u))
                        .map(egui::TextureHandle::id)
                } else {
                    None
                };
                let dur_str = t
                    .duration_sec
                    .map(|d| fmt_duration_buf(u64::from(d), &mut dur_buf));
                let row_id = egui::Id::new((
                    "insp_v4",
                    &env.pl.id,
                    t.set_video_id.as_deref().unwrap_or(&t.video_id),
                    t.position,
                ));
                let row_in = TrackRowInput {
                    id: row_id,
                    number: env.show_number.then_some(t.position + 1),
                    artwork: artwork_id,
                    title: &t.title,
                    artists: &artist_buf,
                    album: t.album.as_ref().map(|a| a.name.as_str()),
                    duration: dur_str,
                    media_type: Some(t.music_video_type.short_label()),
                    track_id: Some(t.video_id.as_str()),
                    play_state,
                    unavailable: !t.availability.is_available(),
                    selected: checked,
                    fields: env.fields,
                };

                let row_out = track_row(ui, env.pal, env.lang, &row_in);
                let resp = &row_out.response;
                crate::play_ahead::mark(resp, &t.video_id);
                if is_focused {
                    crate::play_ahead::mark_focused(&resp.ctx, &t.video_id);
                }
                if env.highlight_row == Some(idx) {
                    paint_reveal_highlight(ui, resp.rect, env.pal);
                }

                // Drag start builds payload once per drag (zero per-frame clone).
                if resp.drag_started() {
                    let payload = DragTrackPayload {
                        source_playlist_id: env.pl.id.clone(),
                        tracks: picked_tracks(env.pl, t, whole_selection, env.selected_positions),
                    };
                    egui::DragAndDrop::set_payload(ui.ctx(), payload);
                }
                if resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                if env.can_drag_reorder {
                    if resp.dnd_hover_payload::<DragTrackPayload>().is_some() {
                        ui.painter().hline(
                            resp.rect.x_range(),
                            resp.rect.top() + 1.0,
                            egui::Stroke::new(2.0_f32, env.pal.selection_border),
                        );
                    }
                    if let Some(p) = resp.dnd_release_payload::<DragTrackPayload>()
                        && p.source_playlist_id == env.pl.id
                    {
                        let sids: Vec<String> = p
                            .tracks
                            .iter()
                            .filter_map(|tr| tr.set_video_id.clone())
                            .collect();
                        if !sids.is_empty() {
                            out.intra_reorder = Some((sids, t.position));
                        }
                    }
                }

                let mut open_menu = false;
                match row_out.action {
                    TrackRowAction::None => {}
                    TrackRowAction::PlayPause => {
                        if play_state != RowPlayState::Idle {
                            out.play_actions.push(PlayAction::TogglePause);
                        } else {
                            out.play_actions.push(PlayAction::PlayFromOrigin {
                                tracks: env
                                    .visible
                                    .iter()
                                    .map(|&ti| env.pl.tracks[ti].clone())
                                    .collect(),
                                origin: ListOrigin::YouTubePlaylist {
                                    playlist_id: env.pl.id.clone(),
                                },
                                start_idx: idx,
                            });
                        }
                    }
                    TrackRowAction::RowDoubleClicked => {
                        out.play_actions.push(PlayAction::PlayFromOrigin {
                            tracks: env
                                .visible
                                .iter()
                                .map(|&ti| env.pl.tracks[ti].clone())
                                .collect(),
                            origin: ListOrigin::YouTubePlaylist {
                                playlist_id: env.pl.id.clone(),
                            },
                            start_idx: idx,
                        });
                    }
                    TrackRowAction::RowClicked { modifiers } => {
                        *env.focused_row = Some(idx);
                        *env.kb_selection = false;
                        apply_click_selection(
                            env.pl,
                            env.visible,
                            t.position,
                            modifiers,
                            env.selected_positions,
                            env.last_clicked,
                        );
                    }
                    TrackRowAction::ArtistClicked(artist_idx) => {
                        out.play_actions.push(PlayAction::OpenTrackLink {
                            item: PlayableItem::from(t),
                            target: MetadataLinkTarget::Artist(artist_idx),
                        });
                    }
                    TrackRowAction::AlbumClicked => {
                        out.play_actions.push(PlayAction::OpenTrackLink {
                            item: PlayableItem::from(t),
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
                        track: t.clone(),
                        queue_list: env
                            .visible
                            .iter()
                            .map(|&ti| env.pl.tracks[ti].clone())
                            .collect(),
                        row_idx: idx,
                    },
                    ContextMenuEnv {
                        lang: env.lang,
                        playlists: env.playlists,
                        sync_queue: env.sync_queue,
                        toast: env.toast,
                        actions: &mut out.play_actions,
                    },
                    Some(InspectorContextExtras {
                        pl_id: &env.pl.id,
                        editable: env.editable,
                        selection_len: if whole_selection {
                            env.selected_positions.len()
                        } else {
                            1
                        },
                        selection: &|| {
                            picked_tracks(env.pl, t, whole_selection, env.selected_positions)
                        },
                        batch_copy_move: &mut out.batch_copy_move,
                        remove_single: &mut out.remove_single,
                        filter_artist: &mut out.filter_artist,
                    }),
                    None,
                );
                if resp.context_menu_opened() {
                    crate::interaction::mark_context_menu_open(ui.ctx());
                }
            }
        },
    );

    out
}

fn apply_click_selection(
    pl: &Playlist,
    visible: &[usize],
    pos: usize,
    modifiers: egui::Modifiers,
    selected: &mut HashSet<usize>,
    last_clicked: &mut Option<usize>,
) {
    let ctrl = modifiers.ctrl || modifiers.mac_cmd;
    if modifiers.shift
        && let Some(anchor) = *last_clicked
    {
        let visible_positions: Vec<usize> =
            visible.iter().map(|&ti| pl.tracks[ti].position).collect();
        apply_range_select(&visible_positions, anchor, pos, selected);
    } else if ctrl {
        if !selected.remove(&pos) {
            selected.insert(pos);
        }
        *last_clicked = Some(pos);
    } else {
        selected.clear();
        selected.insert(pos);
        *last_clicked = Some(pos);
    }
}

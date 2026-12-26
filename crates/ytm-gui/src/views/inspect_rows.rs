use std::collections::HashSet;

use eframe::egui;
use egui_extras::TableBody;
use ytm_core::{Playlist, PlaylistSummary, Track};

use crate::artwork::ArtworkCache;
use crate::i18n::ResolvedLang;
use crate::icons::{Icon, paint_icon};
use crate::interaction::{apply_range_select, auto_scroll_on_drag, paint_drag_ghost};
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::state::DragTrackPayload;
use crate::sync_queue::SyncQueue;
use crate::views::context_menu::{
    ContextMenuEnv, ContextTarget, InspectorContextExtras, attach_context_menu,
};
use crate::views::inspect_columns::{TableColumnId, render_status_cell};
use crate::views::inspect_helpers::format_duration;

#[path = "inspect_row_drag.rs"]
mod drag;
use drag::{drag_payload, picked_tracks};

/// Per-frame output collected from rendering track rows.
pub struct RowRenderOutcome {
    pub intra_reorder: Option<(Vec<String>, usize)>,
    pub batch_copy_move: Option<(String, String, Vec<Track>, bool)>,
    pub remove_single: Option<Track>,
    pub filter_artist: Option<String>,
    pub play_actions: Vec<PlayAction>,
}

#[allow(clippy::too_many_arguments)]
pub fn render_inspect_rows(
    mut body: TableBody<'_>,
    lang: ResolvedLang,
    pl: &Playlist,
    visible: &[&Track],
    visible_cols: &[TableColumnId],
    editable: bool,
    can_drag_reorder: bool,
    playlists: &[PlaylistSummary],
    selected_positions: &mut HashSet<usize>,
    last_clicked: &mut Option<usize>,
    focused_row: &mut Option<usize>,
    scroll_target_row: Option<usize>,
    highlight_row: Option<usize>,
    sync_queue: &mut SyncQueue,
    artwork: &mut ArtworkCache,
    toast: &mut Option<ToastState>,
) -> RowRenderOutcome {
    let mut out = RowRenderOutcome {
        intra_reorder: None,
        batch_copy_move: None,
        remove_single: None,
        filter_artist: None,
        play_actions: Vec::new(),
    };
    let visible_positions: Vec<usize> = visible.iter().map(|t| t.position).collect();
    let shift_held = body.ui_mut().input(|i| i.modifiers.shift);
    let ctrl_held = body
        .ui_mut()
        .input(|i| i.modifiers.ctrl || i.modifiers.mac_cmd);
    let table_clip = body.ui_mut().clip_rect();
    auto_scroll_on_drag(body.ui_mut(), table_clip);

    if let Some(payload) = egui::DragAndDrop::payload::<DragTrackPayload>(body.ui_mut().ctx()) {
        let label = if payload.tracks.len() > 1 {
            format!("{} tracks", payload.tracks.len())
        } else if let Some(first) = payload.tracks.first() {
            first.title.clone()
        } else {
            "Track".to_string()
        };
        paint_drag_ghost(body.ui_mut().ctx(), &label);
    }

    body.rows(22.0, visible.len(), |mut row| {
        let idx = row.index();
        let t = visible[idx];
        let mut checked = selected_positions.contains(&t.position);
        let is_focused = *focused_row == Some(idx);
        row.set_selected(checked || is_focused || highlight_row == Some(idx));

        // A drag or batch menu action covers the whole selection when it starts on a selected row.
        // Its tracks are only copied once one starts, never per visible row per frame.
        let whole_selection = checked && selected_positions.len() > 1;

        row.col(|ui| {
            let handle_id = egui::Id::new(("insp_row", &pl.id, t.position));
            let drag_resp = ui
                .dnd_drag_source(
                    handle_id,
                    drag_payload(ui.ctx(), handle_id, pl, t, whole_selection, selected_positions),
                    |ui| {
                        let tint = if can_drag_reorder {
                            ui.visuals().text_color()
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        paint_icon(ui, Icon::DragHandle, 12.0, tint);
                    },
                )
                .response;
            if drag_resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if drag_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            if !can_drag_reorder {
                drag_resp.clone().on_hover_text(
                    "Intra-playlist reorder requires an editable playlist sorted by # Asc with empty filter (you can still drag onto left playlists).",
                );
            } else {
                if drag_resp.dnd_hover_payload::<DragTrackPayload>().is_some() {
                    ui.painter().hline(
                        drag_resp.rect.x_range(),
                        drag_resp.rect.top(),
                        egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(90, 175, 240)),
                    );
                }
                if let Some(p) = drag_resp.dnd_release_payload::<DragTrackPayload>()
                    && p.source_playlist_id == pl.id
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
        });

        row.col(|ui| {
            if ui.checkbox(&mut checked, "").changed() {
                handle_row_select(
                    idx,
                    t.position,
                    checked,
                    shift_held,
                    &visible_positions,
                    selected_positions,
                    last_clicked,
                    focused_row,
                );
            }
        });

        for &col in visible_cols {
            match col {
                TableColumnId::Index => {
                    row.col(|ui| {
                        let pos_resp = ui.add(
                            egui::Label::new((t.position + 1).to_string())
                                .sense(egui::Sense::click()),
                        );
                        if scroll_target_row == Some(idx) {
                            pos_resp.scroll_to_me(Some(egui::Align::Center));
                        }
                    });
                }
                TableColumnId::Title => {
                    row.col(|ui| {
                        let thumb_tex = t
                            .effective_thumbnail_url()
                            .and_then(|url| artwork.texture_for(ui.ctx(), &url).cloned());
                        let title_id = egui::Id::new(("insp_title_drag", &pl.id, t.position));
                        let title_resp = ui.dnd_drag_source(
                            title_id,
                            drag_payload(
                                ui.ctx(),
                                title_id,
                                pl,
                                t,
                                whole_selection,
                                selected_positions,
                            ),
                            |ui| {
                                ui.horizontal(|ui| {
                                    if let Some(tex) = &thumb_tex {
                                        ui.add(
                                            egui::Image::new((tex.id(), egui::vec2(18.0, 18.0)))
                                                .corner_radius(3.0),
                                        );
                                    }
                                    ui.label(&t.title);
                                })
                            },
                        );
                        let r = title_resp.response.interact(egui::Sense::click());
                        crate::play_ahead::mark(&r, &t.video_id);
                        if r.double_clicked() {
                            out.play_actions.push(PlayAction::PlayFromOrigin {
                                tracks: visible.iter().copied().cloned().collect(),
                                origin: crate::play_origin::ListOrigin::YouTubePlaylist {
                                    playlist_id: pl.id.clone(),
                                },
                                start_idx: idx,
                            });
                        } else if r.clicked() {
                            let next = if ctrl_held { !checked } else { true };
                            if !ctrl_held && !shift_held {
                                selected_positions.clear();
                            }
                            handle_row_select(
                                idx,
                                t.position,
                                next,
                                shift_held,
                                &visible_positions,
                                selected_positions,
                                last_clicked,
                                focused_row,
                            );
                        }
                        attach_row_menu(
                            &r,
                            (visible, idx),
                            lang,
                            pl,
                            editable,
                            playlists,
                            (whole_selection, selected_positions),
                            sync_queue,
                            &mut out,
                            toast,
                        );
                    });
                }
                TableColumnId::Artist => {
                    row.col(|ui| {
                        let r = if let Some(artist) = t.artists.first() {
                            if let Some(bid) = &artist.browse_id {
                                let link_r = ui.link(&artist.name);
                                if link_r.clicked() {
                                    out.play_actions.push(PlayAction::OpenBrowse(bid.clone()));
                                }
                                link_r
                            } else {
                                ui.add(egui::Label::new(&artist.name).sense(egui::Sense::click()))
                            }
                        } else {
                            ui.add(egui::Label::new("-").sense(egui::Sense::click()))
                        };
                        attach_row_menu(
                            &r,
                            (visible, idx),
                            lang,
                            pl,
                            editable,
                            playlists,
                            (whole_selection, selected_positions),
                            sync_queue,
                            &mut out,
                            toast,
                        );
                    });
                }
                TableColumnId::Album => {
                    row.col(|ui| {
                        let r = if let Some(album) = &t.album {
                            if let Some(bid) = &album.browse_id {
                                let link_r = ui.link(&album.name);
                                if link_r.clicked() {
                                    out.play_actions.push(PlayAction::OpenBrowse(bid.clone()));
                                }
                                link_r
                            } else {
                                ui.add(egui::Label::new(&album.name).sense(egui::Sense::click()))
                            }
                        } else {
                            ui.add(egui::Label::new("-").sense(egui::Sense::click()))
                        };
                        attach_row_menu(
                            &r,
                            (visible, idx),
                            lang,
                            pl,
                            editable,
                            playlists,
                            (whole_selection, selected_positions),
                            sync_queue,
                            &mut out,
                            toast,
                        );
                    });
                }
                TableColumnId::Duration => {
                    row.col(|ui| {
                        ui.label(
                            t.duration_sec
                                .map_or_else(|| "-".to_string(), |d| format_duration(u64::from(d))),
                        );
                    });
                }
                TableColumnId::Type => {
                    row.col(|ui| {
                        ui.label(t.music_video_type.short_label());
                    });
                }
                TableColumnId::Status => {
                    row.col(|ui| render_status_cell(ui, &t.availability));
                }
            }
        }
        // Resolve ahead for the row pointed at or under the keyboard cursor.
        let whole = row.response();
        crate::play_ahead::mark(&whole, &t.video_id);
        if is_focused {
            crate::play_ahead::mark_focused(&whole.ctx, &t.video_id);
        }
    });

    out
}

#[allow(clippy::too_many_arguments)]
fn attach_row_menu(
    resp: &egui::Response,
    (visible, row_idx): (&[&Track], usize),
    lang: ResolvedLang,
    pl: &Playlist,
    editable: bool,
    playlists: &[PlaylistSummary],
    (whole_selection, selected): (bool, &HashSet<usize>),
    sync_queue: &mut SyncQueue,
    out: &mut RowRenderOutcome,
    toast: &mut Option<ToastState>,
) {
    let track = visible[row_idx];
    attach_context_menu(
        resp,
        || ContextTarget::Track {
            track: track.clone(),
            queue_list: visible.iter().copied().cloned().collect(),
            row_idx,
        },
        ContextMenuEnv {
            lang,
            playlists,
            sync_queue,
            toast,
            actions: &mut out.play_actions,
        },
        Some(InspectorContextExtras {
            pl_id: &pl.id,
            editable,
            selection_len: if whole_selection { selected.len() } else { 1 },
            selection: &|| picked_tracks(pl, track, whole_selection, selected),
            batch_copy_move: &mut out.batch_copy_move,
            remove_single: &mut out.remove_single,
            filter_artist: &mut out.filter_artist,
        }),
    );
}

#[allow(clippy::too_many_arguments)]
fn handle_row_select(
    idx: usize,
    pos: usize,
    want_selected: bool,
    shift_held: bool,
    visible_positions: &[usize],
    selected: &mut HashSet<usize>,
    last_clicked: &mut Option<usize>,
    focused_row: &mut Option<usize>,
) {
    *focused_row = Some(idx);
    if shift_held && let Some(anchor) = *last_clicked {
        apply_range_select(visible_positions, anchor, pos, selected);
    } else if want_selected {
        selected.insert(pos);
        *last_clicked = Some(pos);
    } else {
        selected.remove(&pos);
        *last_clicked = Some(pos);
    }
}

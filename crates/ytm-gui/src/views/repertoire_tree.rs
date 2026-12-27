//! Explicit two-pane "Organizer" / "Düzenleyici" tool (V8).
//!
//! Never opens from typing in search; reachable only from the sidebar filter controls or the
//! Studio menu. All playlist/album search, drag-drop, grouping, and staged batch actions stay.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{Playlist, PlaylistSummary, Track};

use crate::i18n::{ResolvedLang, txt};
use crate::interaction::paint_drag_ghost;
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::state::{
    AsyncState, DragDropMode, DragTrackPayload, DropPrompt, GuiTab, PendingMutation,
    RepertoireTreeState, SidebarSearchMode, WorkerCmd,
};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::repertoire_batch::{TreeSelectionCtx, show_tree_selection_bar};
use crate::views::repertoire_target::render_target_pane;
pub use crate::views::repertoire_target::{
    PlaylistMatches, collect_repertoire_matches, collect_repertoire_matches_scoped,
    is_indexed_album_id,
};

#[path = "repertoire_left.rs"]
mod left;
#[path = "repertoire_rows.rs"]
mod rows;
pub(crate) use left::build_drop_prompt;
use left::render_left_rows;
use rows::render_toolbar;

const ORGANIZER_OPEN_ID: &str = "dalga_organizer_open";

/// Explicitly open the two-pane Organizer tool.
pub fn request_open(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(ORGANIZER_OPEN_ID), true));
}

/// Close the Organizer tool and return to normal playlist inspection.
pub fn close(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(ORGANIZER_OPEN_ID), false));
}

/// True only when the user explicitly opened the Organizer tool.
#[must_use]
pub fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new(ORGANIZER_OPEN_ID)))
        .unwrap_or(false)
}

pub(crate) fn selection_key(playlist_id: &str, track: &Track) -> String {
    format!("{playlist_id}::{}::{}", track.position, track.video_id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TreeRow {
    BranchHeader { group_idx: usize },
    TrackRow { group_idx: usize, track_idx: usize },
}

fn flatten_visible_rows(matches: &[PlaylistMatches], collapsed: &HashSet<String>) -> Vec<TreeRow> {
    let mut rows = Vec::new();
    for (group_idx, group) in matches.iter().enumerate() {
        rows.push(TreeRow::BranchHeader { group_idx });
        if !collapsed.contains(&group.playlist.id) {
            rows.extend((0..group.tracks.len()).map(|track_idx| TreeRow::TrackRow {
                group_idx,
                track_idx,
            }));
        }
    }
    rows
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    query: &mut String,
    search_mode: &mut SidebarSearchMode,
    playlists: &[PlaylistSummary],
    library: &AsyncState<Vec<PlaylistSummary>>,
    loading_playlists: &mut HashSet<String>,
    playlist_cache: &HashMap<String, Playlist>,
    sync_queue: &mut SyncQueue,
    tree_state: &mut RepertoireTreeState,
    drag_mode: &mut DragDropMode,
    selected_playlist_id: &mut Option<String>,
    active_tab: &mut GuiTab,
    drop_prompt: &mut Option<DropPrompt>,
    pending_modal: &mut Option<PendingMutation>,
    toast: &mut Option<ToastState>,
    cmd_tx: &Sender<WorkerCmd>,
) -> Vec<PlayAction> {
    let mut actions = Vec::new();
    let matches = collect_repertoire_matches_scoped(
        query,
        tree_state.match_scope,
        tree_state.group_mode,
        playlists,
        playlist_cache,
        sync_queue,
    );
    let total_hits: usize = matches.iter().map(|m| m.tracks.len()).sum();
    let cached_pl_cnt = playlists
        .iter()
        .filter(|p| playlist_cache.contains_key(&p.id))
        .count();
    let cached_album_cnt = playlist_cache
        .keys()
        .filter(|id| is_indexed_album_id(id))
        .count();

    if let Some(p) = egui::DragAndDrop::payload::<DragTrackPayload>(ui.ctx()) {
        let lbl = if p.tracks.len() > 1 {
            format!("{} {}", p.tracks.len(), txt(lang, "şarkı", "tracks"))
        } else {
            p.tracks
                .first()
                .map_or_else(|| txt(lang, "Şarkı", "Track").into(), |f| f.title.clone())
        };
        paint_drag_ghost(ui.ctx(), &lbl);
    }

    render_toolbar(
        ui,
        lang,
        pal,
        query,
        search_mode,
        &matches,
        total_hits,
        cached_pl_cnt,
        playlists.len(),
        cached_album_cnt,
        tree_state,
        drag_mode,
        cmd_tx,
    );
    ui.separator();

    let is_editable = |id: &str| {
        playlists
            .iter()
            .any(|p| p.id == id && p.owned && !p.id.eq_ignore_ascii_case("LM"))
    };
    if !tree_state
        .target_playlist_id
        .as_deref()
        .is_some_and(is_editable)
    {
        tree_state.target_playlist_id = selected_playlist_id
            .as_deref()
            .filter(|id| is_editable(id))
            .or_else(|| {
                playlists
                    .iter()
                    .find(|p| is_editable(&p.id))
                    .map(|p| p.id.as_str())
            })
            .map(str::to_string);
    }

    show_tree_selection_bar(
        ui,
        lang,
        pal,
        TreeSelectionCtx {
            query,
            matches: &matches,
            playlists,
            tree_state,
            sync_queue,
            pending_modal,
            toast,
        },
    );

    let pointer_pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or_default();
    let avail = ui.available_size();
    let total_w = (avail.x - 8.0).max(200.0);
    let left_w = (total_w * tree_state.split_ratio).max(100.0);
    let right_w = (total_w - left_w).max(100.0);
    let pane_h = avail.y.max(180.0);
    let selected_counts: Vec<usize> = matches
        .iter()
        .map(|g| {
            g.tracks
                .iter()
                .filter(|tr| {
                    tree_state
                        .selected_keys
                        .contains(&selection_key(&g.playlist.id, tr))
                })
                .count()
        })
        .collect();
    let visible_rows = flatten_visible_rows(&matches, &tree_state.collapsed_playlists);

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, pane_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_max_width(left_w);
                egui::Frame::NONE
                    .fill(pal.bg_panel)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border_subtle))
                    .corner_radius(tokens::RADIUS_CARD)
                    .inner_margin(tokens::SPACE_MD)
                    .show(ui, |ui| {
                        ui.label(
                            crate::fonts::semibold(txt(lang, "Eşleşen Listeler", "Matching Lists"))
                                .size(tokens::FONT_BODY)
                                .color(pal.text_primary),
                        );
                        ui.separator();
                        if matches.is_empty() {
                            ui.label(
                                egui::RichText::new(txt(
                                    lang,
                                    "Önbellekte eşleşen şarkı yok. Listeleri taramak için yukarıdaki 'Eksikleri Tara' düğmesini kullan.",
                                    "No cached tracks match. Use 'Index Missing' above to scan uncached lists.",
                                ))
                                .size(tokens::FONT_SMALL)
                                .color(pal.text_muted),
                            );
                            return;
                        }
                        render_left_rows(
                            ui, lang, pal, &matches, &visible_rows, &selected_counts, playlists,
                            library, playlist_cache, sync_queue, tree_state, *drag_mode,
                            selected_playlist_id, search_mode, active_tab, drop_prompt, toast,
                            pointer_pos, &mut actions,
                        );
                    });
            },
        );

        let (sep_rect, sep_resp) =
            ui.allocate_exact_size(egui::vec2(8.0, pane_h), egui::Sense::click_and_drag());
        if sep_resp.hovered() || sep_resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if sep_resp.dragged() {
            tree_state.split_ratio = (tree_state.split_ratio
                + ui.input(|i| i.pointer.delta().x) / total_w)
                .clamp(0.30, 0.72);
        }
        ui.painter().vline(
            sep_rect.center().x,
            sep_rect.y_range(),
            egui::Stroke::new(1.0_f32, pal.border_subtle),
        );

        ui.allocate_ui_with_layout(
            egui::vec2(right_w, pane_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_max_width(right_w);
                actions.extend(render_target_pane(
                    ui, lang, pal, playlists, library, loading_playlists, playlist_cache,
                    sync_queue, tree_state, *drag_mode, drop_prompt, toast, pointer_pos, cmd_tx,
                ));
            },
        );
    });

    actions
}

#[cfg(test)]
mod tests {
    use ytm_core::{MusicVideoType, PlaylistPrivacy, TrackAvailability};

    use super::*;

    fn mk_match(id: &str, count: usize) -> PlaylistMatches {
        let tracks: Vec<Track> = (0..count)
            .map(|i| Track {
                video_id: format!("{id}_V{i}"),
                set_video_id: Some(format!("{id}_S{i}")),
                position: i,
                title: format!("T{i}"),
                artists: Vec::new(),
                album: None,
                duration_sec: Some(180),
                release_year: None,
                music_video_type: MusicVideoType::AudioTrack,
                availability: TrackAvailability::Available,
                thumbnail_url: None,
            })
            .collect();
        PlaylistMatches {
            playlist: Playlist {
                id: id.into(),
                title: id.into(),
                description: None,
                privacy: PlaylistPrivacy::Private,
                owned: true,
                track_count: count,
                tracks: tracks.clone(),
            },
            tracks,
        }
    }

    #[test]
    fn flatten_visible_rows_respects_collapsed_branches() {
        let matches = vec![mk_match("PL1", 2), mk_match("PL2", 3)];
        let rows = flatten_visible_rows(&matches, &HashSet::from(["PL1".to_string()]));
        let bh = |group_idx| TreeRow::BranchHeader { group_idx };
        let tr = |group_idx, track_idx| TreeRow::TrackRow {
            group_idx,
            track_idx,
        };
        assert_eq!(rows, vec![bh(0), bh(1), tr(1, 0), tr(1, 1), tr(1, 2)]);
    }
}

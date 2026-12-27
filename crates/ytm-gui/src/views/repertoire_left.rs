//! Left file-tree row renderer and drop-prompt helper for the Organizer tool.

use std::collections::HashMap;

use eframe::egui;
use ytm_core::PlaylistSummary;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::overlays::handle_cross_playlist_drop;
use crate::playback_ops::PlayAction;
use crate::state::{
    AsyncState, DragDropMode, DragTrackPayload, DropPrompt, GuiTab, RepertoireTreeState,
    SidebarSearchMode,
};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::repertoire_target::{PlaylistMatches, is_indexed_album_id};
use crate::views::repertoire_tree::{TreeRow, close, selection_key};

use super::rows::render_track_row;

pub(crate) fn build_drop_prompt(
    pos: egui::Pos2,
    payload: &DragTrackPayload,
    target_id: &str,
    playlists: &[PlaylistSummary],
) -> DropPrompt {
    let src_title = playlists
        .iter()
        .find(|p| p.id == payload.source_playlist_id)
        .map_or_else(|| payload.source_playlist_id.clone(), |p| p.title.clone());
    let tgt_title = playlists
        .iter()
        .find(|p| p.id == target_id)
        .map_or_else(|| target_id.to_string(), |p| p.title.clone());
    DropPrompt {
        pos,
        source_playlist_id: payload.source_playlist_id.clone(),
        source_playlist_title: src_title,
        target_playlist_id: target_id.to_string(),
        target_playlist_title: tgt_title,
        tracks: payload.tracks.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_left_rows(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    matches: &[PlaylistMatches],
    visible_rows: &[TreeRow],
    selected_counts: &[usize],
    playlists: &[PlaylistSummary],
    library: &AsyncState<Vec<PlaylistSummary>>,
    playlist_cache: &HashMap<String, ytm_core::Playlist>,
    sync_queue: &mut SyncQueue,
    tree_state: &mut RepertoireTreeState,
    drag_mode: DragDropMode,
    selected_playlist_id: &mut Option<String>,
    search_mode: &mut SidebarSearchMode,
    active_tab: &mut GuiTab,
    drop_prompt: &mut Option<DropPrompt>,
    toast: &mut Option<ToastState>,
    pointer_pos: egui::Pos2,
    actions: &mut Vec<PlayAction>,
) {
    let extra = (tokens::PLAYER_CLEARANCE / 24.0).ceil() as usize;
    egui::ScrollArea::vertical()
        .id_salt("rep_tree_left_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, 24.0, visible_rows.len() + extra, |ui, row_range| {
            for row_idx in row_range {
                let Some(&row) = visible_rows.get(row_idx) else {
                    ui.add_space(24.0);
                    continue;
                };
                match row {
                    TreeRow::BranchHeader { group_idx } => {
                        let group = &matches[group_idx];
                        let pl = &group.playlist;
                        let collapsed = tree_state.collapsed_playlists.contains(&pl.id);
                        let icon = if collapsed {
                            Icon::ChevronRight
                        } else {
                            Icon::ChevronDown
                        };
                        let tag = if is_indexed_album_id(&pl.id) {
                            "[Albüm] "
                        } else {
                            ""
                        };
                        let all_sel = !group.tracks.is_empty()
                            && selected_counts[group_idx] == group.tracks.len();
                        let header_resp = ui
                            .horizontal(|ui| {
                                if buttons::icon_button(
                                    ui,
                                    pal,
                                    icon,
                                    txt(lang, "Aç/Kapat", "Toggle"),
                                    false,
                                    true,
                                )
                                .clicked()
                                {
                                    toggle_collapse(tree_state, &pl.id, collapsed);
                                }
                                let lbl = format!(
                                    "{tag}{} ({} / {})",
                                    pl.title,
                                    group.tracks.len(),
                                    pl.tracks.len()
                                );
                                if ui
                                    .selectable_label(
                                        false,
                                        egui::RichText::new(lbl).color(pal.text_primary),
                                    )
                                    .clicked()
                                {
                                    toggle_collapse(tree_state, &pl.id, collapsed);
                                }
                                let sel_lbl = if all_sel {
                                    txt(lang, "Bırak", "Unselect")
                                } else {
                                    txt(lang, "Seç", "Select")
                                };
                                if buttons::quiet(ui, pal, None, sel_lbl, true).clicked() {
                                    for tr in &group.tracks {
                                        let key = selection_key(&pl.id, tr);
                                        if all_sel {
                                            tree_state.selected_keys.remove(&key);
                                        } else {
                                            tree_state.selected_keys.insert(key);
                                        }
                                    }
                                }
                                if !pl.id.starts_with("MPRE_GROUP::")
                                    && buttons::quiet(
                                        ui,
                                        pal,
                                        Some(Icon::ExternalLink),
                                        txt(lang, "Aç", "Open"),
                                        true,
                                    )
                                    .clicked()
                                {
                                    if is_indexed_album_id(&pl.id) {
                                        actions.push(PlayAction::OpenBrowse(pl.id.clone()));
                                    } else {
                                        close(ui.ctx());
                                        *selected_playlist_id = Some(pl.id.clone());
                                        *search_mode = SidebarSearchMode::Playlists;
                                        *active_tab = GuiTab::Inspector;
                                    }
                                }
                            })
                            .response;
                        let can_drop = pl.owned && !pl.id.eq_ignore_ascii_case("LM");
                        if can_drop
                            && let Some(p) = header_resp.dnd_hover_payload::<DragTrackPayload>()
                            && p.source_playlist_id != pl.id
                        {
                            ui.painter().rect_stroke(
                                header_resp.rect,
                                tokens::RADIUS_CONTROL,
                                egui::Stroke::new(1.5_f32, pal.selection_border),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if can_drop
                            && let Some(p) = header_resp.dnd_release_payload::<DragTrackPayload>()
                            && p.source_playlist_id != pl.id
                        {
                            let prompt = build_drop_prompt(pointer_pos, &p, &pl.id, playlists);
                            handle_cross_playlist_drop(
                                ui.ctx(),
                                prompt,
                                drag_mode,
                                drop_prompt,
                                playlist_cache,
                                library,
                                sync_queue,
                                toast,
                            );
                        }
                    }
                    TreeRow::TrackRow {
                        group_idx,
                        track_idx,
                    } => {
                        if let Some(act) = render_track_row(
                            ui,
                            lang,
                            pal,
                            &matches[group_idx],
                            track_idx,
                            selected_counts[group_idx],
                            tree_state,
                        ) {
                            actions.push(act);
                        }
                    }
                }
            }
        });
}

fn toggle_collapse(tree_state: &mut RepertoireTreeState, id: &str, collapsed: bool) {
    if collapsed {
        tree_state.collapsed_playlists.remove(id);
    } else {
        tree_state.collapsed_playlists.insert(id.to_string());
    }
}

//! Split Diff (Compare two playlists) view using calm V2 tokens and responsive stacking.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use eframe::egui::{self, RichText};
use ytm_core::{Playlist, PlaylistSummary};

use crate::i18n::txt;
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::state::{AsyncState, DiffFilter, DropPrompt, SplitPaneState, WorkerCmd};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::tokens;
use crate::views::buttons;
use crate::views::split_pane::{SplitPaneParams, render_split_pane};
use crate::views::tool_frame::{
    calm_card, current_lang, current_palette, empty_state, loading_state, page_title,
    player_clearance,
};

#[path = "split_diff_calc.rs"]
mod calc;
use calc::cached_split_diff;

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    playlist_a: Option<&Playlist>,
    selected_playlist_id: &mut Option<String>,
    playlists: &[PlaylistSummary],
    library: &AsyncState<Vec<PlaylistSummary>>,
    loading_playlists: &mut HashSet<String>,
    playlist_cache: &HashMap<String, Playlist>,
    split: &mut SplitPaneState,
    sync_queue: &mut SyncQueue,
    drop_prompt: &mut Option<DropPrompt>,
    toast: &mut Option<ToastState>,
    focus_search: bool,
    cmd_tx: &Sender<WorkerCmd>,
) {
    let lang = current_lang(ui.ctx());
    let pal = current_palette(ui);

    let Some(pl_a) = playlist_a else {
        empty_state(
            ui,
            &pal,
            Icon::GitCompare,
            txt(lang, "Liste A seçilmedi", "No Playlist A selected"),
            txt(
                lang,
                "Karşılaştırmak için kenar çubuğundan bir liste açın.",
                "Open a playlist from the sidebar to compare.",
            ),
        );
        player_clearance(ui);
        return;
    };

    ui.spacing_mut().item_spacing.y = tokens::SPACE_MD;
    page_title(
        ui,
        &pal,
        txt(lang, "Listeleri karşılaştır", "Compare playlists"),
        Some(txt(
            lang,
            "İki listeyi yan yana inceleyip eksik şarkıları Değişiklikler'e ekleyin.",
            "Compare two playlists side by side and add missing tracks to Changes.",
        )),
    );

    calm_card(ui, &pal, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
            ui.label(RichText::new(txt(lang, "Liste B:", "Playlist B:")).small());
            let selected_label = split
                .playlist_b_id
                .as_deref()
                .and_then(|id| playlists.iter().find(|p| p.id == id))
                .map_or_else(
                    || txt(lang, "Liste seç…", "Choose playlist…").to_string(),
                    |p| p.title.clone(),
                );
            egui::ComboBox::from_id_salt("split_b_combo")
                .selected_text(selected_label)
                .show_ui(ui, |ui| {
                    for p in playlists {
                        if p.id == pl_a.id {
                            continue;
                        }
                        if ui
                            .selectable_value(
                                &mut split.playlist_b_id,
                                Some(p.id.clone()),
                                &p.title,
                            )
                            .clicked()
                        {
                            split.selected_b.clear();
                            if !playlist_cache.contains_key(&p.id)
                                && loading_playlists.insert(p.id.clone())
                            {
                                let _ = cmd_tx.send(WorkerCmd::LoadPlaylist(p.id.clone()));
                            }
                        }
                    }
                });
            if let Some(b_id) = split.playlist_b_id.clone()
                && buttons::quiet(
                    ui,
                    &pal,
                    Some(Icon::Sync),
                    txt(lang, "A/B değiştir", "Swap A/B"),
                    true,
                )
                .clicked()
            {
                let prev_a = pl_a.id.clone();
                *selected_playlist_id = Some(b_id);
                split.playlist_b_id = Some(prev_a);
                std::mem::swap(&mut split.search_a, &mut split.search_b);
                std::mem::swap(&mut split.selected_a, &mut split.selected_b);
                return;
            }
            ui.checkbox(&mut split.fuzzy, txt(lang, "Benzer eşleşme", "Fuzzy match"));
            ui.selectable_value(&mut split.filter, DiffFilter::All, txt(lang, "Tümü", "All"));
            ui.selectable_value(
                &mut split.filter,
                DiffFilter::OnlyA,
                txt(lang, "Yalnız A", "Only A"),
            );
            ui.selectable_value(
                &mut split.filter,
                DiffFilter::OnlyB,
                txt(lang, "Yalnız B", "Only B"),
            );
            ui.selectable_value(
                &mut split.filter,
                DiffFilter::InBoth,
                txt(lang, "Ortak", "In both"),
            );
        });
    });

    let Some(b_id) = split.playlist_b_id.clone() else {
        empty_state(
            ui,
            &pal,
            Icon::GitCompare,
            txt(lang, "İkinci liste seçilmedi", "Pick Playlist B"),
            txt(
                lang,
                "Farkları görmek için yukarıdan Liste B'yi seçin.",
                "Choose Playlist B above to compare tracks.",
            ),
        );
        player_clearance(ui);
        return;
    };
    let Some(pl_b) = sync_queue.working_playlist(&b_id, playlist_cache) else {
        loading_state(
            ui,
            &pal,
            txt(lang, "Liste B yükleniyor…", "Loading Playlist B…"),
        );
        player_clearance(ui);
        return;
    };

    let diff = cached_split_diff(ui.ctx(), pl_a, &pl_b, sync_queue.revision(), split.fuzzy);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        ui.label(
            RichText::new(format!("+A: {}", diff.only_a_tracks.len()))
                .small()
                .color(pal.status_ok),
        );
        ui.label(
            RichText::new(format!("+B: {}", diff.only_b_tracks.len()))
                .small()
                .color(pal.status_warn),
        );
        ui.label(
            RichText::new(format!("= {}", diff.both_count))
                .small()
                .color(pal.text_subtle),
        );

        let can_add_b =
            pl_b.owned && !pl_b.id.eq_ignore_ascii_case("LM") && !diff.only_a_tracks.is_empty();
        if buttons::secondary(
            ui,
            &pal,
            None,
            &format!("A -> B (+{})", diff.only_a_tracks.len()),
            can_add_b,
        )
        .clicked()
        {
            let cnt = diff.only_a_tracks.len();
            let eid = sync_queue.push(StagedOp::AddTracks {
                playlist_id: pl_b.id.clone(),
                playlist_title: pl_b.title.clone(),
                tracks: diff.only_a_tracks.as_ref().clone(),
                allow_duplicates: false,
            });
            *toast = Some(ToastState::staged(
                format!("Added +{cnt} tracks into '{}' in Changes.", pl_b.title),
                Some(eid),
            ));
        }

        let can_add_a =
            pl_a.owned && !pl_a.id.eq_ignore_ascii_case("LM") && !diff.only_b_tracks.is_empty();
        if buttons::secondary(
            ui,
            &pal,
            None,
            &format!("B -> A (+{})", diff.only_b_tracks.len()),
            can_add_a,
        )
        .clicked()
        {
            let cnt = diff.only_b_tracks.len();
            let eid = sync_queue.push(StagedOp::AddTracks {
                playlist_id: pl_a.id.clone(),
                playlist_title: pl_a.title.clone(),
                tracks: diff.only_b_tracks.as_ref().clone(),
                allow_duplicates: false,
            });
            *toast = Some(ToastState::staged(
                format!("Added +{cnt} tracks into '{}' in Changes.", pl_a.title),
                Some(eid),
            ));
        }
    });

    let pointer_pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or_default();
    let avail_w = ui.available_width();
    let wide = avail_w >= 680.0;
    let pane_h = (ui.available_height() - tokens::PLAYER_CLEARANCE).clamp(180.0, 520.0);

    if wide {
        let total_w = (avail_w - 16.0).max(320.0);
        let ratio = split.split_ratio.clamp(0.25, 0.75);
        let left_w = (total_w * ratio).max(160.0);
        let right_w = (total_w - left_w).max(160.0);

        ui.horizontal_top(|ui| {
            render_split_pane(
                ui,
                SplitPaneParams {
                    salt: "split_a",
                    tag: "A",
                    pl: pl_a,
                    other_pl_title: &pl_b.title,
                    other_keys: &diff.keys_b,
                    width: left_w,
                    height: pane_h,
                    filter: split.filter,
                    fuzzy: split.fuzzy,
                    is_b: false,
                    focus_search,
                    pointer_pos,
                },
                &mut split.search_a,
                &mut split.selected_a,
                drop_prompt,
                playlist_cache,
                library,
                sync_queue,
                toast,
            );
            let (sep_rect, sep_resp) =
                ui.allocate_exact_size(egui::vec2(8.0, pane_h), egui::Sense::drag());
            if sep_resp.hovered() || sep_resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            let sep_color = if sep_resp.dragged() {
                pal.selection_border
            } else {
                pal.border_subtle
            };
            ui.painter().vline(
                sep_rect.center().x,
                sep_rect.y_range(),
                egui::Stroke::new(2.0_f32, sep_color),
            );
            if sep_resp.dragged() {
                split.split_ratio =
                    (split.split_ratio + sep_resp.drag_delta().x / total_w).clamp(0.25, 0.75);
            }
            render_split_pane(
                ui,
                SplitPaneParams {
                    salt: "split_b",
                    tag: "B",
                    pl: &pl_b,
                    other_pl_title: &pl_a.title,
                    other_keys: &diff.keys_a,
                    width: right_w,
                    height: pane_h,
                    filter: split.filter,
                    fuzzy: split.fuzzy,
                    is_b: true,
                    focus_search: false,
                    pointer_pos,
                },
                &mut split.search_b,
                &mut split.selected_b,
                drop_prompt,
                playlist_cache,
                library,
                sync_queue,
                toast,
            );
        });
    } else {
        egui::ScrollArea::vertical()
            .id_salt("split_diff_stacked_scroll")
            .show(ui, |ui| {
                render_split_pane(
                    ui,
                    SplitPaneParams {
                        salt: "split_a",
                        tag: "A",
                        pl: pl_a,
                        other_pl_title: &pl_b.title,
                        other_keys: &diff.keys_b,
                        width: avail_w,
                        height: 200.0,
                        filter: split.filter,
                        fuzzy: split.fuzzy,
                        is_b: false,
                        focus_search,
                        pointer_pos,
                    },
                    &mut split.search_a,
                    &mut split.selected_a,
                    drop_prompt,
                    playlist_cache,
                    library,
                    sync_queue,
                    toast,
                );
                ui.add_space(tokens::SPACE_MD);
                render_split_pane(
                    ui,
                    SplitPaneParams {
                        salt: "split_b",
                        tag: "B",
                        pl: &pl_b,
                        other_pl_title: &pl_a.title,
                        other_keys: &diff.keys_a,
                        width: avail_w,
                        height: 200.0,
                        filter: split.filter,
                        fuzzy: split.fuzzy,
                        is_b: true,
                        focus_search: false,
                        pointer_pos,
                    },
                    &mut split.search_b,
                    &mut split.selected_b,
                    drop_prompt,
                    playlist_cache,
                    library,
                    sync_queue,
                    toast,
                );
                player_clearance(ui);
            });
    }
    if wide {
        player_clearance(ui);
    }
}

#[cfg(test)]
#[path = "split_diff_tests.rs"]
mod tests;

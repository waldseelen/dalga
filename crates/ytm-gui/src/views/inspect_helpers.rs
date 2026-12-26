use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use eframe::egui;
use ytm_core::{Playlist, Track};
use ytm_ops::compute_minimal_moves;

use crate::i18n::{ResolvedLang, txt};
use crate::navigation::ToastState;
use crate::state::{DraftRevision, InspectColumn, InspectSortState};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::inspect_sort::sort_column_label;
pub use crate::views::inspect_sort::sort_tracks_slice;

#[path = "inspect_stage.rs"]
mod stage;
pub(crate) use stage::fmt_duration_buf;
pub use stage::{format_duration, format_elapsed_hms, show_quick_search_results};

/// Fixed height reserved for the quiet selection action line so showing/hiding it never jumps.
pub(crate) const SELECTION_LINE_H: f32 = 24.0;

#[derive(Clone, Debug, PartialEq, Eq)]
enum SortStageComputed {
    MissingSetVideoId,
    MatchesCurrent,
    Moves {
        count: usize,
        target_sids: Arc<Vec<String>>,
    },
}

type SortStageKey = (String, DraftRevision, InspectSortState, usize);

fn compute_sort_stage_state(pl: &Playlist, sort_state: InspectSortState) -> SortStageComputed {
    let mut sorted_refs: Vec<&Track> = pl.tracks.iter().collect();
    sort_tracks_slice(&mut sorted_refs, sort_state);
    let current_sids: Vec<String> = pl
        .tracks
        .iter()
        .filter_map(|t| t.set_video_id.clone())
        .collect();
    if current_sids.len() != pl.tracks.len() {
        return SortStageComputed::MissingSetVideoId;
    }
    let target_sids: Vec<String> = sorted_refs
        .iter()
        .filter_map(|t| t.set_video_id.clone())
        .collect();
    if current_sids == target_sids {
        return SortStageComputed::MatchesCurrent;
    }
    let (_, moves) = compute_minimal_moves(&current_sids, &target_sids);
    if moves.is_empty() {
        SortStageComputed::MatchesCurrent
    } else {
        SortStageComputed::Moves {
            count: moves.len(),
            target_sids: Arc::new(target_sids),
        }
    }
}

fn cached_sort_stage_state(
    ctx: &egui::Context,
    pl: &Playlist,
    revision: DraftRevision,
    sort_state: InspectSortState,
) -> SortStageComputed {
    let key: SortStageKey = (pl.id.clone(), revision, sort_state, pl.tracks.len());
    let memo_id = egui::Id::new("inspect_sort_stage_memo");
    ctx.data_mut(|data| {
        if let Some((cached_key, computed)) =
            data.get_temp::<(SortStageKey, SortStageComputed)>(memo_id)
            && cached_key == key
        {
            return computed;
        }
        let computed = compute_sort_stage_state(pl, sort_state);
        data.insert_temp(memo_id, (key, computed.clone()));
        computed
    })
}

fn is_liked_music_id(id: &str) -> bool {
    id.eq_ignore_ascii_case("LM") || id.eq_ignore_ascii_case("VLLM")
}

/// Stage removal of selected tracks: `RemoveTracks` on editable playlists, or `SetLikeStatus(false)` on `LM`.
pub(crate) fn stage_selected_removals(
    pl: &Playlist,
    editable: bool,
    selected_positions: &HashSet<usize>,
    sync_queue: &mut SyncQueue,
) -> Option<(usize, Option<u64>, bool)> {
    let picked: Vec<Track> = pl
        .tracks
        .iter()
        .filter(|t| selected_positions.contains(&t.position))
        .cloned()
        .collect();
    if is_liked_music_id(&pl.id) {
        let tracks: Vec<Track> = picked
            .into_iter()
            .filter(|t| !t.video_id.is_empty())
            .collect();
        let count = tracks.len();
        if count == 0 {
            return None;
        }
        let video_ids: Vec<String> = tracks.iter().map(|t| t.video_id.clone()).collect();
        let titles: Vec<String> = tracks.iter().map(|t| t.title.clone()).collect();
        let eid = sync_queue.push(StagedOp::SetLikeStatusBatch {
            video_ids,
            titles,
            liked: false,
        });
        return Some((count, Some(eid), true));
    }
    if !editable || picked.is_empty() {
        return None;
    }
    let cnt = picked.len();
    let eid = sync_queue.push(StagedOp::RemoveTracks {
        playlist_id: pl.id.clone(),
        playlist_title: pl.title.clone(),
        tracks: picked,
    });
    Some((cnt, Some(eid), false))
}

/// Reserved quiet action line shown from 2 selected rows on, or for any keyboard selection.
/// Always reserves `SELECTION_LINE_H` so showing/hiding it never makes the list jump.
#[allow(clippy::too_many_arguments)]
pub(crate) fn show_selection_bar(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    pl: &Playlist,
    editable: bool,
    kb_selection: &mut bool,
    sync_queue: &mut SyncQueue,
    selected_positions: &mut HashSet<usize>,
    toast: &mut Option<ToastState>,
) {
    let visible =
        selected_positions.len() >= 2 || (*kb_selection && !selected_positions.is_empty());
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), SELECTION_LINE_H),
        egui::Sense::hover(),
    );
    if !visible {
        return;
    }
    let is_lm = is_liked_music_id(&pl.id);
    let btn_label = if is_lm {
        txt(
            lang,
            "Seçilenlerin beğenisini kaldır (beklemeye al)",
            "Stage Unlike Selected (Remove from LM)",
        )
    } else {
        txt(lang, "Seçilenleri kaldır", "Stage Remove Selected")
    };
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = tokens::SPACE_MD;
    child.label(
        egui::RichText::new(format!(
            "{} {}",
            selected_positions.len(),
            txt(lang, "seçili", "selected")
        ))
        .font(egui::FontId::proportional(tokens::FONT_SMALL))
        .color(pal.text_muted),
    );
    let can_remove = editable || is_lm;
    if child
        .add_enabled(
            can_remove,
            egui::Button::new(
                egui::RichText::new(btn_label)
                    .font(egui::FontId::proportional(tokens::FONT_SMALL))
                    .color(if can_remove {
                        pal.text_primary
                    } else {
                        pal.text_subtle
                    }),
            )
            .frame(false),
        )
        .clicked()
        && let Some((cnt, eid, unliked)) =
            stage_selected_removals(pl, editable, selected_positions, sync_queue)
    {
        selected_positions.clear();
        *kb_selection = false;
        let msg = if unliked {
            format!("Staged {cnt} unlike(s) to remove from Liked Music in Sync.")
        } else {
            format!("Staged -{cnt} track removal(s) in Sync.")
        };
        *toast = Some(ToastState::staged(msg, eid));
    }
    if child
        .add(
            egui::Button::new(
                egui::RichText::new(txt(lang, "Seçimi temizle", "Clear Selection"))
                    .font(egui::FontId::proportional(tokens::FONT_SMALL))
                    .color(pal.text_muted),
            )
            .frame(false),
        )
        .clicked()
    {
        selected_positions.clear();
        *kb_selection = false;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn show_sort_stage_bar(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    pl: &Playlist,
    editable: bool,
    playlist_cache: &HashMap<String, Playlist>,
    sync_queue: &mut SyncQueue,
    sort_state: &mut InspectSortState,
    toast: &mut Option<ToastState>,
) {
    if sort_state.column == InspectColumn::Position && sort_state.asc {
        return;
    }
    let computed = cached_sort_stage_state(ui.ctx(), pl, sync_queue.revision(), *sort_state);
    let dir_label = if sort_state.asc { "↑" } else { "↓" };

    egui::Frame::NONE
        .fill(pal.bg_elevated)
        .stroke(egui::Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(egui::CornerRadius::same(tokens::RADIUS_CONTROL))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {} ({dir_label})",
                        txt(lang, "Sıralama önizleme", "Order Preview"),
                        sort_column_label(sort_state.column)
                    ))
                    .font(egui::FontId::proportional(tokens::FONT_SMALL))
                    .color(pal.text_muted),
                );
                if !editable {
                    ui.weak(txt(lang, "(salt okunur)", "(read-only)"));
                } else {
                    match &computed {
                        SortStageComputed::MissingSetVideoId => {
                            let _ = buttons::secondary(
                                ui,
                                pal,
                                None,
                                txt(lang, "Sırayı kaydet", "Save Order to YTM"),
                                false,
                            )
                            .on_disabled_hover_text(txt(
                                lang,
                                "Bazı şarkılarda setVideoId eksik; önce listeyi yenile.",
                                "Some tracks lack setVideoId. Refresh from YTM first.",
                            ));
                        }
                        SortStageComputed::MatchesCurrent => {
                            ui.weak(txt(
                                lang,
                                "(Mevcut sırayla aynı)",
                                "(Matches current YTM order)",
                            ));
                        }
                        SortStageComputed::Moves { count, target_sids } => {
                            let label = format!(
                                "{} ({count})",
                                txt(lang, "Sırayı kaydet", "Save Order to YTM")
                            );
                            if buttons::secondary(ui, pal, None, &label, true).clicked() {
                                match sync_queue.stage_reorder(
                                    &pl.id,
                                    &pl.title,
                                    target_sids.as_ref().clone(),
                                    playlist_cache,
                                ) {
                                    Ok(n) => {
                                        *sort_state = InspectSortState::default();
                                        *toast = Some(ToastState::staged(
                                            format!(
                                                "Staged {n} LIS move(s) — open pending changes to apply."
                                            ),
                                            sync_queue.last_entry_id(),
                                        ));
                                    }
                                    Err(e) => *toast = Some(ToastState::info(false, e)),
                                }
                            }
                        }
                    }
                }
                if buttons::quiet(
                    ui,
                    pal,
                    None,
                    txt(lang, "Varsayılan sıra (#)", "Reset to #"),
                    true,
                )
                .clicked()
                {
                    *sort_state = InspectSortState::default();
                }
            });
        });
    ui.add_space(tokens::SPACE_XS);
}

pub fn compute_drop_reorder(
    pl: &Playlist,
    dragged_sids: &[String],
    target_pos: usize,
) -> Option<Vec<String>> {
    let all_sids: Vec<String> = pl
        .tracks
        .iter()
        .filter_map(|t| t.set_video_id.clone())
        .collect();
    if all_sids.len() != pl.tracks.len() {
        return None;
    }
    let dragged_set: HashSet<&str> = dragged_sids.iter().map(String::as_str).collect();
    let remaining: Vec<String> = all_sids
        .iter()
        .filter(|sid| !dragged_set.contains(sid.as_str()))
        .cloned()
        .collect();
    let insert_at = if target_pos >= all_sids.len() {
        remaining.len()
    } else {
        let target_sid = all_sids.get(target_pos)?;
        if dragged_set.contains(target_sid.as_str()) {
            return None;
        }
        remaining
            .iter()
            .position(|sid| sid == target_sid)
            .unwrap_or(remaining.len())
    };
    let mut out = Vec::with_capacity(all_sids.len());
    out.extend_from_slice(&remaining[..insert_at]);
    out.extend(
        all_sids
            .iter()
            .filter(|sid| dragged_set.contains(sid.as_str()))
            .cloned(),
    );
    out.extend_from_slice(&remaining[insert_at..]);
    Some(out)
}

#[cfg(test)]
#[path = "inspect_helpers_tests.rs"]
mod tests;

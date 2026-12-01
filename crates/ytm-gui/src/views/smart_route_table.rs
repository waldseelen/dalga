use eframe::egui;
use egui_extras::{Column, TableBuilder};
use ytm_core::Track;
use ytm_ops::RouteActionKind;

use crate::i18n::ResolvedLang;
use crate::icons::{Icon, icon_button};
use crate::playback_ops::PlayAction;
use crate::views::smart_route_drawer::PendingTransfer;
use crate::views::smart_route_state::{SmartRouteFilter, SmartRouteViewMode, SmartRouteViewState};

fn txt(lang: ResolvedLang, tr_s: &'static str, en_s: &'static str) -> &'static str {
    match lang {
        ResolvedLang::Tr => tr_s,
        ResolvedLang::En => en_s,
    }
}

pub fn show_left_table(
    ui: &mut egui::Ui,
    state: &mut SmartRouteViewState,
    source_editable: bool,
    lang: ResolvedLang,
    actions: &mut Vec<PlayAction>,
    pending_transfer: &mut Option<PendingTransfer>,
) {
    let Some(plan) = state.plan_state.data() else {
        return;
    };

    match state.view_mode {
        SmartRouteViewMode::Tracks => {
            let indices = &state.cached_filtered_track_indices;
            let mut next_selected = state.selected_track_idx;
            let matched_visible: Vec<usize> = indices
                .iter()
                .copied()
                .filter(|&i| plan.tracks.get(i).is_some_and(|e| !e.candidates.is_empty()))
                .collect();
            let all_checked = !matched_visible.is_empty()
                && matched_visible
                    .iter()
                    .all(|i| state.checked_source_indices.contains(i));
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .column(Column::exact(24.0))
                .column(Column::exact(28.0))
                .column(Column::exact(42.0))
                .column(Column::initial(200.0).clip(true))
                .column(Column::initial(140.0).clip(true))
                .column(Column::initial(130.0).clip(true))
                .column(Column::remainder())
                .header(22.0, |mut h| {
                    h.col(|ui| {
                        let mut chk = all_checked;
                        if ui
                            .checkbox(&mut chk, "")
                            .on_hover_text(txt(
                                lang,
                                "Tüm eşleşenleri seç / temizle",
                                "Select / clear all visible matched tracks",
                            ))
                            .changed()
                        {
                            if chk {
                                for i in &matched_visible {
                                    state.checked_source_indices.insert(*i);
                                }
                            } else {
                                for i in &matched_visible {
                                    state.checked_source_indices.remove(i);
                                }
                            }
                        }
                    });
                    for title in [
                        "",
                        "#",
                        txt(lang, "Şarkı", "Title"),
                        txt(lang, "Artist", "Artist"),
                        txt(lang, "Albüm", "Album"),
                        txt(lang, "En Güçlü Hedef", "Top Target"),
                    ] {
                        h.col(|ui| {
                            ui.strong(title);
                        });
                    }
                })
                .body(|body| {
                    body.rows(22.0, indices.len(), |mut row| {
                        let entry = &plan.tracks[indices[row.index()]];
                        let selected = next_selected == Some(entry.source_index);
                        let has_match = !entry.candidates.is_empty();
                        row.col(|ui| {
                            let mut chk =
                                state.checked_source_indices.contains(&entry.source_index);
                            if ui
                                .add_enabled(has_match, egui::Checkbox::without_text(&mut chk))
                                .changed()
                            {
                                if chk {
                                    state.checked_source_indices.insert(entry.source_index);
                                } else {
                                    state.checked_source_indices.remove(&entry.source_index);
                                }
                            }
                        });
                        row.col(|ui| {
                            if icon_button(ui, Icon::Play, 12.0, true, "Play").clicked() {
                                actions.push(PlayAction::PlayFromList {
                                    tracks: vec![entry.track.clone()],
                                    start_idx: 0,
                                });
                            }
                        });
                        row.col(|ui| {
                            ui.label(format!("{}", entry.track.position + 1));
                        });
                        row.col(|ui| {
                            if ui.selectable_label(selected, &entry.track.title).clicked() {
                                next_selected = Some(entry.source_index);
                            }
                        });
                        row.col(|ui| {
                            ui.label(entry.track.primary_artist_name().unwrap_or("-"));
                        });
                        row.col(|ui| {
                            ui.label(
                                entry
                                    .track
                                    .album
                                    .as_ref()
                                    .map(|a| a.name.as_str())
                                    .unwrap_or("-"),
                            );
                        });
                        row.col(|ui| {
                            if let Some(top) = entry.candidates.first() {
                                let badge = if top.already_in_target {
                                    format!(
                                        "{} ({}) *",
                                        top.target_playlist_title, top.matched_tracks
                                    )
                                } else {
                                    format!(
                                        "{} ({})",
                                        top.target_playlist_title, top.matched_tracks
                                    )
                                };
                                let color = if top.already_in_target {
                                    egui::Color32::from_rgb(235, 180, 70)
                                } else {
                                    egui::Color32::from_rgb(90, 200, 120)
                                };
                                if ui.colored_label(color, badge).clicked() {
                                    next_selected = Some(entry.source_index);
                                }
                            } else {
                                ui.weak("-");
                            }
                        });
                    });
                });
            state.selected_track_idx = next_selected;
        }
        SmartRouteViewMode::GroupArtist | SmartRouteViewMode::GroupAlbum => {
            let needle = state.search_query.trim().to_ascii_lowercase();
            let groups = if state.view_mode == SmartRouteViewMode::GroupArtist {
                &state.cached_artist_groups
            } else {
                &state.cached_album_groups
            };
            let visible: Vec<usize> = groups
                .iter()
                .enumerate()
                .filter(|(_, g)| {
                    (state.filter != SmartRouteFilter::Matched || g.top_target_id.is_some())
                        && (state.filter != SmartRouteFilter::Unmatched
                            || g.top_target_id.is_none())
                        && (needle.is_empty()
                            || g.label.to_ascii_lowercase().contains(&needle)
                            || g.top_target_title
                                .as_deref()
                                .is_some_and(|t| t.to_ascii_lowercase().contains(&needle)))
                })
                .map(|(i, _)| i)
                .collect();

            let mut next_group = state.selected_group_key.clone();
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .column(Column::initial(200.0).clip(true))
                .column(Column::exact(68.0))
                .column(Column::initial(200.0).clip(true))
                .column(Column::remainder())
                .header(22.0, |mut h| {
                    for title in [
                        txt(lang, "Grup", "Group"),
                        txt(lang, "Havuzda", "In Pool"),
                        txt(lang, "Önerilen Hedef", "Suggested Target"),
                        txt(lang, "Toplu İşlem", "Bulk Action"),
                    ] {
                        h.col(|ui| {
                            ui.strong(title);
                        });
                    }
                })
                .body(|body| {
                    body.rows(24.0, visible.len(), |mut row| {
                        let g = &groups[visible[row.index()]];
                        let selected = next_group.as_deref() == Some(g.key.as_str());
                        row.col(|ui| {
                            if ui.selectable_label(selected, &g.label).clicked() {
                                next_group = Some(g.key.clone());
                            }
                        });
                        row.col(|ui| {
                            ui.label(format!("{}", g.source_indices.len()));
                        });
                        row.col(|ui| {
                            if let Some(title) = &g.top_target_title {
                                ui.colored_label(
                                    egui::Color32::from_rgb(90, 200, 120),
                                    format!("{title} ({})", g.top_target_match_count),
                                );
                            } else {
                                ui.weak("-");
                            }
                        });
                        row.col(|ui| {
                            if let (Some(tid), Some(ttitle)) =
                                (&g.top_target_id, &g.top_target_title)
                                && ui
                                    .add_enabled(
                                        source_editable,
                                        egui::Button::new(txt(lang, "Grubu Taşı", "Move Group")),
                                    )
                                    .clicked()
                            {
                                let tracks: Vec<Track> = g
                                    .source_indices
                                    .iter()
                                    .filter_map(|&idx| {
                                        plan.tracks.get(idx).map(|m| m.track.clone())
                                    })
                                    .collect();
                                *pending_transfer = Some(PendingTransfer {
                                    target_id: tid.clone(),
                                    target_title: ttitle.clone(),
                                    tracks,
                                    action: RouteActionKind::Move,
                                });
                            }
                        });
                    });
                });
            state.selected_group_key = next_group;
        }
    }
}

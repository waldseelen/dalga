use eframe::egui;
use egui_extras::{Column, TableBuilder};
use ytm_ops::RouteActionKind;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::playback_ops::PlayAction;
use crate::tokens;
use crate::views::buttons;
use crate::views::smart_route_drawer::{PendingRoute, group_request};
use crate::views::smart_route_state::{SmartRouteFilter, SmartRouteViewMode, SmartRouteViewState};

pub fn show_left_table(
    ui: &mut egui::Ui,
    state: &mut SmartRouteViewState,
    source_editable: bool,
    lang: ResolvedLang,
    actions: &mut Vec<PlayAction>,
    pending: &mut Option<PendingRoute>,
) {
    let pal = crate::views::tool_frame::current_palette(ui);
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
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .resizable(true)
                .column(Column::exact(24.0))
                .column(Column::exact(34.0))
                .column(Column::exact(42.0))
                .column(Column::initial(180.0).clip(true))
                .column(Column::initial(120.0).clip(true))
                .column(Column::initial(120.0).clip(true))
                .column(Column::remainder().clip(true))
                .header(24.0, |mut h| {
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
                        txt(lang, "Sanatçı", "Artist"),
                        txt(lang, "Albüm", "Album"),
                        txt(lang, "Önerilen liste", "Suggested playlist"),
                    ] {
                        h.col(|ui| {
                            ui.label(egui::RichText::new(title).small().color(pal.text_subtle));
                        });
                    }
                })
                .body(|body| {
                    body.rows(tokens::ROW_HEIGHT_COMPACT, indices.len(), |mut row| {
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
                            let play = txt(lang, "Çal", "Play");
                            if buttons::icon_button(ui, &pal, Icon::Play, play, false, true)
                                .clicked()
                            {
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
                                let (badge, color) = if top.already_in_target {
                                    let there = txt(lang, "zaten var", "already there");
                                    (
                                        format!("{there}: {}", top.target_playlist_title),
                                        pal.text_subtle,
                                    )
                                } else {
                                    (top.target_playlist_title.clone(), pal.text_primary)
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
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .resizable(true)
                .column(Column::initial(200.0).clip(true))
                .column(Column::exact(68.0))
                .column(Column::initial(200.0).clip(true))
                .column(Column::remainder())
                .header(24.0, |mut h| {
                    for title in [
                        txt(lang, "Grup", "Group"),
                        txt(lang, "Şarkı", "Songs"),
                        txt(lang, "Önerilen liste", "Suggested playlist"),
                        "",
                    ] {
                        h.col(|ui| {
                            ui.label(egui::RichText::new(title).small().color(pal.text_subtle));
                        });
                    }
                })
                .body(|body| {
                    body.rows(tokens::ROW_HEIGHT_COMPACT, visible.len(), |mut row| {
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
                                ui.label(title);
                            } else {
                                ui.weak("-");
                            }
                        });
                        row.col(|ui| {
                            if g.top_target_id.is_some()
                                && buttons::quiet(
                                    ui,
                                    &pal,
                                    None,
                                    txt(lang, "Grubu taşı", "Move group"),
                                    source_editable,
                                )
                                .clicked()
                                && let Some(request) = group_request(plan, g)
                            {
                                *pending = Some((vec![request], RouteActionKind::Move));
                            }
                        });
                    });
                });
            state.selected_group_key = next_group;
        }
    }
}

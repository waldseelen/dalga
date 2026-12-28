//! Groups matched songs by their best target and draws the "send all" card of Smart Route.

use std::collections::HashMap;

use eframe::egui::{self, RichText};
use ytm_ops::{RouteActionKind, SmartRoutePlan};

use crate::i18n::{ResolvedLang, txt};
use crate::tokens;
use crate::views::buttons;
use crate::views::smart_route_stage::RouteRequest;
use crate::views::smart_route_state::SmartRouteViewState;
use crate::views::tool_frame::{calm_card, current_palette};

/// Group matched songs from `source_indices` by their best target, largest group first.
#[must_use]
pub fn collect_requests(plan: &SmartRoutePlan, source_indices: &[usize]) -> Vec<RouteRequest> {
    let mut by_target: HashMap<&str, RouteRequest> = HashMap::new();
    for &idx in source_indices {
        let Some(entry) = plan.tracks.get(idx) else {
            continue;
        };
        let Some(top) = entry.candidates.first() else {
            continue;
        };
        by_target
            .entry(top.target_playlist_id.as_str())
            .or_insert_with(|| RouteRequest {
                target_id: top.target_playlist_id.clone(),
                target_title: top.target_playlist_title.clone(),
                tracks: Vec::new(),
            })
            .tracks
            .push(entry.track.clone());
    }
    let mut out: Vec<RouteRequest> = by_target.into_values().collect();
    out.sort_by(|a, b| {
        b.tracks
            .len()
            .cmp(&a.tracks.len())
            .then_with(|| a.target_title.cmp(&b.target_title))
    });
    out
}

/// Draw the summary and the move/copy buttons for all matched, or all ticked, songs.
pub fn show_bulk_route_card(
    ui: &mut egui::Ui,
    state: &mut SmartRouteViewState,
    source_editable: bool,
    lang: ResolvedLang,
    pending: &mut Option<(Vec<RouteRequest>, RouteActionKind)>,
) {
    let Some(plan) = state.plan_state.data() else {
        return;
    };

    let using_checked = !state.checked_source_indices.is_empty();
    let active_indices: Vec<usize> = if using_checked {
        state
            .cached_filtered_track_indices
            .iter()
            .copied()
            .filter(|i| state.checked_source_indices.contains(i))
            .collect()
    } else {
        state
            .cached_filtered_track_indices
            .iter()
            .copied()
            .filter(|&i| plan.tracks.get(i).is_some_and(|t| !t.candidates.is_empty()))
            .collect()
    };

    let mut by_target: HashMap<&str, (&str, usize, usize)> = HashMap::new();
    let mut total_tracks = 0usize;
    for &idx in &active_indices {
        let Some(top) = plan.tracks.get(idx).and_then(|e| e.candidates.first()) else {
            continue;
        };
        let slot = by_target.entry(top.target_playlist_id.as_str()).or_insert((
            top.target_playlist_title.as_str(),
            0,
            0,
        ));
        slot.1 += 1;
        total_tracks += 1;
        if top.already_in_target {
            slot.2 += 1;
        }
    }
    let mut summary: Vec<(&str, usize, usize)> = by_target.into_values().collect();
    summary.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));

    let pal = current_palette(ui);
    calm_card(ui, &pal, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_XS;
        ui.horizontal_wrapped(|ui| {
            let label = if using_checked {
                txt(lang, "Seçilen şarkılar", "Selected songs")
            } else {
                txt(lang, "Eşleşen tüm şarkılar", "All matched songs")
            };
            ui.label(RichText::new(format!("{label}: {total_tracks}")).color(pal.text_primary));
            if using_checked
                && buttons::quiet(
                    ui,
                    &pal,
                    None,
                    txt(lang, "Seçimi kaldır", "Clear selection"),
                    true,
                )
                .clicked()
            {
                state.checked_source_indices.clear();
            }
        });

        let small = |ui: &mut egui::Ui, text: String| {
            let text = RichText::new(text).small().color(pal.text_muted);
            ui.add(egui::Label::new(text).wrap());
        };
        if total_tracks == 0 {
            let none = txt(
                lang,
                "Bu görünümde gönderilecek şarkı yok.",
                "No songs to send in this view.",
            );
            small(ui, none.to_string());
            return;
        }
        for &(title, count, already) in summary.iter().take(5) {
            small(
                ui,
                match (lang, already) {
                    (_, 0) => format!("→ {title}: {count}"),
                    (ResolvedLang::Tr, _) => format!("→ {title}: {count} ({already} zaten var)"),
                    (ResolvedLang::En, _) => {
                        format!("→ {title}: {count} ({already} already there)")
                    }
                },
            );
        }
        if summary.len() > 5 {
            let more = txt(lang, "liste daha", "more playlists");
            small(ui, format!("+{} {more}", summary.len() - 5));
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
            let move_label = txt(lang, "Hepsini taşı", "Move all");
            if buttons::secondary(ui, &pal, None, move_label, source_editable).clicked() {
                let requests = collect_requests(plan, &active_indices);
                *pending = Some((requests, RouteActionKind::Move));
            }
            let copy_label = txt(lang, "Hepsini kopyala", "Copy all");
            if buttons::quiet(ui, &pal, None, copy_label, true).clicked() {
                let requests = collect_requests(plan, &active_indices);
                *pending = Some((requests, RouteActionKind::Copy));
            }
        });
    });
}

//! Side panel of Smart Route: where the chosen song or group can go.

use eframe::egui::{self, RichText};
use ytm_core::Track;
use ytm_ops::{RouteActionKind, RouteCandidate, RouteGroupSummary, SmartRoutePlan};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::smart_route_stage::RouteRequest;
use crate::views::smart_route_state::{SmartRouteViewMode, SmartRouteViewState};
use crate::views::tool_frame::{calm_card, current_palette, status_notice};

/// Songs, their target and what to do with them.
pub type PendingRoute = (Vec<RouteRequest>, RouteActionKind);

/// The songs of a group and the playlist that fits it best.
#[must_use]
pub(super) fn group_request(
    plan: &SmartRoutePlan,
    group: &RouteGroupSummary,
) -> Option<RouteRequest> {
    Some(RouteRequest {
        target_id: group.top_target_id.clone()?,
        target_title: group.top_target_title.clone()?,
        tracks: group
            .source_indices
            .iter()
            .filter_map(|&idx| plan.tracks.get(idx).map(|m| m.track.clone()))
            .collect(),
    })
}

pub fn show_right_drawer(
    ui: &mut egui::Ui,
    state: &SmartRouteViewState,
    source_editable: bool,
    manifest_locked: bool,
    lang: ResolvedLang,
    pending: &mut Option<PendingRoute>,
) {
    let pal = current_palette(ui);
    ui.spacing_mut().item_spacing.y = tokens::SPACE_SM;
    if !source_editable {
        let text = if manifest_locked {
            txt(
                lang,
                "Liste eksik yüklendi. Taşımak için önce yenileyin, kopyalamak serbest.",
                "This playlist loaded only in part. Refresh it to move songs; copying works.",
            )
        } else {
            txt(
                lang,
                "Bu listeyi düzenleyemezsiniz. Şarkıları yalnızca kopyalayabilirsiniz.",
                "You cannot edit this playlist. Its songs can only be copied.",
            )
        };
        status_notice(ui, Icon::Warn, pal.status_warn, text);
    }
    let Some(plan) = state.plan_state.data() else {
        return;
    };
    let groups = match state.view_mode {
        SmartRouteViewMode::Tracks => None,
        SmartRouteViewMode::GroupArtist => Some(&state.cached_artist_groups),
        SmartRouteViewMode::GroupAlbum => Some(&state.cached_album_groups),
    };
    if let Some(groups) = groups {
        let chosen = state
            .selected_group_key
            .as_ref()
            .and_then(|key| groups.iter().find(|g| &g.key == key));
        match chosen {
            Some(group) => show_group(ui, &pal, plan, group, source_editable, lang, pending),
            None => muted(
                ui,
                &pal,
                txt(
                    lang,
                    "Nereye gidebileceğini görmek için bir grup seçin.",
                    "Choose a group to see where it can go.",
                ),
            ),
        }
        return;
    }

    let Some(entry) = state.selected_track_idx.and_then(|i| plan.tracks.get(i)) else {
        let text = txt(
            lang,
            "Nereye gidebileceğini görmek için bir şarkı seçin.",
            "Choose a song to see where it can go.",
        );
        muted(ui, &pal, text);
        return;
    };
    heading(ui, &pal, &entry.track.title);
    muted(ui, &pal, entry.track.primary_artist_name().unwrap_or("-"));
    if entry.candidates.is_empty() {
        let text = txt(
            lang,
            "Bu şarkıya uyan başka liste bulunamadı.",
            "No other playlist fits this song.",
        );
        muted(ui, &pal, text);
        return;
    }
    for candidate in &entry.candidates {
        show_candidate(
            ui,
            &pal,
            candidate,
            &entry.track,
            source_editable,
            lang,
            pending,
        );
    }
}

fn heading(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).color(pal.text_primary)).wrap());
}

fn muted(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    let text = RichText::new(text).small().color(pal.text_muted);
    ui.add(egui::Label::new(text).wrap());
}

fn show_group(
    ui: &mut egui::Ui,
    pal: &Palette,
    plan: &SmartRoutePlan,
    group: &RouteGroupSummary,
    source_editable: bool,
    lang: ResolvedLang,
    pending: &mut Option<PendingRoute>,
) {
    heading(
        ui,
        pal,
        &format!("{} ({})", group.label, group.source_indices.len()),
    );
    let Some(title) = &group.top_target_title else {
        let text = txt(
            lang,
            "Bu gruba uyan liste bulunamadı.",
            "No playlist fits this group.",
        );
        muted(ui, pal, text);
        return;
    };
    calm_card(ui, pal, |ui| {
        heading(ui, pal, &format!("→ {title}"));
        let (matches, already) = (
            group.top_target_match_count,
            group.already_in_top_target_count,
        );
        let mut text = match lang {
            ResolvedLang::Tr => format!("Bu listede {matches} benzer şarkı var."),
            ResolvedLang::En => format!("{matches} similar songs are in this playlist."),
        };
        if already > 0 {
            text.push_str(&match lang {
                ResolvedLang::Tr => format!(" {already} şarkı orada zaten var."),
                ResolvedLang::En => format!(" {already} of these songs are already there."),
            });
        }
        muted(ui, pal, &text);
        if let Some(action) = send_buttons(ui, pal, lang, source_editable, false)
            && let Some(request) = group_request(plan, group)
        {
            *pending = Some((vec![request], action));
        }
    });
}

fn show_candidate(
    ui: &mut egui::Ui,
    pal: &Palette,
    candidate: &RouteCandidate,
    track: &Track,
    source_editable: bool,
    lang: ResolvedLang,
    pending: &mut Option<PendingRoute>,
) {
    calm_card(ui, pal, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_XS;
        heading(ui, pal, &format!("→ {}", candidate.target_playlist_title));
        let mut why = Vec::new();
        for (count, name) in [
            (
                candidate.artist_matches,
                txt(lang, "aynı sanatçı", "same artist"),
            ),
            (
                candidate.album_matches,
                txt(lang, "aynı albüm", "same album"),
            ),
            (
                candidate.title_matches,
                txt(lang, "benzer ad", "similar title"),
            ),
        ] {
            if count > 0 {
                why.push(format!("{name}: {count}"));
            }
        }
        muted(ui, pal, &why.join(" · "));
        if candidate.already_in_target {
            let text = txt(
                lang,
                "Bu şarkı orada zaten var.",
                "This song is already there.",
            );
            status_notice(ui, Icon::Check, pal.status_warn, text);
        }
        let already = candidate.already_in_target;
        if let Some(action) = send_buttons(ui, pal, lang, source_editable, already) {
            let request = RouteRequest {
                target_id: candidate.target_playlist_id.clone(),
                target_title: candidate.target_playlist_title.clone(),
                tracks: vec![track.clone()],
            };
            *pending = Some((vec![request], action));
        }
    });
}

/// Move and copy buttons. A song the target already has can only leave this playlist.
fn send_buttons(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    source_editable: bool,
    already_there: bool,
) -> Option<RouteActionKind> {
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        let move_label = if already_there {
            txt(lang, "Bu listeden sil", "Remove from this playlist")
        } else {
            txt(lang, "Taşı", "Move")
        };
        if buttons::secondary(ui, pal, None, move_label, source_editable).clicked() {
            action = Some(RouteActionKind::Move);
        }
        if !already_there
            && buttons::quiet(ui, pal, None, txt(lang, "Kopyala", "Copy"), true).clicked()
        {
            action = Some(RouteActionKind::Copy);
        }
    });
    action
}

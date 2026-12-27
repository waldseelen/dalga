use std::collections::HashMap;

use eframe::egui;
use ytm_core::{Playlist, Track};
use ytm_ops::{RouteActionKind, RouteCandidate, SmartRoutePlan, plan_route_transfer};

use crate::i18n::ResolvedLang;
use crate::navigation::ToastState;
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::views::smart_route_state::{SmartRouteViewMode, SmartRouteViewState};

pub struct PendingTransfer {
    pub target_id: String,
    pub target_title: String,
    pub tracks: Vec<Track>,
    pub action: RouteActionKind,
}

fn txt(lang: ResolvedLang, tr_s: &'static str, en_s: &'static str) -> &'static str {
    match lang {
        ResolvedLang::Tr => tr_s,
        ResolvedLang::En => en_s,
    }
}

pub fn show_right_drawer(
    ui: &mut egui::Ui,
    state: &SmartRouteViewState,
    source_editable: bool,
    manifest_locked: bool,
    lang: ResolvedLang,
    pending_transfer: &mut Option<PendingTransfer>,
) {
    let pal = crate::views::tool_frame::current_palette(ui);
    ui.label(
        egui::RichText::new(txt(
            lang,
            "Eşleşme Uyarıları & Gönderim",
            "Match alerts & routing",
        ))
        .font(egui::FontId::new(
            crate::tokens::FONT_BODY,
            crate::fonts::semibold_family(),
        ))
        .color(pal.text_primary),
    );
    if !source_editable {
        ui.colored_label(
            pal.status_err,
            if manifest_locked {
                txt(
                    lang,
                    "Kaynak liste eksik yüklendi — Taşıma kilitli.",
                    "Source fetch incomplete — Move locked.",
                )
            } else {
                txt(
                    lang,
                    "Kaynak liste salt-okunur — yalnızca Kopyala aktif.",
                    "Read-only source — Copy only.",
                )
            },
        );
    }
    ui.separator();

    let Some(plan) = state.plan_state.data() else {
        return;
    };

    if state.view_mode != SmartRouteViewMode::Tracks
        && let Some(gkey) = &state.selected_group_key
    {
        let groups = if state.view_mode == SmartRouteViewMode::GroupArtist {
            &state.cached_artist_groups
        } else {
            &state.cached_album_groups
        };
        if let Some(g) = groups.iter().find(|x| &x.key == gkey) {
            ui.strong(format!("{} ({})", g.label, g.source_indices.len()));
            if let (Some(tid), Some(ttitle)) = (&g.top_target_id, &g.top_target_title) {
                ui.label(format!(
                    "{}: {ttitle} ({} {})",
                    txt(lang, "Önerilen hedef", "Suggested target"),
                    g.top_target_match_count,
                    txt(lang, "eşleşme", "matches")
                ));
                if g.already_in_top_target_count > 0 {
                    ui.colored_label(
                        pal.status_warn,
                        format!(
                            "{} {}",
                            g.already_in_top_target_count,
                            txt(
                                lang,
                                "şarkı hedefte zaten var (sadece kaynaktan silinir)",
                                "already in target (source removal only)"
                            )
                        ),
                    );
                }
                ui.horizontal(|ui| {
                    let tracks: Vec<Track> = g
                        .source_indices
                        .iter()
                        .filter_map(|&idx| plan.tracks.get(idx).map(|m| m.track.clone()))
                        .collect();
                    if ui
                        .add_enabled(
                            source_editable,
                            egui::Button::new(txt(lang, "Tümünü Taşı", "Move All")),
                        )
                        .clicked()
                    {
                        *pending_transfer = Some(PendingTransfer {
                            target_id: tid.clone(),
                            target_title: ttitle.clone(),
                            tracks: tracks.clone(),
                            action: RouteActionKind::Move,
                        });
                    }
                    if ui.button(txt(lang, "Kopyala", "Copy")).clicked() {
                        *pending_transfer = Some(PendingTransfer {
                            target_id: tid.clone(),
                            target_title: ttitle.clone(),
                            tracks,
                            action: RouteActionKind::Copy,
                        });
                    }
                });
            } else {
                ui.weak(txt(
                    lang,
                    "Eşik değerini geçen hedef liste yok.",
                    "No target playlist meets the threshold.",
                ));
            }
            return;
        }
    }

    let Some(sel_idx) = state.selected_track_idx else {
        ui.weak(txt(
            lang,
            "Detay ve hedef listeleri görmek için soldan bir şarkı seç.",
            "Select a track to inspect target playlists.",
        ));
        return;
    };
    let Some(entry) = plan.tracks.get(sel_idx) else {
        return;
    };

    ui.strong(&entry.track.title);
    ui.small(entry.track.primary_artist_name().unwrap_or("-"));
    if let Some(alb) = &entry.track.album {
        ui.small(&alb.name);
    }
    ui.separator();

    if entry.candidates.is_empty() {
        ui.weak(txt(
            lang,
            "Seçili eşik için eşleşen başka liste bulunamadı.",
            "No matching target playlists for the current threshold.",
        ));
        return;
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        for cand in &entry.candidates {
            show_candidate_card(
                ui,
                cand,
                &entry.track,
                source_editable,
                lang,
                pending_transfer,
            );
        }
    });
}

fn show_candidate_card(
    ui: &mut egui::Ui,
    cand: &RouteCandidate,
    track: &Track,
    source_editable: bool,
    lang: ResolvedLang,
    pending_transfer: &mut Option<PendingTransfer>,
) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong(&cand.target_playlist_title);
        ui.small(format!(
            "{}: {}  |  A:{}  Alb:{}  T:{}",
            txt(lang, "Eşleşen şarkı", "Matched tracks"),
            cand.matched_tracks,
            cand.artist_matches,
            cand.album_matches,
            cand.title_matches
        ));
        if !cand.sample_evidence.is_empty() {
            ui.small(&cand.sample_evidence);
        }
        if cand.already_in_target {
            let pal = crate::views::tool_frame::current_palette(ui);
            ui.colored_label(
                pal.status_warn,
                txt(
                    lang,
                    "Bu şarkı bu listede zaten var — Taşı dersen sadece kaynaktan silinir.",
                    "Already in this playlist — Move removes it from source only.",
                ),
            );
        }
        ui.horizontal(|ui| {
            let move_label = if cand.already_in_target {
                txt(
                    lang,
                    "Kaynaktan Sil (Zaten Var)",
                    "Remove from Source (Exists)",
                )
            } else {
                txt(lang, "Taşı", "Move")
            };
            if ui
                .add_enabled(source_editable, egui::Button::new(move_label))
                .clicked()
            {
                *pending_transfer = Some(PendingTransfer {
                    target_id: cand.target_playlist_id.clone(),
                    target_title: cand.target_playlist_title.clone(),
                    tracks: vec![track.clone()],
                    action: RouteActionKind::Move,
                });
            }
            if !cand.already_in_target && ui.button(txt(lang, "Kopyala", "Copy")).clicked() {
                *pending_transfer = Some(PendingTransfer {
                    target_id: cand.target_playlist_id.clone(),
                    target_title: cand.target_playlist_title.clone(),
                    tracks: vec![track.clone()],
                    action: RouteActionKind::Copy,
                });
            }
        });
    });
    ui.add_space(4.0);
}

pub fn stage_transfer(
    plan: Option<&SmartRoutePlan>,
    playlist_cache: &HashMap<String, Playlist>,
    req: PendingTransfer,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    lang: ResolvedLang,
) {
    let Some(plan) = plan else {
        return;
    };
    let empty_target = Playlist {
        id: req.target_id.clone(),
        title: req.target_title.clone(),
        description: None,
        privacy: ytm_core::PlaylistPrivacy::Private,
        track_count: 0,
        owned: true,
        tracks: Vec::new(),
    };
    let target_pl = playlist_cache.get(&req.target_id).unwrap_or(&empty_target);
    let transfer = plan_route_transfer(
        &plan.source_playlist_id,
        &plan.source_playlist_title,
        target_pl,
        &req.tracks,
        req.action,
    );

    let mut last_eid = None;
    if !transfer.tracks_to_add.is_empty() {
        last_eid = Some(sync_queue.push(StagedOp::AddTracks {
            playlist_id: transfer.target_playlist_id.clone(),
            playlist_title: transfer.target_playlist_title.clone(),
            tracks: transfer.tracks_to_add.clone(),
            allow_duplicates: false,
        }));
    }
    if !transfer.tracks_to_remove_from_source.is_empty() {
        last_eid = Some(sync_queue.push(StagedOp::RemoveTracks {
            playlist_id: transfer.source_playlist_id.clone(),
            playlist_title: transfer.source_playlist_title.clone(),
            tracks: transfer.tracks_to_remove_from_source.clone(),
        }));
    }

    let added = transfer.tracks_to_add.len();
    let already = transfer.already_in_target_removed.len();
    let target_title = &req.target_title;
    let msg = match (lang, req.action, added, already) {
        (ResolvedLang::Tr, RouteActionKind::Move, 0, a) if a > 0 => format!(
            "'{target_title}' listesinde zaten varmış — {a} şarkı kaynaktan silinmek üzere Sync'e eklendi."
        ),
        (ResolvedLang::Tr, RouteActionKind::Move, n, a) if a > 0 => format!(
            "'{target_title}' hedefine {n} şarkı taşındı ({a} şarkı zaten varmış, kaynaktan silindi)."
        ),
        (ResolvedLang::Tr, RouteActionKind::Move, n, _) => {
            format!("'{target_title}' hedefine {n} şarkı taşınmak üzere Sync'e eklendi.")
        }
        (ResolvedLang::Tr, RouteActionKind::Copy, n, _) => {
            format!("'{target_title}' hedefine {n} şarkı kopyalanmak üzere Sync'e eklendi.")
        }
        (ResolvedLang::En, RouteActionKind::Move, 0, a) if a > 0 => {
            format!("Already in '{target_title}' — staged {a} source removal(s) to Sync.")
        }
        (ResolvedLang::En, RouteActionKind::Move, n, a) if a > 0 => format!(
            "Staged move of {n} track(s) to '{target_title}' ({a} already present, removed from source)."
        ),
        (ResolvedLang::En, RouteActionKind::Move, n, _) => {
            format!("Staged move of {n} track(s) to '{target_title}' in Sync.")
        }
        (ResolvedLang::En, RouteActionKind::Copy, n, _) => {
            format!("Staged copy of {n} track(s) to '{target_title}' in Sync.")
        }
    };
    *toast = Some(ToastState::staged(msg, last_eid));
}

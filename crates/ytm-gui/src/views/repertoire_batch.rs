use std::collections::HashSet;

use eframe::egui;
use ytm_core::{Playlist, PlaylistPrivacy, PlaylistSummary, Track};

use crate::i18n::{ResolvedLang, txt};
use crate::navigation::ToastState;
use crate::state::{ConfirmedMutation, PendingMutation, RepertoireTreeState};
use crate::sync_queue::{StagedEntry, StagedOp, SyncQueue};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::repertoire_target::PlaylistMatches;
use crate::views::repertoire_tree::selection_key;
use crate::views::tool_labels::{copy_notice, move_notice, privacy_label};

/// Collect unique tracks across selected rows, preserving first-seen order.
#[must_use]
pub(crate) fn unique_selected_tracks(picked: &[(&Playlist, Vec<Track>)]) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for (_, trs) in picked {
        for tr in trs {
            let key = if tr.video_id.is_empty() {
                format!("title::{}", tr.title)
            } else {
                tr.video_id.clone()
            };
            if seen.insert(key) {
                unique.push(tr.clone());
            }
        }
    }
    unique
}

/// Parameters bundled for `show_tree_selection_bar`.
pub(crate) struct TreeSelectionCtx<'a> {
    pub query: &'a str,
    pub matches: &'a [PlaylistMatches],
    pub playlists: &'a [PlaylistSummary],
    pub tree_state: &'a mut RepertoireTreeState,
    pub sync_queue: &'a mut SyncQueue,
    pub pending_modal: &'a mut Option<PendingMutation>,
    pub toast: &'a mut Option<ToastState>,
}

/// Action bar for bulk Select All, Create New Playlist, Copy, and Move in the Organizer.
pub(crate) fn show_tree_selection_bar(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    ctx: TreeSelectionCtx<'_>,
) {
    let TreeSelectionCtx {
        query,
        matches,
        playlists,
        tree_state,
        sync_queue,
        pending_modal,
        toast,
    } = ctx;
    let mut picked: Vec<(&Playlist, Vec<Track>)> = Vec::new();
    let mut total_selected = 0usize;
    let mut total_hits = 0usize;
    for g in matches {
        total_hits += g.tracks.len();
        let trs: Vec<Track> = g
            .tracks
            .iter()
            .filter(|t| {
                tree_state
                    .selected_keys
                    .contains(&selection_key(&g.playlist.id, t))
            })
            .cloned()
            .collect();
        if !trs.is_empty() {
            total_selected += trs.len();
            picked.push((&g.playlist, trs));
        }
    }
    if total_hits == 0 {
        return;
    }

    let unique_selected = unique_selected_tracks(&picked);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        if buttons::secondary(
            ui,
            pal,
            None,
            &format!("{} ({total_hits})", txt(lang, "Tümünü Seç", "Select All")),
            true,
        )
        .clicked()
        {
            for g in matches {
                for t in &g.tracks {
                    tree_state
                        .selected_keys
                        .insert(selection_key(&g.playlist.id, t));
                }
            }
        }
        if total_selected > 0
            && buttons::quiet(
                ui,
                pal,
                None,
                txt(lang, "Seçimi Temizle", "Clear Selection"),
                true,
            )
            .clicked()
        {
            tree_state.selected_keys.clear();
        }
        if total_selected > 0 {
            ui.label(
                egui::RichText::new(format!(
                    "{}: {} ({} {})",
                    txt(lang, "Seçili", "Selected"),
                    total_selected,
                    unique_selected.len(),
                    txt(lang, "tekil", "unique")
                ))
                .size(tokens::FONT_SMALL)
                .color(pal.text_muted),
            );
        }
    });

    if total_selected == 0 {
        return;
    }

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        ui.label(
            egui::RichText::new(txt(lang, "Yeni Liste:", "New Playlist:"))
                .size(tokens::FONT_SMALL)
                .color(pal.text_muted),
        );
        ui.add(
            egui::TextEdit::singleline(&mut tree_state.new_playlist_title)
                .desired_width(190.0)
                .hint_text(txt(lang, "Liste adı…", "Playlist name…")),
        );
        let q_trim = query.trim();
        if !q_trim.is_empty()
            && tree_state.new_playlist_title.trim().is_empty()
            && buttons::quiet(ui, pal, None, &format!("\"{q_trim}\""), true).clicked()
        {
            tree_state.new_playlist_title = q_trim.to_string();
        }
        egui::ComboBox::from_id_salt("rep_new_pl_privacy")
            .selected_text(privacy_label(lang, tree_state.new_playlist_privacy))
            .width(82.0)
            .show_ui(ui, |ui| {
                for p in [
                    PlaylistPrivacy::Private,
                    PlaylistPrivacy::Unlisted,
                    PlaylistPrivacy::Public,
                ] {
                    let label = privacy_label(lang, p);
                    ui.selectable_value(&mut tree_state.new_playlist_privacy, p, label);
                }
            });

        let clean_title = tree_state.new_playlist_title.trim().to_string();
        let can_create = !clean_title.is_empty() && !unique_selected.is_empty();
        if buttons::secondary(
            ui,
            pal,
            None,
            &format!(
                "{} ({})…",
                txt(lang, "Oluştur ve Ekle", "Create & Add"),
                unique_selected.len()
            ),
            can_create,
        )
        .clicked()
        {
            let cnt = unique_selected.len();
            let op = StagedOp::CreatePlaylist {
                title: clean_title.clone(),
                description: organizer_note(lang, q_trim),
                privacy: tree_state.new_playlist_privacy,
                tracks: unique_selected.clone(),
            };
            *pending_modal = Some(PendingMutation {
                title: match lang {
                    ResolvedLang::Tr => format!("'{clean_title}' listesi oluşturulsun mu?"),
                    ResolvedLang::En => format!("Create the playlist '{clean_title}'?"),
                },
                summary: match lang {
                    ResolvedLang::Tr => format!(
                        "YouTube Music'te {cnt} şarkıyla yeni liste oluşturulur. Gizlilik: {}.",
                        privacy_label(lang, tree_state.new_playlist_privacy)
                    ),
                    ResolvedLang::En => format!(
                        "A new playlist with {cnt} song(s) is made on YouTube Music. Privacy: {}.",
                        privacy_label(lang, tree_state.new_playlist_privacy)
                    ),
                },
                action: ConfirmedMutation::ExecuteSync {
                    entries: vec![StagedEntry {
                        id: 9_100_000_000,
                        op,
                        selected: true,
                    }],
                },
            });
            tree_state.selected_keys.clear();
            tree_state.new_playlist_title.clear();
        }
        if buttons::secondary(
            ui,
            pal,
            None,
            txt(lang, "Değişikliklere ekle", "Add to changes"),
            can_create,
        )
        .clicked()
        {
            let cnt = unique_selected.len();
            let eid = sync_queue.push(StagedOp::CreatePlaylist {
                title: clean_title.clone(),
                description: organizer_note(lang, q_trim),
                privacy: tree_state.new_playlist_privacy,
                tracks: unique_selected.clone(),
            });
            tree_state.selected_keys.clear();
            tree_state.new_playlist_title.clear();
            *toast = Some(ToastState::staged(
                match lang {
                    ResolvedLang::Tr => format!(
                        "{cnt} şarkılık yeni liste '{clean_title}' Değişiklikler'e eklendi."
                    ),
                    ResolvedLang::En => {
                        format!("Added new playlist '{clean_title}' with {cnt} song(s) to Changes.")
                    }
                },
                Some(eid),
            ));
        }
    });

    let target_info = tree_state.target_playlist_id.as_deref().and_then(|tid| {
        playlists
            .iter()
            .find(|p| p.id == tid && p.owned && !p.id.eq_ignore_ascii_case("LM"))
            .map(|p| (p.id.clone(), p.title.clone()))
    });

    if let Some((tid, ttitle)) = target_info {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
            let to_add: Vec<Track> = picked
                .iter()
                .filter(|(pl, _)| pl.id != tid)
                .flat_map(|(_, trs)| trs.clone())
                .collect();
            let unique_add = unique_selected_tracks(
                &picked
                    .iter()
                    .filter(|(pl, _)| pl.id != tid)
                    .cloned()
                    .collect::<Vec<_>>(),
            );
            if buttons::secondary(
                ui,
                pal,
                None,
                &format!(
                    "{} → {ttitle}",
                    txt(
                        lang,
                        "Kopyalamayı değişikliklere ekle",
                        "Add copy to changes"
                    )
                ),
                !to_add.is_empty(),
            )
            .clicked()
            {
                let cnt = unique_add.len();
                let eid = sync_queue.push(StagedOp::AddTracks {
                    playlist_id: tid.clone(),
                    playlist_title: ttitle.clone(),
                    tracks: unique_add.clone(),
                    allow_duplicates: false,
                });
                tree_state.selected_keys.clear();
                *toast = Some(ToastState::staged(
                    copy_notice(lang, cnt, &ttitle),
                    Some(eid),
                ));
            }
            if buttons::secondary(
                ui,
                pal,
                None,
                &format!("{} → {ttitle}…", txt(lang, "Hemen kopyala", "Copy now")),
                !unique_add.is_empty(),
            )
            .clicked()
            {
                let cnt = unique_add.len();
                let op = StagedOp::AddTracks {
                    playlist_id: tid.clone(),
                    playlist_title: ttitle.clone(),
                    tracks: unique_add,
                    allow_duplicates: false,
                };
                *pending_modal = Some(PendingMutation {
                    title: match lang {
                        ResolvedLang::Tr => format!("'{ttitle}' listesine eklensin mi?"),
                        ResolvedLang::En => format!("Add to '{ttitle}'?"),
                    },
                    summary: match lang {
                        ResolvedLang::Tr => {
                            format!("{cnt} şarkı hemen eklenir. Önce yerel yedek alınır.")
                        }
                        ResolvedLang::En => format!(
                            "{cnt} song(s) are added right away. A local backup is saved first."
                        ),
                    },
                    action: ConfirmedMutation::ExecuteSync {
                        entries: vec![StagedEntry {
                            id: 9_100_000_001,
                            op,
                            selected: true,
                        }],
                    },
                });
                tree_state.selected_keys.clear();
            }
            let can_move = picked
                .iter()
                .any(|(pl, _)| pl.id != tid && pl.owned && !pl.id.eq_ignore_ascii_case("LM"));
            if buttons::secondary(
                ui,
                pal,
                None,
                &format!(
                    "{} → {ttitle}",
                    txt(lang, "Taşımayı değişikliklere ekle", "Add move to changes")
                ),
                can_move,
            )
            .clicked()
            {
                let mut cnt = 0usize;
                let mut eid = None;
                for (pl, trs) in &picked {
                    if pl.id != tid && pl.owned && !pl.id.eq_ignore_ascii_case("LM") {
                        cnt += trs.len();
                        eid = Some(sync_queue.push(StagedOp::MoveTracks {
                            source_playlist_id: pl.id.clone(),
                            source_playlist_title: pl.title.clone(),
                            target_playlist_id: tid.clone(),
                            target_playlist_title: ttitle.clone(),
                            tracks: trs.clone(),
                        }));
                    }
                }
                tree_state.selected_keys.clear();
                *toast = Some(ToastState::staged(move_notice(lang, cnt, &ttitle), eid));
            }
        });
    }
}

/// Description of a playlist made from the Organizer's search.
fn organizer_note(lang: ResolvedLang, query: &str) -> String {
    match lang {
        ResolvedLang::Tr => format!("Dalga Düzenleyici ile oluşturuldu ({query})"),
        ResolvedLang::En => format!("Created from Dalga Organizer ({query})"),
    }
}

#[cfg(test)]
#[path = "repertoire_batch_tests.rs"]
mod tests;

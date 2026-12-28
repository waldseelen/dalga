//! Sort Playlist Studio tool using the shared calm [`tool_frame`].

use std::collections::HashMap;
use std::sync::mpsc::Sender;

use eframe::egui::{self, RichText};
use ytm_core::{FetchManifest, Playlist, PlaylistAccess, PlaylistSummary};
use ytm_ops::{SortField, SortPlan};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::state::{AsyncState, GuiTab, SortForm, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::tokens;
use crate::views::buttons;
use crate::views::components::{
    hash_form, load_plan_fingerprint, make_fingerprint, store_plan_fingerprint,
};
use crate::views::playlist_picker::PlaylistSource;
use crate::views::tool_frame::{
    ToolFrameConfig, current_lang, current_palette, empty_state, player_clearance, status_notice,
    tool_frame,
};
use crate::views::tool_labels;

const FP_SALT: &str = "sort_plan_fp";

#[path = "sort_parts.rs"]
mod parts;
use parts::{render_order_table, render_rules};

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    playlists: &[PlaylistSummary],
    active_playlist: Option<&Playlist>,
    manifest: Option<&FetchManifest>,
    selected_playlist_id: Option<&str>,
    form: &mut SortForm,
    plan_state: &mut AsyncState<SortPlan>,
    playlist_cache: &HashMap<String, Playlist>,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    cmd_tx: &Sender<WorkerCmd>,
) -> Option<String> {
    let lang = current_lang(ui.ctx());
    let pal = current_palette(ui);

    let keys_sig: Vec<(String, String)> = form
        .keys
        .iter()
        .map(|k| (format!("{:?}", k.field), format!("{:?}", k.direction)))
        .collect();
    let form_sig = hash_form(&(keys_sig, form.artist_spread, form.use_seed, form.seed));
    let current_fp =
        selected_playlist_id.map(|pid| make_fingerprint(pid, sync_queue.revision(), form_sig));
    let stored_fp = load_plan_fingerprint(ui.ctx(), FP_SALT);
    let plan_is_fresh = current_fp.is_some() && current_fp == stored_fp;

    let manifest_locked = manifest.is_some_and(|m| m.completeness.is_mutation_locked());
    let editable = active_playlist.is_some_and(|p| p.access() == PlaylistAccess::EditableOwned)
        && !manifest_locked;
    let (loading, error) = match &*plan_state {
        AsyncState::Loading(m) => (Some(m.as_str()), None),
        AsyncState::Failed(e) => (None, Some(e.as_str())),
        _ => (None, None),
    };
    let has_moves = plan_state.data().is_some_and(|p| !p.moves.is_empty());
    let mut stage_clicked = false;
    let plan_data = plan_state.data();

    let source = PlaylistSource {
        id_salt: "sort_playlist",
        playlists,
        selected: selected_playlist_id,
    };
    let shuffles = form.keys.iter().any(|k| k.field == SortField::Shuffle);
    let form_keys = &mut form.keys;

    let frame_cfg = ToolFrameConfig {
        id_salt: "tool_sort",
        max_width: tokens::CONTENT_MAX_PAGE,
        title: GuiTab::Sort.label(lang),
        summary: txt(
            lang,
            "Şarkıları seçtiğiniz kurallara göre sıralar. Önce yeni sırayı görürsünüz.",
            "Sorts the songs by the rules you choose. You see the new order first.",
        ),
        blocked: source.blocked(lang),
        source: Some(source),
        primary_label: txt(lang, "Sırayı önizle", "Preview order"),
        loading,
        error,
        error_hint: txt(
            lang,
            "Listeyi yenileyip yeniden deneyin.",
            "Refresh the playlist and try again.",
        ),
    };

    let out = tool_frame(
        ui,
        &pal,
        lang,
        &frame_cfg,
        |ui| {
            ui.vertical(|ui| render_rules(ui, lang, &pal, form_keys));
        },
        Some(|ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            ui.checkbox(
                &mut form.artist_spread,
                txt(
                    lang,
                    "Aynı sanatçıyı art arda getirme",
                    "Keep songs by one artist apart",
                ),
            );
            if shuffles {
                ui.checkbox(
                    &mut form.use_seed,
                    txt(lang, "Hep aynı karışım", "Repeatable shuffle"),
                );
                if form.use_seed {
                    ui.add(egui::DragValue::new(&mut form.seed))
                        .on_hover_text(txt(
                            lang,
                            "Aynı sayı aynı sırayı verir.",
                            "The same number gives the same order.",
                        ));
                }
            }
        }),
        |ui| {
            let Some(plan) = plan_data else {
                empty_state(
                    ui,
                    &pal,
                    Icon::Sync,
                    txt(lang, "Henüz önizleme yok", "No preview yet"),
                    txt(
                        lang,
                        "Sıralama kurallarını seçip Sırayı önizle düğmesine basın.",
                        "Choose sort rules and press Preview order.",
                    ),
                );
                player_clearance(ui);
                return;
            };
            if !plan_is_fresh {
                status_notice(
                    ui,
                    Icon::Warn,
                    pal.status_warn,
                    txt(
                        lang,
                        "Liste veya kurallar değişti. Devam etmek için yeniden önizleyin.",
                        "The playlist or rules changed. Preview again to continue.",
                    ),
                );
            } else if !editable && has_moves {
                status_notice(
                    ui,
                    Icon::Warn,
                    pal.status_err,
                    tool_labels::not_editable(lang, manifest_locked),
                );
            }
            if !has_moves {
                status_notice(
                    ui,
                    Icon::Check,
                    pal.status_ok,
                    txt(
                        lang,
                        "Liste zaten bu sırada. Yapılacak bir şey yok.",
                        "The playlist is already in this order. Nothing to do.",
                    ),
                );
            }
            let (total, moves) = (plan.target_order.len(), plan.moves.len());
            ui.label(
                RichText::new(match lang {
                    ResolvedLang::Tr => format!("{total} şarkı · {moves} şarkı yer değiştirecek"),
                    ResolvedLang::En => format!("{total} songs · {moves} will move"),
                })
                .small()
                .color(pal.text_subtle),
            );
            render_order_table(ui, lang, &pal, plan);
            player_clearance(ui);
        },
        |ui| {
            if has_moves
                && buttons::secondary(
                    ui,
                    &pal,
                    None,
                    txt(lang, "Değişikliklere ekle", "Add to changes"),
                    editable && plan_is_fresh,
                )
                .clicked()
            {
                stage_clicked = true;
            }
        },
    );

    if out.primary_clicked
        && let Some(pid) = selected_playlist_id
    {
        if let Some(fp) = &current_fp {
            store_plan_fingerprint(ui.ctx(), FP_SALT, fp.clone());
        }
        *plan_state = AsyncState::Loading(
            txt(lang, "Yeni sıra hazırlanıyor…", "Preparing the new order…").to_string(),
        );
        let _ = cmd_tx.send(WorkerCmd::PlanSort {
            playlist_id: pid.to_string(),
            spec: form.to_spec(),
        });
    } else if stage_clicked && let Some(plan) = plan_state.data() {
        let target_sids: Vec<String> = plan
            .target_order
            .iter()
            .filter_map(|t| t.set_video_id.clone())
            .collect();
        match sync_queue.stage_reorder(
            &plan.playlist_id,
            &plan.playlist_title,
            target_sids,
            playlist_cache,
        ) {
            Ok(n) => {
                *toast = Some(ToastState::staged(
                    match lang {
                        ResolvedLang::Tr => format!(
                            "'{}' için {n} taşıma Değişiklikler'e eklendi.",
                            plan.playlist_title
                        ),
                        ResolvedLang::En => format!(
                            "Added {n} move(s) for '{}' to Changes.",
                            plan.playlist_title
                        ),
                    },
                    sync_queue.last_entry_id(),
                ));
            }
            Err(e) => *toast = Some(ToastState::info(false, e)),
        }
    }
    out.picked
}

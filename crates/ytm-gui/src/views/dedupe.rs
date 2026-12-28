//! Find Duplicates Studio tool using the shared calm [`tool_frame`].

use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{FetchManifest, Playlist, PlaylistAccess, PlaylistSummary};
use ytm_ops::{DedupeConfig, DedupePlan, KeeperStrategy};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::state::{AsyncState, DedupeForm, GuiTab, WorkerCmd};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::tokens;
use crate::views::buttons;
use crate::views::components::{
    hash_form, load_plan_fingerprint, make_fingerprint, store_plan_fingerprint,
};
use crate::views::dedupe_controls::{keeper_label, show_filter_and_summary};
use crate::views::dedupe_state::DedupeViewState;
#[path = "dedupe_table.rs"]
mod table;
use crate::views::playlist_picker::PlaylistSource;
use crate::views::tool_frame::{
    ToolFrameConfig, current_palette, empty_state, player_clearance, status_notice, tool_frame,
};
use crate::views::tool_labels;
use table::render_results_table;

const FP_SALT: &str = "dedupe_plan_fp";

pub struct DedupeViewCtx<'a> {
    pub lang: ResolvedLang,
    pub active_playlist: Option<&'a Playlist>,
    pub manifest: Option<&'a FetchManifest>,
    pub playlists: &'a [PlaylistSummary],
    pub selected_playlist_id: Option<&'a str>,
    pub form: &'a mut DedupeForm,
    pub plan_state: &'a mut AsyncState<DedupePlan>,
    pub ui_state: &'a mut DedupeViewState,
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

pub fn show(ui: &mut egui::Ui, ctx: DedupeViewCtx<'_>) -> (Vec<PlayAction>, Option<String>) {
    let mut actions = Vec::new();
    let lang = ctx.lang;
    let pal = current_palette(ui);

    let form_sig = hash_form(&(
        (ctx.form.threshold * 1000.0).round() as i64,
        ctx.form.duration_tol,
        ctx.form.ignore_duration,
        ctx.form.exact_only,
        ctx.form.preserve_variants,
        ctx.form.keep as u8,
    ));
    let current_fp = ctx
        .selected_playlist_id
        .map(|pid| make_fingerprint(pid, ctx.sync_queue.revision(), form_sig));
    let stored_fp = load_plan_fingerprint(ui.ctx(), FP_SALT);
    let plan_is_fresh = current_fp.is_some() && current_fp == stored_fp;

    let manifest_locked = ctx
        .manifest
        .is_some_and(|m| m.completeness.is_mutation_locked());
    let editable = ctx
        .active_playlist
        .is_some_and(|p| p.access() == PlaylistAccess::EditableOwned)
        && !manifest_locked;

    if let Some(plan) = ctx.plan_state.data() {
        ctx.ui_state.ensure_cache(plan);
    }

    let (loading, error) = match &*ctx.plan_state {
        AsyncState::Loading(m) => (Some(m.as_str()), None),
        AsyncState::Failed(e) => (None, Some(e.as_str())),
        _ => (None, None),
    };
    let source = PlaylistSource {
        id_salt: "dedupe_playlist",
        playlists: ctx.playlists,
        selected: ctx.selected_playlist_id,
    };
    let mut stage_clicked = false;
    let mut pending_swap: Option<(usize, usize)> = None;
    let mut pending_toggle: Option<(usize, usize, bool)> = None;

    let frame_cfg = ToolFrameConfig {
        id_salt: "tool_dedupe",
        max_width: tokens::CONTENT_MAX_PAGE,
        title: GuiTab::Dedupe.label(lang),
        summary: txt(
            lang,
            "Bir listede birden fazla kez bulunan şarkıları gösterir. Hangisinin kalacağını siz seçersiniz.",
            "Shows songs that are in a playlist more than once. You choose which copy stays.",
        ),
        blocked: source.blocked(lang),
        source: Some(source),
        primary_label: txt(lang, "Tekrarları tara", "Scan duplicates"),
        loading,
        error,
        error_hint: txt(
            lang,
            "Listeyi yenileyip yeniden taramayı deneyin.",
            "Refresh the playlist and try scanning again.",
        ),
    };

    let selected_count = ctx.ui_state.cached_selected_count;
    let has_removals = ctx.plan_state.data().is_some_and(|p| p.total_removals > 0);
    let form = &mut *ctx.form;
    let ui_state = &mut *ctx.ui_state;
    let plan_data = ctx.plan_state.data();

    let out = tool_frame(
        ui,
        &pal,
        lang,
        &frame_cfg,
        |ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            ui.label(egui::RichText::new(txt(lang, "Hangisi kalsın", "Copy to keep")).small());
            egui::ComboBox::from_id_salt("dedupe_keep")
                .selected_text(keeper_label(lang, form.keep))
                .show_ui(ui, |ui| {
                    for strategy in [
                        KeeperStrategy::Quality,
                        KeeperStrategy::Oldest,
                        KeeperStrategy::Newest,
                    ] {
                        ui.selectable_value(&mut form.keep, strategy, keeper_label(lang, strategy));
                    }
                });
            ui.checkbox(
                &mut form.exact_only,
                txt(lang, "Yalnızca aynı video", "Same video only"),
            );
        },
        Some(|ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            ui.add(egui::Slider::new(&mut form.threshold, 0.70..=1.0).text(txt(
                lang,
                "En az benzerlik",
                "Minimum similarity",
            )));
            ui.horizontal(|ui| {
                let label = txt(lang, "İzin verilen süre farkı", "Allowed length difference");
                ui.label(egui::RichText::new(label).small());
                let suffix = txt(lang, " sn", " s");
                ui.add_enabled(
                    !form.ignore_duration,
                    egui::DragValue::new(&mut form.duration_tol).suffix(suffix),
                );
            });
            ui.checkbox(
                &mut form.ignore_duration,
                txt(lang, "Süreye bakma", "Ignore length"),
            );
            ui.checkbox(
                &mut form.preserve_variants,
                txt(
                    lang,
                    "Canlı ve remix sürümleri ayrı say",
                    "Treat live and remix versions as different",
                ),
            );
        }),
        |ui| {
            let Some(plan) = plan_data else {
                empty_state(
                    ui,
                    &pal,
                    Icon::Copy,
                    txt(lang, "Henüz tarama yapılmadı", "No scan yet"),
                    txt(
                        lang,
                        "Listeyi seçip Tekrarları tara düğmesine basın.",
                        "Pick a playlist and press Scan duplicates.",
                    ),
                );
                player_clearance(ui);
                return;
            };
            if plan.clusters.is_empty() {
                empty_state(
                    ui,
                    &pal,
                    Icon::Check,
                    txt(lang, "Tekrar bulunamadı", "No duplicates found"),
                    txt(
                        lang,
                        "Bu liste temiz. Daha geniş arama için gelişmiş seçeneklerden benzerliği düşürebilirsiniz.",
                        "This playlist is clean. Lower the similarity in Advanced options to search more widely.",
                    ),
                );
                player_clearance(ui);
                return;
            }
            if !plan_is_fresh {
                status_notice(
                    ui,
                    Icon::Warn,
                    pal.status_warn,
                    txt(
                        lang,
                        "Liste veya seçenekler değişti. Devam etmek için yeniden tarayın.",
                        "The playlist or options changed. Scan again to continue.",
                    ),
                );
            } else if !editable && has_removals {
                status_notice(
                    ui,
                    Icon::Warn,
                    pal.status_err,
                    tool_labels::not_editable(lang, manifest_locked),
                );
            }
            show_filter_and_summary(ui, plan, ui_state, lang);
            ui_state.ensure_cache(plan);
            render_results_table(
                ui,
                lang,
                &pal,
                plan,
                ui_state,
                &mut actions,
                &mut pending_swap,
                &mut pending_toggle,
            );
            player_clearance(ui);
        },
        |ui| {
            if has_removals {
                let can_stage = editable && plan_is_fresh && selected_count > 0;
                let lbl = match lang {
                    ResolvedLang::Tr => format!("Değişikliklere ekle ({selected_count})"),
                    ResolvedLang::En => format!("Add to changes ({selected_count})"),
                };
                if buttons::secondary(ui, &pal, None, &lbl, can_stage).clicked() {
                    stage_clicked = true;
                }
            }
        },
    );

    if out.primary_clicked
        && let Some(pid) = ctx.selected_playlist_id
    {
        if let Some(fp) = &current_fp {
            store_plan_fingerprint(ui.ctx(), FP_SALT, fp.clone());
        }
        ctx.ui_state.reset_for_new_plan();
        *ctx.plan_state = AsyncState::Loading(
            txt(lang, "Tekrarlar taranıyor…", "Scanning duplicates…").to_string(),
        );
        let _ = ctx.cmd_tx.send(WorkerCmd::PlanDedupe {
            playlist_id: pid.to_string(),
            config: DedupeConfig {
                fuzzy_threshold: ctx.form.threshold,
                duration_tolerance_sec: ctx.form.duration_tol,
                ignore_duration: ctx.form.ignore_duration,
                keep: ctx.form.keep,
                exact_only: ctx.form.exact_only,
                preserve_variants: ctx.form.preserve_variants,
            },
        });
    } else if stage_clicked && let Some(plan) = ctx.plan_state.data() {
        let removals = ctx.ui_state.collect_selected_removals(plan);
        let count = removals.len();
        let eid = ctx.sync_queue.push(StagedOp::RemoveTracks {
            playlist_id: plan.playlist_id.clone(),
            playlist_title: plan.playlist_title.clone(),
            tracks: removals,
        });
        *ctx.toast = Some(ToastState::staged(
            match lang {
                ResolvedLang::Tr => {
                    format!(
                        "'{}' için {count} silme Değişiklikler'e eklendi.",
                        plan.playlist_title
                    )
                }
                ResolvedLang::En => {
                    format!(
                        "Added {count} removal(s) for '{}' to Changes.",
                        plan.playlist_title
                    )
                }
            },
            Some(eid),
        ));
    }

    if let Some((cidx, midx)) = pending_swap {
        ctx.ui_state.swap_keeper(cidx, midx);
    }
    if let Some((cidx, midx, include)) = pending_toggle {
        ctx.ui_state.toggle_member_excluded(cidx, midx, include);
    }
    (actions, out.picked)
}

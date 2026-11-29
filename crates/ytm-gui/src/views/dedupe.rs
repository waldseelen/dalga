use std::sync::mpsc::Sender;

use eframe::egui;
use egui_extras::{Column, TableBuilder};
use ytm_core::{FetchManifest, Playlist, PlaylistAccess};
use ytm_ops::{DedupeConfig, DedupePlan, KeeperStrategy};

use crate::i18n::ResolvedLang;
use crate::icons::{Icon, icon_button};
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::state::{AsyncState, DedupeForm, WorkerCmd};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::views::async_banner;
use crate::views::components::{
    hash_form, load_plan_fingerprint, make_fingerprint, store_plan_fingerprint,
};
use crate::views::dedupe_controls::{keeper_label, show_filter_and_summary, txt};
use crate::views::dedupe_state::{DedupeViewState, cluster_member};

const FP_SALT: &str = "dedupe_plan_fp";

pub struct DedupeViewCtx<'a> {
    pub lang: ResolvedLang,
    pub active_playlist: Option<&'a Playlist>,
    pub manifest: Option<&'a FetchManifest>,
    pub selected_playlist_id: Option<&'a str>,
    pub form: &'a mut DedupeForm,
    pub plan_state: &'a mut AsyncState<DedupePlan>,
    pub ui_state: &'a mut DedupeViewState,
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

pub fn show(ui: &mut egui::Ui, ctx: DedupeViewCtx<'_>) -> Vec<PlayAction> {
    let mut actions = Vec::new();
    let lang = ctx.lang;

    ui.horizontal_wrapped(|ui| {
        if let Some(pl) = ctx.active_playlist {
            ui.strong(format!("{} ({})", pl.title, pl.tracks.len()));
            ui.separator();
        }
        ui.add(
            egui::Slider::new(&mut ctx.form.threshold, 0.70..=1.0)
                .text(txt(lang, "Benzerlik", "Threshold")),
        )
        .on_hover_text(txt(
            lang,
            "Fuzzy başlık/artist benzerlik eşiği (yüksek = daha katı)",
            "Fuzzy title/artist similarity threshold (higher = stricter)",
        ));
        ui.add(egui::DragValue::new(&mut ctx.form.duration_tol).suffix("s"))
            .on_hover_text(txt(
                lang,
                "İki şarkı arası izin verilen maksimum süre farkı",
                "Maximum allowed duration difference between candidate duplicates",
            ));
        ui.checkbox(
            &mut ctx.form.ignore_duration,
            txt(lang, "Süreyi yoksay", "Ignore duration"),
        );
        ui.checkbox(
            &mut ctx.form.exact_only,
            txt(lang, "Yalnızca birebir", "Exact only"),
        );
        ui.checkbox(
            &mut ctx.form.preserve_variants,
            txt(lang, "Varyantları koru", "Preserve variants"),
        )
        .on_hover_text(txt(
            lang,
            "Live, Remix, Acoustic, Sped Up, Instrumental sürümleri stüdyo kaydıyla birleştirme",
            "Keep Live, Remix, Acoustic, Sped Up, and Instrumental editions separate from studio tracks",
        ));

        egui::ComboBox::from_id_salt("dedupe_keep")
            .selected_text(keeper_label(lang, ctx.form.keep))
            .show_ui(ui, |ui| {
                for strategy in [
                    KeeperStrategy::Quality,
                    KeeperStrategy::Oldest,
                    KeeperStrategy::Newest,
                ] {
                    ui.selectable_value(
                        &mut ctx.form.keep,
                        strategy,
                        keeper_label(lang, strategy),
                    );
                }
            });
    });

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

    ui.horizontal_wrapped(|ui| {
        let can_scan = ctx.selected_playlist_id.is_some() && !ctx.plan_state.is_loading();
        if ui
            .add_enabled(
                can_scan,
                egui::Button::new(txt(
                    lang,
                    "Kopyaları Tara (Önizleme)",
                    "Scan Duplicates (Dry-Run)",
                )),
            )
            .clicked()
            && let Some(pid) = ctx.selected_playlist_id
        {
            if let Some(fp) = &current_fp {
                store_plan_fingerprint(ui.ctx(), FP_SALT, fp.clone());
            }
            ctx.ui_state.reset_for_new_plan();
            *ctx.plan_state = AsyncState::Loading(
                txt(lang, "Kopyalar taranıyor...", "Scanning duplicates...").to_string(),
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
        }

        if let Some(plan) = ctx.plan_state.data()
            && plan.total_removals > 0
        {
            let selected_count = ctx.ui_state.cached_selected_count;
            let can_stage = editable && plan_is_fresh && selected_count > 0;
            let btn_label = match lang {
                ResolvedLang::Tr => format!("{selected_count} Silme İşlemini Sync'e Ekle"),
                ResolvedLang::En => format!("Stage {selected_count} Removal(s) to Sync"),
            };
            if ui
                .add_enabled(can_stage, egui::Button::new(btn_label))
                .clicked()
            {
                let removals = ctx.ui_state.collect_selected_removals(plan);
                let count = removals.len();
                let eid = ctx.sync_queue.push(StagedOp::RemoveTracks {
                    playlist_id: plan.playlist_id.clone(),
                    playlist_title: plan.playlist_title.clone(),
                    tracks: removals,
                });
                let msg = match lang {
                    ResolvedLang::Tr => format!(
                        "'{}' için {count} kopya silme işlemi Sync'e eklendi.",
                        plan.playlist_title
                    ),
                    ResolvedLang::En => format!(
                        "Staged {count} duplicate removals for '{}' in Sync.",
                        plan.playlist_title
                    ),
                };
                *ctx.toast = Some(ToastState::staged(msg, Some(eid)));
            }
            if !plan_is_fresh {
                ui.colored_label(
                    egui::Color32::from_rgb(235, 180, 70),
                    txt(
                        lang,
                        "Parametreler veya taslak değişti — tekrar tara.",
                        "Parameters or draft changed — re-scan to stage.",
                    ),
                );
            } else if !editable {
                ui.colored_label(
                    egui::Color32::from_rgb(235, 100, 100),
                    if manifest_locked {
                        txt(
                            lang,
                            "Liste eksik yüklendi — önce yenile.",
                            "Fetch truncated/degraded — refresh playlist before staging.",
                        )
                    } else {
                        txt(
                            lang,
                            "Salt-okunur / LM listesi — düzenleme kapalı.",
                            "Read-only / LM playlist — staging disabled.",
                        )
                    },
                );
            }
        }
    });

    let (loading, error) = match ctx.plan_state {
        AsyncState::Loading(m) => (Some(m.as_str()), None),
        AsyncState::Failed(e) => (None, Some(e.as_str())),
        _ => (None, None),
    };
    async_banner(ui, loading, error);
    ui.separator();

    let Some(plan) = ctx.plan_state.data() else {
        ui.label(txt(
            lang,
            "YouTube Music'e dokunmadan kopya kümelerini görmek için 'Kopyaları Tara'ya tıkla.",
            "Run Scan Duplicates to preview clusters before touching YouTube Music.",
        ));
        return actions;
    };

    show_filter_and_summary(ui, plan, ctx.ui_state, lang);
    ctx.ui_state.ensure_cache(plan);

    let mut pending_swap: Option<(usize, usize)> = None;
    let mut pending_toggle: Option<(usize, usize, bool)> = None;

    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .column(Column::exact(28.0))
        .column(Column::exact(28.0))
        .column(Column::exact(105.0))
        .column(Column::exact(44.0))
        .column(Column::initial(200.0).clip(true))
        .column(Column::initial(140.0).clip(true))
        .column(Column::initial(130.0).clip(true))
        .column(Column::exact(52.0))
        .column(Column::exact(44.0))
        .column(Column::exact(56.0))
        .column(Column::remainder())
        .header(22.0, |mut header| {
            for h in [
                txt(lang, "Seç", "Use"),
                "",
                txt(lang, "İşlem", "Action"),
                "#",
                txt(lang, "Şarkı", "Title"),
                txt(lang, "Artist", "Artist"),
                txt(lang, "Albüm", "Album"),
                txt(lang, "Süre", "Dur"),
                txt(lang, "Tip", "Type"),
                txt(lang, "Durum", "Avail"),
                txt(lang, "Neden", "Reason"),
            ] {
                header.col(|ui| {
                    ui.strong(h);
                });
            }
        })
        .body(|body| {
            body.rows(24.0, ctx.ui_state.cached_rows.len(), |mut row| {
                let r = &ctx.ui_state.cached_rows[row.index()];
                let keep_color = egui::Color32::from_rgb(90, 200, 120);
                let remove_color = egui::Color32::from_rgb(235, 100, 100);
                let cluster_tag = format!("C{}", r.cluster_idx + 1);

                row.col(|ui| {
                    if !r.is_keeper && r.can_remove {
                        let mut include = !ctx
                            .ui_state
                            .excluded_members
                            .contains(&(r.cluster_idx, r.member_idx));
                        if ui.checkbox(&mut include, "").changed() {
                            pending_toggle = Some((r.cluster_idx, r.member_idx, include));
                        }
                    } else if r.is_keeper {
                        ui.small(&cluster_tag);
                    }
                });
                row.col(|ui| {
                    if icon_button(ui, Icon::Play, 12.0, true, "Audition").clicked() {
                        let track = cluster_member(&plan.clusters[r.cluster_idx], r.member_idx);
                        actions.push(PlayAction::PlayFromList {
                            tracks: vec![track.clone()],
                            start_idx: 0,
                        });
                    }
                });
                row.col(|ui| {
                    if r.is_keeper {
                        ui.colored_label(keep_color, txt(lang, "TUT (KEEP)", "KEEP"));
                    } else {
                        ui.horizontal(|ui| {
                            ui.colored_label(remove_color, txt(lang, "SİL", "DEL"));
                            if ui
                                .small_button(txt(lang, "Tut", "Keep"))
                                .on_hover_text(txt(
                                    lang,
                                    "Bu sürümü KEEP yap, eskisini silinecek listeye al",
                                    "Promote this track to KEEP and demote the current keeper",
                                ))
                                .clicked()
                            {
                                pending_swap = Some((r.cluster_idx, r.member_idx));
                            }
                        });
                    }
                });
                row.col(|ui| {
                    ui.label(&r.pos_label);
                });
                row.col(|ui| {
                    ui.label(&r.title);
                });
                row.col(|ui| {
                    ui.label(&r.artist);
                });
                row.col(|ui| {
                    ui.label(&r.album);
                });
                row.col(|ui| {
                    ui.label(&r.duration);
                });
                row.col(|ui| {
                    ui.label(r.type_label);
                });
                row.col(|ui| {
                    if r.available {
                        ui.colored_label(keep_color, "OK");
                    } else {
                        ui.colored_label(remove_color, "N/A");
                    }
                });
                row.col(|ui| {
                    ui.label(&r.reason);
                });
            });
        });

    if let Some((cidx, midx)) = pending_swap {
        ctx.ui_state.swap_keeper(cidx, midx);
    }
    if let Some((cidx, midx, include)) = pending_toggle {
        ctx.ui_state.toggle_member_excluded(cidx, midx, include);
    }

    actions
}

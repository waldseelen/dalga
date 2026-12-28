//! Split by Genre Studio tool using the shared calm [`tool_frame`].

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use eframe::egui::{self, RichText};
use ytm_core::{Playlist, PlaylistSummary};
use ytm_enrich::GenreSplitPlan;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::state::{
    AsyncState, ConfirmedMutation, GenreSplitForm, GuiTab, PendingMutation, WorkerCmd,
};
use crate::sync_queue::{StagedEntry, SyncQueue};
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

#[path = "genre_split_buckets.rs"]
mod buckets;
use buckets::render_bucket_list;
#[path = "genre_split_ops.rs"]
mod ops;
pub use ops::{build_genre_split_ops, count_genre_split_ops};

const GENRE_FP_SALT: &str = "genre_split_plan_fp";

/// Parameters bundled for `show_genre_split` to keep call sites concise.
pub struct GenreSplitViewCtx<'a> {
    pub playlists: &'a [PlaylistSummary],
    pub selected_playlist_id: Option<&'a str>,
    pub form: &'a mut GenreSplitForm,
    pub plan_state: &'a mut AsyncState<(Playlist, GenreSplitPlan)>,
    pub batch_progress: Option<&'a (usize, usize, String)>,
    pub sync_queue: &'a mut SyncQueue,
    pub pending_modal: &'a mut Option<PendingMutation>,
    pub toast: &'a mut Option<ToastState>,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

pub fn show_genre_split(ui: &mut egui::Ui, ctx: GenreSplitViewCtx<'_>) -> Option<String> {
    let lang = current_lang(ui.ctx());
    let pal = current_palette(ui);

    let GenreSplitViewCtx {
        playlists,
        selected_playlist_id,
        form,
        plan_state,
        batch_progress,
        sync_queue,
        pending_modal,
        toast,
        cmd_tx,
    } = ctx;

    let selected_sum = selected_playlist_id.and_then(|pid| playlists.iter().find(|p| p.id == pid));
    let can_move_source = selected_sum.is_some_and(|p| p.owned && !p.id.eq_ignore_ascii_case("LM"));
    if !can_move_source {
        form.move_mode = false;
    }

    let form_sig = hash_form(&(form.min_tracks, &form.custom_genres_toml));
    let sel_id = selected_playlist_id;
    let current_fp = sel_id.map(|pid| make_fingerprint(pid, sync_queue.revision(), form_sig));
    let plan_is_fresh = current_fp.is_some()
        && load_plan_fingerprint(ui.ctx(), GENRE_FP_SALT) == current_fp
        && plan_state
            .data()
            .is_some_and(|(pl, _)| Some(pl.id.as_str()) == sel_id);

    let (loading, error) = match &*plan_state {
        AsyncState::Loading(m) => (Some(m.as_str()), None),
        AsyncState::Failed(e) => (None, Some(e.as_str())),
        _ => (None, None),
    };
    let source = PlaylistSource {
        id_salt: "genre_split_playlist",
        playlists,
        selected: selected_playlist_id,
    };

    let bucket_summary = plan_state
        .data()
        .map(|(_, plan)| count_genre_split_ops(plan, form));
    let mut stage_clicked = false;
    let mut apply_clicked = false;

    let frame_cfg = ToolFrameConfig {
        id_salt: "tool_genre_split",
        max_width: tokens::CONTENT_MAX_PAGE,
        title: GuiTab::GenreSplit.label(lang),
        summary: txt(
            lang,
            "Şarkıları türlerine göre gruplar ve her tür için ayrı liste hazırlar. Göndermeden önce grupları görürsünüz.",
            "Groups songs by genre and prepares a playlist for each one. You see the groups before anything is sent.",
        ),
        blocked: source.blocked(lang),
        source: Some(source),
        primary_label: txt(lang, "Türleri bul", "Find genres"),
        loading,
        error,
        error_hint: txt(
            lang,
            "Listeyi yenileyip yeniden deneyin.",
            "Refresh the playlist and try again.",
        ),
    };

    let plan_data = plan_state.data();
    let is_loading = plan_state.is_loading();
    let mut min_tracks = form.min_tracks;
    let mut move_mode = form.move_mode;
    let mut include_skipped = form.include_skipped;
    let mut custom_toml = form.custom_genres_toml.clone();

    let out = tool_frame(
        ui,
        &pal,
        lang,
        &frame_cfg,
        |ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(txt(
                        lang,
                        "Bir grupta en az şarkı",
                        "Fewest songs in a group",
                    ))
                    .small(),
                );
                ui.add(egui::DragValue::new(&mut min_tracks).range(1..=100));
            });
            ui.radio_value(&mut move_mode, false, txt(lang, "Kopyala", "Copy"));
            if ui
                .add_enabled(
                    can_move_source,
                    egui::RadioButton::new(move_mode, txt(lang, "Taşı", "Move")),
                )
                .clicked()
            {
                move_mode = true;
            }
        },
        Some(|ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            ui.checkbox(
                &mut include_skipped,
                txt(lang, "Küçük grupları da ekle", "Include small groups"),
            );
            ui.horizontal(|ui| {
                ui.label(RichText::new(txt(lang, "Özel tür dosyası", "Custom genre file")).small());
                ui.add(
                    egui::TextEdit::singleline(&mut custom_toml)
                        .desired_width(180.0)
                        .hint_text("genres.toml"),
                );
            });
        }),
        |ui| {
            if is_loading && let Some((done, total, msg)) = batch_progress {
                let frac = (*done as f32 / (*total).max(1) as f32).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .fill(pal.playing_accent)
                        .text(msg.as_str()),
                );
            }
            let Some((_, plan)) = plan_data else {
                empty_state(
                    ui,
                    &pal,
                    Icon::Sparkles,
                    txt(lang, "Henüz bakılmadı", "Nothing to show yet"),
                    txt(
                        lang,
                        "Listeyi seçip Türleri bul düğmesine basın.",
                        "Choose a playlist and press Find genres.",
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
                        "Liste veya seçenekler değişti. Devam etmek için türleri yeniden bulun.",
                        "The playlist or options changed. Find genres again to continue.",
                    ),
                );
            }
            let (groups, small) = (plan.buckets.len(), plan.skipped_small_buckets);
            ui.label(
                RichText::new(match lang {
                    ResolvedLang::Tr => format!("{groups} tür grubu · {small} küçük grup atlandı"),
                    ResolvedLang::En => {
                        format!("{groups} genre groups · {small} small groups skipped")
                    }
                })
                .small()
                .color(pal.text_subtle),
            );
            egui::ScrollArea::vertical()
                .id_salt("genre_split_buckets_scroll")
                .max_height((ui.available_height() - tokens::PLAYER_CLEARANCE).clamp(160.0, 440.0))
                .show(ui, |ui| {
                    render_bucket_list(ui, lang, &pal, &plan.buckets, plan, form, false);
                    if form.include_skipped && !plan.skipped_buckets.is_empty() {
                        ui.add_space(tokens::SPACE_MD);
                        ui.label(
                            RichText::new(format!(
                                "{} (< {})",
                                txt(lang, "Küçük gruplar", "Small groups"),
                                form.min_tracks
                            ))
                            .small()
                            .color(pal.text_muted),
                        );
                        render_bucket_list(ui, lang, &pal, &plan.skipped_buckets, plan, form, true);
                    }
                });
            player_clearance(ui);
        },
        |ui| {
            if let Some((bc, tc)) = bucket_summary
                && bc > 0
            {
                if buttons::secondary(
                    ui,
                    &pal,
                    None,
                    txt(lang, "Değişikliklere ekle", "Add to changes"),
                    plan_is_fresh,
                )
                .clicked()
                {
                    stage_clicked = true;
                }
                let apply_lbl = match lang {
                    ResolvedLang::Tr => format!("Şimdi uygula ({bc} liste, {tc} şarkı)…"),
                    ResolvedLang::En => format!("Apply now ({bc} playlists, {tc} songs)…"),
                };
                if buttons::quiet(ui, &pal, None, &apply_lbl, plan_is_fresh).clicked() {
                    apply_clicked = true;
                }
            }
        },
    );

    form.min_tracks = min_tracks;
    form.move_mode = move_mode;
    form.include_skipped = include_skipped;
    form.custom_genres_toml = custom_toml;

    if out.primary_clicked
        && let Some(pid) = selected_playlist_id
    {
        form.excluded_buckets.clear();
        form.excluded_video_ids.clear();
        if let Some(fp) = &current_fp {
            store_plan_fingerprint(ui.ctx(), GENRE_FP_SALT, fp.clone());
        }
        *plan_state = AsyncState::Loading(
            txt(
                lang,
                "Şarkıların türleri aranıyor…",
                "Looking up the genre of each song…",
            )
            .to_string(),
        );
        let custom = (!form.custom_genres_toml.trim().is_empty())
            .then(|| PathBuf::from(form.custom_genres_toml.trim()));
        let _ = cmd_tx.send(WorkerCmd::PlanGenreSplit {
            playlist_id: pid.to_string(),
            min_tracks: form.min_tracks,
            custom_genres_path: custom,
        });
    } else if (stage_clicked || apply_clicked)
        && let Some((source_pl, plan)) = plan_state.data()
    {
        let (ops, bucket_cnt, track_cnt) = build_genre_split_ops(source_pl, plan, form);
        if stage_clicked {
            let mut last_id = None;
            for op in ops {
                last_id = Some(sync_queue.push(op));
            }
            *toast = Some(ToastState::staged(
                match lang {
                    ResolvedLang::Tr => {
                        format!("{bucket_cnt} tür grubu Değişiklikler'e eklendi.")
                    }
                    ResolvedLang::En => format!("Added {bucket_cnt} genre group(s) to Changes."),
                },
                last_id,
            ));
        } else {
            let entries: Vec<StagedEntry> = ops
                .into_iter()
                .enumerate()
                .map(|(i, op)| StagedEntry {
                    id: 9_000_000_000 + i as u64,
                    op,
                    selected: true,
                })
                .collect();
            let (title, summary) = match lang {
                ResolvedLang::Tr => (
                    format!("'{}' türlere bölünsün mü?", source_pl.title),
                    format!(
                        "{track_cnt} şarkı {bucket_cnt} listeye {}. Önce yerel yedek alınır.",
                        if form.move_mode {
                            "taşınacak"
                        } else {
                            "kopyalanacak"
                        }
                    ),
                ),
                ResolvedLang::En => (
                    format!("Split '{}' by genre?", source_pl.title),
                    format!(
                        "{track_cnt} song(s) will be {} to {bucket_cnt} playlist(s). A local backup is saved first.",
                        if form.move_mode { "moved" } else { "copied" }
                    ),
                ),
            };
            *pending_modal = Some(PendingMutation {
                title,
                summary,
                action: ConfirmedMutation::ExecuteSync { entries },
            });
        }
    }
    out.picked
}

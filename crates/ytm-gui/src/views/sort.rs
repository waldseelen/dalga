//! Sort Playlist Studio tool using the shared calm [`tool_frame`].

use std::collections::HashMap;
use std::sync::mpsc::Sender;

use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};
use ytm_core::{FetchManifest, Playlist, PlaylistAccess};
use ytm_ops::{SortDirection, SortField, SortKey, SortPlan};

use crate::i18n::txt;
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::state::{AsyncState, SortForm, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::tokens;
use crate::views::buttons;
use crate::views::components::{
    hash_form, load_plan_fingerprint, make_fingerprint, store_plan_fingerprint,
};
use crate::views::tool_frame::{
    ToolFrameConfig, current_lang, current_palette, empty_state, player_clearance, status_notice,
    tool_frame,
};

const FP_SALT: &str = "sort_plan_fp";

const ALL_FIELDS: [SortField; 8] = [
    SortField::Artist,
    SortField::Album,
    SortField::Title,
    SortField::Year,
    SortField::Duration,
    SortField::Genre,
    SortField::Type,
    SortField::Shuffle,
];

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    active_playlist: Option<&Playlist>,
    manifest: Option<&FetchManifest>,
    selected_playlist_id: Option<&str>,
    form: &mut SortForm,
    plan_state: &mut AsyncState<SortPlan>,
    playlist_cache: &HashMap<String, Playlist>,
    sync_queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
    cmd_tx: &Sender<WorkerCmd>,
) {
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
    let target_text = active_playlist.map(|pl| format!("{} ({})", pl.title, pl.tracks.len()));
    let (loading, error) = match &*plan_state {
        AsyncState::Loading(m) => (Some(m.as_str()), None),
        AsyncState::Failed(e) => (None, Some(e.as_str())),
        _ => (None, None),
    };
    let can_plan = selected_playlist_id.is_some() && !plan_state.is_loading();
    let has_moves = plan_state.data().is_some_and(|p| !p.moves.is_empty());
    let mut stage_clicked = false;
    let plan_data = plan_state.data();

    let frame_cfg = ToolFrameConfig {
        id_salt: "tool_sort",
        max_width: tokens::CONTENT_MAX_PAGE,
        title: txt(lang, "Listeyi sırala", "Sort playlist"),
        summary: txt(
            lang,
            "En az taşıma adımıyla yeni şarkı sırasını hesaplar ve değişiklikten önce önizler.",
            "Computes the minimal move sequence for a new order and previews it before changing anything.",
        ),
        target_label: target_text.as_deref(),
        primary_label: txt(lang, "Sırayı önizle", "Preview order"),
        primary_enabled: can_plan,
        loading,
        error,
        error_hint: txt(
            lang,
            "Kenar çubuğundan bir liste seçip yeniden deneyin.",
            "Pick a playlist in the sidebar and try again.",
        ),
    };

    let out = tool_frame(
        ui,
        &pal,
        lang,
        &frame_cfg,
        |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = tokens::SPACE_SM;
                let mut remove_idx = None;
                let mut swap_pair: Option<(usize, usize)> = None;
                let key_count = form.keys.len();
                for (idx, key) in form.keys.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                        ui.label(
                            RichText::new(format!("{}.", idx + 1))
                                .small()
                                .color(pal.text_subtle),
                        );
                        egui::ComboBox::from_id_salt(format!("sort_field_{idx}"))
                            .selected_text(format!("{:?}", key.field))
                            .show_ui(ui, |ui| {
                                for f in ALL_FIELDS {
                                    ui.selectable_value(&mut key.field, f, format!("{f:?}"));
                                }
                            });
                        egui::ComboBox::from_id_salt(format!("sort_dir_{idx}"))
                            .selected_text(format!("{:?}", key.direction))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut key.direction, SortDirection::Asc, "Asc");
                                ui.selectable_value(
                                    &mut key.direction,
                                    SortDirection::Desc,
                                    "Desc",
                                );
                            });
                        if buttons::icon_button(
                            ui,
                            &pal,
                            Icon::ArrowUp,
                            txt(lang, "Önceliği artır", "Move key up"),
                            false,
                            idx > 0,
                        )
                        .clicked()
                        {
                            swap_pair = Some((idx, idx - 1));
                        }
                        if buttons::icon_button(
                            ui,
                            &pal,
                            Icon::ArrowDown,
                            txt(lang, "Önceliği düşür", "Move key down"),
                            false,
                            idx + 1 < key_count,
                        )
                        .clicked()
                        {
                            swap_pair = Some((idx, idx + 1));
                        }
                        if key_count > 1
                            && buttons::icon_button(
                                ui,
                                &pal,
                                Icon::Close,
                                txt(lang, "Anahtarı sil", "Remove key"),
                                false,
                                true,
                            )
                            .clicked()
                        {
                            remove_idx = Some(idx);
                        }
                    });
                }
                if let Some((a, b)) = swap_pair {
                    form.keys.swap(a, b);
                }
                if let Some(i) = remove_idx {
                    form.keys.remove(i);
                }
                if buttons::quiet(
                    ui,
                    &pal,
                    Some(Icon::Plus),
                    txt(lang, "Anahtar ekle", "Add key"),
                    true,
                )
                .clicked()
                {
                    form.keys.push(SortKey {
                        field: SortField::Title,
                        direction: SortDirection::Asc,
                    });
                }
            });
        },
        Some(|ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            ui.checkbox(
                &mut form.artist_spread,
                txt(lang, "Sanatçıları dağıt", "Artist spread"),
            );
            ui.checkbox(
                &mut form.use_seed,
                txt(lang, "Karıştırma tohumu", "Shuffle seed"),
            );
            if form.use_seed {
                ui.add(egui::DragValue::new(&mut form.seed));
            }
        }),
        |ui| {
            let Some(plan) = plan_data else {
                empty_state(
                    ui,
                    &pal,
                    Icon::Sync,
                    txt(lang, "Önizleme hazır değil", "No preview yet"),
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
                        "Kurallar değişti — eklemek için yeniden önizleyin.",
                        "Sort options changed — preview again to add to changes.",
                    ),
                );
            } else if !editable && has_moves {
                status_notice(
                    ui,
                    Icon::Warn,
                    pal.status_err,
                    if manifest_locked {
                        txt(
                            lang,
                            "Liste eksik yüklendi — önce yenileyin.",
                            "Fetch truncated/degraded — refresh playlist first.",
                        )
                    } else {
                        txt(
                            lang,
                            "Salt-okunur veya Beğenilenler listesi — düzenleme kapalı.",
                            "Read-only or Liked Music playlist — editing disabled.",
                        )
                    },
                );
            }
            ui.label(
                RichText::new(format!(
                    "{}: {} · {}: {} · {}: {}",
                    txt(lang, "Toplam", "Total"),
                    plan.target_order.len(),
                    txt(lang, "Sabit", "Anchored"),
                    plan.anchored_count,
                    txt(lang, "Taşıma", "Moves"),
                    plan.moves.len()
                ))
                .small()
                .color(pal.text_subtle),
            );
            let table_h = (ui.available_height() - tokens::PLAYER_CLEARANCE).clamp(160.0, 420.0);
            ui.allocate_ui(egui::vec2(ui.available_width(), table_h), |ui| {
                TableBuilder::new(ui)
                    .id_salt("sort_v2_table")
                    .resizable(true)
                    .column(Column::exact(52.0))
                    .column(Column::exact(52.0))
                    .column(Column::initial(180.0).clip(true))
                    .column(Column::remainder().clip(true))
                    .header(24.0, |mut h| {
                        for label in [
                            txt(lang, "Yeni", "New #"),
                            txt(lang, "Eski", "Old #"),
                            txt(lang, "Sanatçı", "Artist"),
                            txt(lang, "Şarkı", "Title"),
                        ] {
                            h.col(|ui| {
                                ui.label(RichText::new(label).small().color(pal.text_subtle));
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(24.0, plan.target_order.len(), |mut row| {
                            let idx = row.index();
                            let t = &plan.target_order[idx];
                            row.col(|ui| {
                                ui.label(
                                    RichText::new((idx + 1).to_string())
                                        .small()
                                        .color(pal.text_subtle),
                                );
                            });
                            row.col(|ui| {
                                ui.label(
                                    RichText::new((t.position + 1).to_string())
                                        .small()
                                        .color(pal.text_subtle),
                                );
                            });
                            row.col(|ui| {
                                ui.label(
                                    RichText::new(t.primary_artist_name().unwrap_or("-"))
                                        .small()
                                        .color(pal.text_muted),
                                );
                            });
                            row.col(|ui| {
                                ui.label(RichText::new(&t.title).color(pal.text_primary));
                            });
                        });
                    });
            });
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
            txt(
                lang,
                "En kısa taşıma sırası hesaplanıyor…",
                "Computing minimal moves…",
            )
            .to_string(),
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
                    format!(
                        "Staged {n} move(s) for '{}' in Changes.",
                        plan.playlist_title
                    ),
                    sync_queue.last_entry_id(),
                ));
            }
            Err(e) => *toast = Some(ToastState::info(false, e)),
        }
    }
}

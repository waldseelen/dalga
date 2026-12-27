//! Smart Route Studio tool using the shared calm [`tool_frame`].

use std::collections::HashMap;
use std::sync::mpsc::Sender;

use eframe::egui::{self, RichText};
use ytm_core::{FetchManifest, Playlist, PlaylistAccess};
use ytm_ops::TitleMatchMode;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::interaction::search_box_with_clear;
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::state::{AsyncState, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::tokens;
use crate::views::smart_route_bulk::{
    BulkTargetBucket, show_bulk_route_card, stage_bulk_transfers,
};
use crate::views::smart_route_drawer::{PendingTransfer, show_right_drawer, stage_transfer};
use crate::views::smart_route_state::{SmartRouteFilter, SmartRouteViewMode, SmartRouteViewState};
use crate::views::smart_route_table::show_left_table;
use crate::views::tool_frame::{
    ToolFrameConfig, current_palette, empty_state, player_clearance, tool_frame,
};

pub struct SmartRouteViewCtx<'a> {
    pub lang: ResolvedLang,
    pub active_playlist: Option<&'a Playlist>,
    pub manifest: Option<&'a FetchManifest>,
    pub playlist_cache: &'a HashMap<String, Playlist>,
    pub state: &'a mut SmartRouteViewState,
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

pub fn show(ui: &mut egui::Ui, ctx: SmartRouteViewCtx<'_>) -> Vec<PlayAction> {
    let mut actions = Vec::new();
    let lang = ctx.lang;
    let pal = current_palette(ui);

    let manifest_locked = ctx
        .manifest
        .is_some_and(|m| m.completeness.is_mutation_locked());
    let source_editable = ctx
        .active_playlist
        .is_some_and(|p| p.access() == PlaylistAccess::EditableOwned)
        && !manifest_locked;

    let target_label = ctx
        .active_playlist
        .map(|pl| format!("{} ({})", pl.title, pl.tracks.len()));
    let (loading_owned, error_owned) = match &ctx.state.plan_state {
        AsyncState::Loading(m) => (Some(m.clone()), None),
        AsyncState::Failed(e) => (None, Some(e.clone())),
        _ => (None, None),
    };
    let can_scan = ctx.active_playlist.is_some()
        && !ctx.state.plan_state.is_loading()
        && (ctx.state.match_artist || ctx.state.match_album || ctx.state.match_title);
    let has_plan = ctx.state.plan_state.data().is_some();

    let mut min_matches = ctx.state.min_matches;
    let cur_min_matches = ctx.state.min_matches;
    let mut picked_preset: Option<usize> = None;
    let mut match_artist = ctx.state.match_artist;
    let mut match_album = ctx.state.match_album;
    let mut match_title = ctx.state.match_title;
    let show_title_mode = ctx.state.match_title;
    let mut title_mode = ctx.state.title_mode;
    let mut pending_transfer: Option<PendingTransfer> = None;
    let mut pending_bulk: Option<(Vec<BulkTargetBucket>, ytm_ops::RouteActionKind)> = None;

    let frame_cfg = ToolFrameConfig {
        id_salt: "tool_smart_route",
        max_width: if has_plan {
            tokens::CONTENT_MAX_WIDE
        } else {
            tokens::CONTENT_MAX_PAGE
        },
        title: txt(lang, "Akıllı yönlendirme", "Smart route"),
        summary: txt(
            lang,
            "Kaynak listedeki şarkıları yerel önbellekteki diğer listelerle eşleştirip yönlendirme önerir (ağ isteği yok).",
            "Matches tracks against your cached playlists locally and suggests where each track belongs (zero network calls).",
        ),
        target_label: target_label.as_deref(),
        primary_label: txt(lang, "Kütüphaneyi tara", "Scan library"),
        primary_enabled: can_scan,
        loading: loading_owned.as_deref(),
        error: error_owned.as_deref(),
        error_hint: txt(
            lang,
            "Kenar çubuğundan bir liste seçip yeniden tarayın.",
            "Pick a source playlist in the sidebar and scan again.",
        ),
    };
    let state = &mut *ctx.state;
    let out = tool_frame(
        ui,
        &pal,
        lang,
        &frame_cfg,
        |ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            ui.horizontal(|ui| {
                ui.label(RichText::new(txt(lang, "En az eşleşme:", "Min hits:")).small());
                ui.add(egui::DragValue::new(&mut min_matches).range(1..=50));
            });
            ui.checkbox(&mut match_artist, txt(lang, "Sanatçı", "Artist"));
            ui.checkbox(&mut match_album, txt(lang, "Albüm", "Album"));
            ui.checkbox(&mut match_title, txt(lang, "Başlık", "Title"));
        },
        Some(|ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            for preset in [1usize, 2, 3] {
                if ui
                    .selectable_label(cur_min_matches == preset, format!(">={preset}"))
                    .clicked()
                {
                    picked_preset = Some(preset);
                }
            }
            if show_title_mode {
                egui::ComboBox::from_id_salt("sr_title_mode")
                    .selected_text(match title_mode {
                        TitleMatchMode::ExactNormalized => {
                            txt(lang, "Birebir / varyant", "Exact / variant")
                        }
                        TitleMatchMode::LooseFuzzy => txt(lang, "Benzer (fuzzy)", "Loose fuzzy"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut title_mode,
                            TitleMatchMode::ExactNormalized,
                            txt(lang, "Birebir / varyant", "Exact / variant"),
                        );
                        ui.selectable_value(
                            &mut title_mode,
                            TitleMatchMode::LooseFuzzy,
                            txt(lang, "Benzer (fuzzy)", "Loose fuzzy"),
                        );
                    });
            }
        }),
        |ui| {
            if state.plan_state.data().is_none() {
                empty_state(
                    ui,
                    &pal,
                    Icon::GitCompare,
                    txt(lang, "Yerel tarama yapılmadı", "No scan yet"),
                    txt(
                        lang,
                        "Eşleşen hedef listeleri görmek için Kütüphaneyi tara düğmesine basın.",
                        "Press Scan library to discover matching playlists locally.",
                    ),
                );
                player_clearance(ui);
                return;
            }
            state.ensure_filtered_indices();
            show_filter_bar(ui, state, lang, &pal);
            ui.add_space(tokens::SPACE_SM);

            let avail_w = ui.available_width();
            let wide = avail_w >= 680.0;
            let body_h = (ui.available_height() - tokens::PLAYER_CLEARANCE).clamp(220.0, 520.0);
            if wide {
                let drawer_w = (avail_w * 0.34).clamp(240.0, 340.0);
                let table_w = (avail_w - drawer_w - tokens::SPACE_LG).max(260.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_LG;
                    ui.allocate_ui_with_layout(
                        egui::vec2(table_w, body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            show_left_table(
                                ui,
                                state,
                                source_editable,
                                lang,
                                &mut actions,
                                &mut pending_transfer,
                            );
                        },
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(drawer_w, body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("sr_drawer_scroll")
                                .show(ui, |ui| {
                                    show_bulk_route_card(
                                        ui,
                                        state,
                                        source_editable,
                                        lang,
                                        &mut pending_bulk,
                                    );
                                    show_right_drawer(
                                        ui,
                                        state,
                                        source_editable,
                                        manifest_locked,
                                        lang,
                                        &mut pending_transfer,
                                    );
                                });
                        },
                    );
                });
            } else {
                show_bulk_route_card(ui, state, source_editable, lang, &mut pending_bulk);
                ui.allocate_ui(egui::vec2(avail_w, 220.0), |ui| {
                    show_left_table(
                        ui,
                        state,
                        source_editable,
                        lang,
                        &mut actions,
                        &mut pending_transfer,
                    );
                });
                ui.separator();
                show_right_drawer(
                    ui,
                    state,
                    source_editable,
                    manifest_locked,
                    lang,
                    &mut pending_transfer,
                );
            }
            player_clearance(ui);
        },
        |_ui| {},
    );

    ctx.state.min_matches = picked_preset.unwrap_or(min_matches);
    ctx.state.match_artist = match_artist;
    ctx.state.match_album = match_album;
    ctx.state.match_title = match_title;
    ctx.state.title_mode = title_mode;

    if out.primary_clicked
        && let Some(pl) = ctx.active_playlist
    {
        ctx.state.plan_state = AsyncState::Loading(
            txt(
                lang,
                "Yerel kütüphane taranıyor…",
                "Scanning local library…",
            )
            .to_string(),
        );
        let _ = ctx.cmd_tx.send(WorkerCmd::PlanSmartRoute {
            source: pl.clone(),
            config: ctx.state.to_config(),
        });
    }
    if let Some((buckets, action)) = pending_bulk {
        stage_bulk_transfers(
            ctx.state.plan_state.data(),
            ctx.playlist_cache,
            buckets,
            action,
            ctx.sync_queue,
            ctx.toast,
            lang,
        );
        ctx.state.checked_source_indices.clear();
    }
    if let Some(req) = pending_transfer {
        stage_transfer(
            ctx.state.plan_state.data(),
            ctx.playlist_cache,
            req,
            ctx.sync_queue,
            ctx.toast,
            lang,
        );
    }
    actions
}

fn show_filter_bar(
    ui: &mut egui::Ui,
    state: &mut SmartRouteViewState,
    lang: ResolvedLang,
    pal: &crate::theme::Palette,
) {
    let summary = state.plan_state.data().map(|p| {
        (
            p.target_playlists_scanned,
            p.matched_track_count,
            p.multi_target_track_count,
            p.already_in_target_track_count,
            p.tracks.len(),
        )
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        search_box_with_clear(
            ui,
            "smart_route_search",
            &mut state.search_query,
            txt(lang, "Ara...", "Search..."),
            180.0,
            false,
        );
        for (flt, label) in [
            (SmartRouteFilter::Matched, txt(lang, "Eşleşen", "Matched")),
            (SmartRouteFilter::All, txt(lang, "Tümü", "All")),
            (
                SmartRouteFilter::MultiTarget,
                txt(lang, "Çoklu", "Multi-target"),
            ),
            (
                SmartRouteFilter::AlreadyInTarget,
                txt(lang, "Hedefte var", "In target"),
            ),
            (
                SmartRouteFilter::Unmatched,
                txt(lang, "Eşleşmeyen", "Unmatched"),
            ),
        ] {
            if ui.selectable_label(state.filter == flt, label).clicked() {
                state.filter = flt;
            }
        }
        for (mode, label) in [
            (SmartRouteViewMode::Tracks, txt(lang, "Şarkılar", "Tracks")),
            (
                SmartRouteViewMode::GroupArtist,
                txt(lang, "Sanatçı", "By artist"),
            ),
            (
                SmartRouteViewMode::GroupAlbum,
                txt(lang, "Albüm", "By album"),
            ),
        ] {
            if ui
                .selectable_label(state.view_mode == mode, label)
                .clicked()
            {
                state.view_mode = mode;
            }
        }
    });
    if let Some((scanned, matched, multi, already, total)) = summary {
        ui.label(
            RichText::new(format!(
                "{}: {scanned} · {}: {matched}/{total} · {}: {multi} · {}: {already}",
                txt(lang, "Taranan", "Scanned"),
                txt(lang, "Eşleşen", "Matched"),
                txt(lang, "Çoklu", "Multi"),
                txt(lang, "Hedefte", "In target")
            ))
            .small()
            .color(pal.text_subtle),
        );
    }
}

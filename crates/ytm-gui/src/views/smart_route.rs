use std::collections::HashMap;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{FetchManifest, Playlist, PlaylistAccess};
use ytm_ops::TitleMatchMode;

use crate::i18n::ResolvedLang;
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::state::{AsyncState, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::views::async_banner;
use crate::views::smart_route_bulk::{
    BulkTargetBucket, show_bulk_route_card, stage_bulk_transfers,
};
use crate::views::smart_route_drawer::{PendingTransfer, show_right_drawer, stage_transfer};
use crate::views::smart_route_state::{SmartRouteFilter, SmartRouteViewMode, SmartRouteViewState};
use crate::views::smart_route_table::show_left_table;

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

fn txt(lang: ResolvedLang, tr_s: &'static str, en_s: &'static str) -> &'static str {
    match lang {
        ResolvedLang::Tr => tr_s,
        ResolvedLang::En => en_s,
    }
}

pub fn show(ui: &mut egui::Ui, ctx: SmartRouteViewCtx<'_>) -> Vec<PlayAction> {
    let mut actions = Vec::new();
    let lang = ctx.lang;
    let manifest_locked = ctx
        .manifest
        .is_some_and(|m| m.completeness.is_mutation_locked());
    let source_editable = ctx
        .active_playlist
        .is_some_and(|p| p.access() == PlaylistAccess::EditableOwned)
        && !manifest_locked;

    show_top_controls(ui, &ctx.active_playlist, ctx.state, ctx.cmd_tx, lang);

    let (loading, error) = match &ctx.state.plan_state {
        AsyncState::Loading(m) => (Some(m.as_str()), None),
        AsyncState::Failed(e) => (None, Some(e.as_str())),
        _ => (None, None),
    };
    async_banner(ui, loading, error);
    ui.separator();

    if ctx.state.plan_state.data().is_none() {
        ui.label(txt(
            lang,
            "Kütüphanedeki diğer listelerle Artist / Albüm / Başlık eşleşmelerini bulmak için 'Kütüphaneyi Tara'ya tıkla (tamamen yerel, ağ isteği yok).",
            "Click 'Scan Library (Local)' to match Artist / Album / Title against all cached playlists (zero network calls).",
        ));
        return actions;
    }

    ctx.state.ensure_filtered_indices();
    show_filter_bar(ui, ctx.state, lang);
    ui.separator();

    let mut pending_transfer: Option<PendingTransfer> = None;
    let mut pending_bulk: Option<(Vec<BulkTargetBucket>, ytm_ops::RouteActionKind)> = None;

    egui::SidePanel::right("smart_route_inspector_panel")
        .resizable(true)
        .default_width(340.0)
        .min_width(260.0)
        .show_inside(ui, |ui| {
            show_bulk_route_card(ui, ctx.state, source_editable, lang, &mut pending_bulk);
            show_right_drawer(
                ui,
                ctx.state,
                source_editable,
                manifest_locked,
                lang,
                &mut pending_transfer,
            );
        });

    egui::CentralPanel::default().show_inside(ui, |ui| {
        show_left_table(
            ui,
            ctx.state,
            source_editable,
            lang,
            &mut actions,
            &mut pending_transfer,
        );
    });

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

fn show_top_controls(
    ui: &mut egui::Ui,
    active_playlist: &Option<&Playlist>,
    state: &mut SmartRouteViewState,
    cmd_tx: &Sender<WorkerCmd>,
    lang: ResolvedLang,
) {
    ui.horizontal_wrapped(|ui| {
        if let Some(pl) = active_playlist {
            ui.strong(format!("{} ({})", pl.title, pl.tracks.len()));
        } else {
            ui.colored_label(
                egui::Color32::from_rgb(235, 180, 70),
                txt(
                    lang,
                    "Kaynak liste seçilmedi",
                    "No source playlist selected",
                ),
            );
        }
        ui.separator();

        ui.label(txt(lang, "Eşik:", "Min hits:"));
        for preset in [1usize, 2, 3] {
            if ui
                .selectable_label(state.min_matches == preset, format!(">={preset}"))
                .clicked()
            {
                state.min_matches = preset;
            }
        }
        ui.add(egui::DragValue::new(&mut state.min_matches).range(1..=50))
            .on_hover_text(txt(
                lang,
                "Hedef listede en az kaç eşleşen şarkı bulunmalı",
                "Minimum matched tracks in a target playlist before suggesting it",
            ));

        ui.separator();
        ui.checkbox(&mut state.match_artist, txt(lang, "Artist", "Artist"));
        ui.checkbox(&mut state.match_album, txt(lang, "Albüm", "Album"));
        ui.checkbox(&mut state.match_title, txt(lang, "Başlık", "Title"));

        if state.match_title {
            egui::ComboBox::from_id_salt("sr_title_mode")
                .selected_text(match state.title_mode {
                    TitleMatchMode::ExactNormalized => {
                        txt(lang, "Başlık: Birebir/Varyant", "Title: Exact/Variant")
                    }
                    TitleMatchMode::LooseFuzzy => {
                        txt(lang, "Başlık: Benzer (Fuzzy)", "Title: Loose Fuzzy")
                    }
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut state.title_mode,
                        TitleMatchMode::ExactNormalized,
                        txt(lang, "Birebir / Varyant", "Exact / Variant"),
                    );
                    ui.selectable_value(
                        &mut state.title_mode,
                        TitleMatchMode::LooseFuzzy,
                        txt(lang, "Benzer / Ortak Kelime", "Loose / Fuzzy"),
                    );
                });
        }

        let can_scan = active_playlist.is_some()
            && !state.plan_state.is_loading()
            && (state.match_artist || state.match_album || state.match_title);
        if ui
            .add_enabled(
                can_scan,
                egui::Button::new(txt(
                    lang,
                    "Kütüphaneyi Tara (Yerel)",
                    "Scan Library (Local)",
                )),
            )
            .clicked()
            && let Some(pl) = active_playlist
        {
            state.plan_state = AsyncState::Loading(
                txt(
                    lang,
                    "Yerel kütüphane taranıyor...",
                    "Scanning local library...",
                )
                .to_string(),
            );
            let _ = cmd_tx.send(WorkerCmd::PlanSmartRoute {
                source: (*pl).clone(),
                config: state.to_config(),
            });
        }
    });
}

fn show_filter_bar(ui: &mut egui::Ui, state: &mut SmartRouteViewState, lang: ResolvedLang) {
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
        ui.add(
            egui::TextEdit::singleline(&mut state.search_query)
                .desired_width(190.0)
                .hint_text(txt(
                    lang,
                    "Ara (ör. Daft Punk)...",
                    "Search (e.g. Daft Punk)...",
                )),
        );
        if !state.search_query.is_empty() && ui.small_button("x").clicked() {
            state.search_query.clear();
        }
        ui.separator();

        for (flt, label) in [
            (
                SmartRouteFilter::Matched,
                txt(lang, "Eşleşenler", "Matched"),
            ),
            (SmartRouteFilter::All, txt(lang, "Tümü", "All")),
            (
                SmartRouteFilter::MultiTarget,
                txt(lang, "Çoklu Hedef", "Multi-Target"),
            ),
            (
                SmartRouteFilter::AlreadyInTarget,
                txt(lang, "Hedefte Var", "In Target"),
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
        ui.separator();

        for (mode, label) in [
            (
                SmartRouteViewMode::Tracks,
                txt(lang, "Şarkı Listesi", "Tracks"),
            ),
            (
                SmartRouteViewMode::GroupArtist,
                txt(lang, "Artist Grubu", "By Artist"),
            ),
            (
                SmartRouteViewMode::GroupAlbum,
                txt(lang, "Albüm Grubu", "By Album"),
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
        ui.small(match lang {
            ResolvedLang::Tr => format!(
                "Taranan hedef liste: {scanned} | Eşleşen: {matched}/{total} | Çoklu aday: {multi} | Hedefte zaten var: {already}"
            ),
            ResolvedLang::En => format!(
                "Target playlists scanned: {scanned} | Matched: {matched}/{total} | Multi-target: {multi} | Already in target: {already}"
            ),
        });
    }
}

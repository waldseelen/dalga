//! Smart Route Studio tool using the shared calm [`tool_frame`].

use std::collections::HashMap;
use std::sync::mpsc::Sender;

use eframe::egui::{self, RichText};
use ytm_core::{FetchManifest, Playlist, PlaylistAccess, PlaylistSummary};
use ytm_ops::TitleMatchMode;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::interaction::search_box_with_clear;
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::state::{AsyncState, GuiTab, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::tokens;
use crate::views::playlist_picker::PlaylistSource;
use crate::views::smart_route_bulk::show_bulk_route_card;
use crate::views::smart_route_drawer::{PendingRoute, show_right_drawer};
use crate::views::smart_route_stage::stage_routes;
use crate::views::smart_route_state::{SmartRouteFilter, SmartRouteViewMode, SmartRouteViewState};
use crate::views::smart_route_table::show_left_table;
use crate::views::tool_frame::{
    ToolFrameConfig, current_palette, empty_state, player_clearance, tool_frame,
};

pub struct SmartRouteViewCtx<'a> {
    pub lang: ResolvedLang,
    pub active_playlist: Option<&'a Playlist>,
    pub manifest: Option<&'a FetchManifest>,
    pub playlists: &'a [PlaylistSummary],
    pub selected_playlist_id: Option<&'a str>,
    pub playlist_cache: &'a HashMap<String, Playlist>,
    pub state: &'a mut SmartRouteViewState,
    pub sync_queue: &'a mut SyncQueue,
    pub toast: &'a mut Option<ToastState>,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

pub fn show(ui: &mut egui::Ui, ctx: SmartRouteViewCtx<'_>) -> (Vec<PlayAction>, Option<String>) {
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

    let (loading_owned, error_owned) = match &ctx.state.plan_state {
        AsyncState::Loading(m) => (Some(m.clone()), None),
        AsyncState::Failed(e) => (None, Some(e.clone())),
        _ => (None, None),
    };
    let source = PlaylistSource {
        id_salt: "smart_route_playlist",
        playlists: ctx.playlists,
        selected: ctx.selected_playlist_id,
    };
    let blocked = source.blocked(lang).or_else(|| {
        if ctx.active_playlist.is_none() {
            Some(txt(
                lang,
                "Listenin şarkıları henüz yüklenmedi.",
                "The songs of this playlist have not loaded yet.",
            ))
        } else if !(ctx.state.match_artist || ctx.state.match_album || ctx.state.match_title) {
            Some(txt(
                lang,
                "Sanatçı, albüm veya şarkı adından en az birini seçin.",
                "Choose at least one of artist, album or title.",
            ))
        } else {
            None
        }
    });
    let has_plan = ctx.state.plan_state.data().is_some();

    let mut min_matches = ctx.state.min_matches;
    let mut match_artist = ctx.state.match_artist;
    let mut match_album = ctx.state.match_album;
    let mut match_title = ctx.state.match_title;
    let show_title_mode = ctx.state.match_title;
    let mut title_mode = ctx.state.title_mode;
    let mut pending_route: Option<PendingRoute> = None;
    let mut pending_bulk: Option<PendingRoute> = None;

    let frame_cfg = ToolFrameConfig {
        id_salt: "tool_smart_route",
        max_width: if has_plan {
            tokens::CONTENT_MAX_WIDE
        } else {
            tokens::CONTENT_MAX_PAGE
        },
        title: GuiTab::SmartRoute.label(lang),
        summary: txt(
            lang,
            "Bir listedeki şarkıların diğer listelerinizden hangisine uyduğunu bulur. Uygun listeye taşıyabilir veya kopyalayabilirsiniz.",
            "Finds which of your other playlists each song fits. You can then move or copy it there.",
        ),
        blocked,
        source: Some(source),
        primary_label: txt(lang, "Uygun listeleri bul", "Find playlists"),
        loading: loading_owned.as_deref(),
        error: error_owned.as_deref(),
        error_hint: txt(
            lang,
            "Listeyi yenileyip yeniden deneyin.",
            "Refresh the playlist and try again.",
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
                ui.label(
                    RichText::new(txt(lang, "En az benzer şarkı", "Fewest similar songs")).small(),
                );
                ui.add(egui::DragValue::new(&mut min_matches).range(1..=50));
            });
            ui.checkbox(&mut match_artist, txt(lang, "Sanatçı", "Artist"));
            ui.checkbox(&mut match_album, txt(lang, "Albüm", "Album"));
            ui.checkbox(&mut match_title, txt(lang, "Şarkı adı", "Title"));
        },
        show_title_mode.then_some(|ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_GROUPS;
            ui.label(
                RichText::new(txt(lang, "Şarkı adı nasıl eşleşsin", "How titles match")).small(),
            );
            egui::ComboBox::from_id_salt("sr_title_mode")
                .selected_text(match title_mode {
                    TitleMatchMode::ExactNormalized => txt(lang, "Aynı ad", "Same title"),
                    TitleMatchMode::LooseFuzzy => txt(lang, "Benzer ad", "Similar title"),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut title_mode,
                        TitleMatchMode::ExactNormalized,
                        txt(lang, "Aynı ad", "Same title"),
                    );
                    ui.selectable_value(
                        &mut title_mode,
                        TitleMatchMode::LooseFuzzy,
                        txt(lang, "Benzer ad", "Similar title"),
                    );
                });
        }),
        |ui| {
            if state.plan_state.data().is_none() {
                empty_state(
                    ui,
                    &pal,
                    Icon::GitCompare,
                    txt(lang, "Henüz tarama yapılmadı", "No scan yet"),
                    txt(
                        lang,
                        "Listeyi seçip Uygun listeleri bul düğmesine basın. Yalnızca Dalga'nın daha önce yüklediği listelere bakılır.",
                        "Choose a playlist and press Find playlists. Only playlists Dalga has already loaded are checked.",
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
                                &mut pending_route,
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
                                        &mut pending_route,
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
                        &mut pending_route,
                    );
                });
                ui.separator();
                show_right_drawer(
                    ui,
                    state,
                    source_editable,
                    manifest_locked,
                    lang,
                    &mut pending_route,
                );
            }
            player_clearance(ui);
        },
        |_ui| {},
    );

    ctx.state.min_matches = min_matches;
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
                "Uygun listeler aranıyor…",
                "Looking for playlists that fit…",
            )
            .to_string(),
        );
        let _ = ctx.cmd_tx.send(WorkerCmd::PlanSmartRoute {
            playlist_id: ctx.selected_playlist_id.unwrap_or(&pl.id).to_string(),
            source: pl.clone(),
            config: ctx.state.to_config(),
        });
    }
    let bulk = pending_bulk.is_some();
    if let Some((requests, action)) = pending_bulk.or(pending_route) {
        stage_routes(
            ctx.state.plan_state.data(),
            ctx.playlist_cache,
            &requests,
            action,
            ctx.sync_queue,
            ctx.toast,
            lang,
        );
        if bulk {
            ctx.state.checked_source_indices.clear();
        }
    }
    (actions, out.picked)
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
            p.tracks.len(),
        )
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        search_box_with_clear(
            ui,
            "smart_route_search",
            &mut state.search_query,
            txt(lang, "Ara…", "Search…"),
            180.0,
            false,
        );
        for (flt, label) in [
            (SmartRouteFilter::Matched, txt(lang, "Eşleşen", "Matched")),
            (SmartRouteFilter::All, txt(lang, "Tümü", "All")),
            (
                SmartRouteFilter::MultiTarget,
                txt(lang, "Birden çok öneri", "Several suggestions"),
            ),
            (
                SmartRouteFilter::AlreadyInTarget,
                txt(lang, "Zaten orada", "Already there"),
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
            (SmartRouteViewMode::Tracks, txt(lang, "Şarkılar", "Tracks")),
            (
                SmartRouteViewMode::GroupArtist,
                txt(lang, "Sanatçıya göre", "By artist"),
            ),
            (
                SmartRouteViewMode::GroupAlbum,
                txt(lang, "Albüme göre", "By album"),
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
    if let Some((scanned, matched, total)) = summary {
        ui.label(
            RichText::new(match lang {
                ResolvedLang::Tr => {
                    format!(
                        "{scanned} listeye bakıldı · {total} şarkıdan {matched} için yer bulundu"
                    )
                }
                ResolvedLang::En => {
                    format!(
                        "{scanned} playlists checked · a place found for {matched} of {total} songs"
                    )
                }
            })
            .small()
            .color(pal.text_subtle),
        );
    }
}

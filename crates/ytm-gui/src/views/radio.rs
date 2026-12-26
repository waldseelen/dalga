use std::path::PathBuf;

use eframe::egui::{self, Color32, RichText};
use egui_extras::{Size, StripBuilder};
use ytm_core::RadioStation;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::playback_ops::start_playing_item;
use crate::radio_state::{RadioSubView, filter_stations_local, station_to_playable};
use crate::state::{AsyncState, WorkerCmd};
use crate::views::radio_explore::{show_detail_strip, show_explore_view};
use crate::views::radio_list::{RadioListAction, show_station_rows};

#[path = "radio_filters.rs"]
mod radio_filters;
#[path = "radio_rail.rs"]
mod radio_rail;

fn loading_stations(lang: ResolvedLang, country: &str) -> String {
    match lang {
        ResolvedLang::Tr => format!("{country} istasyonları yükleniyor..."),
        ResolvedLang::En => format!("Loading {country} stations..."),
    }
}

/// Render the Radio workspace (Tasks 27.3–27.6).
///
/// Issues zero network requests at startup; only triggers initial cache/fetch on first open (R7).
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    if !app.radio.opened_once {
        app.radio.opened_once = true;
        app.radio.selected_country = app.gui_config.radio_country.clone();
        app.radio.country_stations =
            AsyncState::Loading(loading_stations(lang, &app.radio.selected_country));
        let req_id = app.radio.allocate_req_id();
        app.radio.active_country_req_id = req_id;
        let _ = app.cmd_tx.send(WorkerCmd::RadioOpenTab {
            req_id,
            country_code: app.radio.selected_country.clone(),
        });
        // Reopened on Explore: its tags are otherwise loaded by the tab click.
        if app.radio.sub_view == RadioSubView::Explore {
            app.radio.top_tags = AsyncState::Loading("Loading top tags...".to_string());
            let _ = app.cmd_tx.send(WorkerCmd::RadioLoadTopTags);
        }
    }

    show_header(ui, lang, app);
    ui.separator();

    let player_snap = app.player.snapshot();
    let narrow = ui.available_width() < 700.0;
    let mut picked_country: Option<String> = None;
    let mut picked_tag: Option<String> = None;
    if narrow {
        radio_rail::show_top_flag_strip(ui, app, &mut picked_country);
        show_main(ui, lang, app, &player_snap);
    } else {
        StripBuilder::new(ui)
            .size(Size::exact(176.0))
            .size(Size::remainder())
            .horizontal(|mut strip| {
                strip.cell(|ui| {
                    radio_rail::show_rail(ui, lang, app, &mut picked_country, &mut picked_tag);
                });
                strip.cell(|ui| show_main(ui, lang, app, &player_snap));
            });
    }

    if let Some(code) = picked_country {
        app.radio.sub_view = RadioSubView::Country;
        select_country(app, &code, false);
    }
    if let Some(tag) = picked_tag {
        app.radio.tag_filter = Some(tag);
        app.radio.sub_view = RadioSubView::Country;
    }
}

/// Right pane: per-sub-view filter/search bar, virtualized station list, and bottom detail strip.
fn show_main(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
    player_snap: &crate::player::PlayerSnapshot,
) {
    // Reserve the detail strip's height so the virtualized list never pushes it off-screen.
    let detail_h = if app.radio.selected_station.is_some() {
        44.0
    } else {
        0.0
    };
    let content_h = (ui.available_height() - detail_h).max(120.0);
    let list_action = ui
        .allocate_ui_with_layout(
            egui::vec2(ui.available_width(), content_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| match app.radio.sub_view {
                RadioSubView::Explore => {
                    show_explore_view(ui, app, select_country);
                    None
                }
                RadioSubView::Country => {
                    radio_filters::show_country_filter_bar(ui, lang, app);
                    match &app.radio.country_stations {
                        AsyncState::Idle => None,
                        AsyncState::Loading(msg) => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(msg);
                            });
                            None
                        }
                        AsyncState::Failed(err) => {
                            ui.colored_label(Color32::from_rgb(239, 68, 68), err);
                            None
                        }
                        AsyncState::Ready(stations) => {
                            let stations = std::sync::Arc::clone(stations);
                            let filtered = filter_stations_local(
                                &stations,
                                &app.radio.local_filter,
                                app.radio.tag_filter.as_deref(),
                            );
                            show_station_rows(
                                ui,
                                lang,
                                &filtered,
                                &app.radio,
                                player_snap,
                                &mut app.artwork,
                                &app.cmd_tx,
                            )
                        }
                    }
                }
                RadioSubView::Favorites => {
                    let filtered =
                        filter_stations_local(&app.radio.favorites, &app.radio.local_filter, None);
                    show_station_rows(
                        ui,
                        lang,
                        &filtered,
                        &app.radio,
                        player_snap,
                        &mut app.artwork,
                        &app.cmd_tx,
                    )
                }
                RadioSubView::Recent => {
                    let filtered =
                        filter_stations_local(&app.radio.recent, &app.radio.local_filter, None);
                    show_station_rows(
                        ui,
                        lang,
                        &filtered,
                        &app.radio,
                        player_snap,
                        &mut app.artwork,
                        &app.cmd_tx,
                    )
                }
                RadioSubView::Search => {
                    radio_filters::show_global_search_bar(ui, lang, app);
                    match &app.radio.global_results {
                        AsyncState::Idle => {
                            ui.label(
                                RichText::new(tr(lang, Key::RadioGlobalSearchHint))
                                    .color(ui.visuals().weak_text_color()),
                            );
                            None
                        }
                        AsyncState::Loading(msg) => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(msg);
                            });
                            None
                        }
                        AsyncState::Failed(err) => {
                            ui.colored_label(Color32::from_rgb(239, 68, 68), err);
                            None
                        }
                        AsyncState::Ready(stations) => {
                            let stations = std::sync::Arc::clone(stations);
                            let refs: Vec<&RadioStation> = stations.iter().collect();
                            show_station_rows(
                                ui,
                                lang,
                                &refs,
                                &app.radio,
                                player_snap,
                                &mut app.artwork,
                                &app.cmd_tx,
                            )
                        }
                    }
                }
            },
        )
        .inner;

    if let Some(act) = list_action {
        match act {
            RadioListAction::Play(st) => {
                let list: std::sync::Arc<[RadioStation]> = visible_stations(app)
                    .into_iter()
                    .take(500)
                    .cloned()
                    .collect::<Vec<_>>()
                    .into();
                app.radio_ctx = crate::radio_context::StationContext::new(list, &st.stationuuid);
                play_radio_station(st, app);
            }
            RadioListAction::Select(st) => {
                app.radio.selected_station = Some(st);
            }
        }
    }

    if let Some(selected) = app.radio.selected_station.clone() {
        ui.separator();
        show_detail_strip(ui, lang, &selected, player_snap, app, play_radio_station);
    }
}

fn show_header(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    ui.horizontal_wrapped(|ui| {
        paint_icon(ui, Icon::Radio, 16.0, ui.visuals().selection.stroke.color);
        ui.heading(tr(lang, Key::RadioTitle));
        ui.separator();

        for (view, key) in [
            (RadioSubView::Country, Key::RadioCountryTab),
            (RadioSubView::Explore, Key::RadioExploreTab),
            (RadioSubView::Favorites, Key::RadioFavoritesTab),
            (RadioSubView::Recent, Key::RadioRecentTab),
            (RadioSubView::Search, Key::RadioSearchTab),
        ] {
            if ui
                .selectable_label(app.radio.sub_view == view, tr(lang, key))
                .clicked()
            {
                app.radio.sub_view = view;
                if view == RadioSubView::Explore && matches!(app.radio.top_tags, AsyncState::Idle) {
                    app.radio.top_tags = AsyncState::Loading("Loading top tags...".to_string());
                    let _ = app.cmd_tx.send(WorkerCmd::RadioLoadTopTags);
                }
            }
        }

        ui.separator();
        if ui.small_button(tr(lang, Key::RadioRefresh)).clicked() {
            select_country(app, &app.radio.selected_country.clone(), true);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button("M3U8 / XSPF", |ui| {
                radio_filters::path_field(
                    ui,
                    &mut app.radio.import_export_path,
                    "/path/to/stations.m3u8 or .xspf",
                    220.0,
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.small_button(tr(lang, Key::RadioImportBtn)).clicked() {
                        let p = app.radio.import_export_path.trim();
                        if !p.is_empty() {
                            let _ = app
                                .cmd_tx
                                .send(WorkerCmd::RadioImportFile(PathBuf::from(p)));
                            ui.close_menu();
                        }
                    }
                    if ui.small_button(tr(lang, Key::RadioExportBtn)).clicked() {
                        let p = app.radio.import_export_path.trim();
                        if !p.is_empty() {
                            let stations = if !app.radio.favorites.is_empty() {
                                app.radio.favorites.clone()
                            } else {
                                app.radio
                                    .country_stations
                                    .data()
                                    .map(|s| s.to_vec())
                                    .unwrap_or_default()
                            };
                            let _ = app.cmd_tx.send(WorkerCmd::RadioExportFile {
                                path: PathBuf::from(p),
                                stations,
                            });
                            ui.close_menu();
                        }
                    }
                });
            });
        });
    });
}

/// The currently visible (filtered) station list for the active sub-view (borrowed, no clone).
fn visible_stations(app: &YtmGuiApp) -> Vec<&RadioStation> {
    match app.radio.sub_view {
        RadioSubView::Country => match &app.radio.country_stations {
            AsyncState::Ready(stations) => filter_stations_local(
                stations,
                &app.radio.local_filter,
                app.radio.tag_filter.as_deref(),
            ),
            _ => Vec::new(),
        },
        RadioSubView::Favorites => {
            filter_stations_local(&app.radio.favorites, &app.radio.local_filter, None)
        }
        RadioSubView::Recent => {
            filter_stations_local(&app.radio.recent, &app.radio.local_filter, None)
        }
        RadioSubView::Search => match &app.radio.global_results {
            AsyncState::Ready(stations) => {
                filter_stations_local(stations, &app.radio.local_filter, None)
            }
            _ => Vec::new(),
        },
        RadioSubView::Explore => Vec::new(),
    }
}

fn select_country(app: &mut YtmGuiApp, code: &str, force_refresh: bool) {
    let cc = code.trim().to_ascii_uppercase();
    let req_id = app.radio.allocate_req_id();
    app.radio.active_country_req_id = req_id;
    app.radio.selected_country = cc.clone();
    app.gui_config.radio_country = cc.clone();
    app.radio.tag_filter = None;
    app.radio.country_stations = AsyncState::Loading(loading_stations(app.lang(), &cc));
    let _ = app.cmd_tx.send(WorkerCmd::RadioSelectCountry {
        req_id,
        country_code: cc,
        force_refresh,
    });
}

pub(crate) fn play_radio_station(station: RadioStation, app: &mut YtmGuiApp) {
    app.radio.selected_station = Some(station.clone());
    let item = station_to_playable(&station);
    let origin = match app.radio.sub_view {
        RadioSubView::Favorites => crate::play_origin::ListOrigin::RadioFavorites,
        RadioSubView::Recent => crate::play_origin::ListOrigin::RadioRecent,
        RadioSubView::Country | RadioSubView::Explore | RadioSubView::Search => {
            crate::play_origin::ListOrigin::RadioStations {
                country_code: app.radio.selected_country.clone(),
            }
        }
    };
    app.play_queue
        .start_with_items_from(vec![item.clone()], origin, 0, 1);
    start_playing_item(&item, app);
    let _ = app.cmd_tx.send(WorkerCmd::RadioStationPlayed(station));
}

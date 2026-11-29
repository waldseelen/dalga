use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::{self, Color32, RichText};
use ytm_core::RadioStation;

use crate::app::YtmGuiApp;
use crate::flags::paint_country_flag;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::playback_ops::start_playing_item;
use crate::radio_state::{RadioSubView, filter_stations_local, station_to_playable};
use crate::state::{AsyncState, WorkerCmd};
use crate::views::radio_explore::{show_detail_strip, show_explore_view};
use crate::views::radio_list::{RadioListAction, show_station_rows};

const QUICK_COUNTRIES: &[(&str, &str)] = &[
    ("TR", "Turkey"),
    ("US", "USA"),
    ("GB", "UK"),
    ("DE", "Germany"),
    ("FR", "France"),
    ("JP", "Japan"),
    ("IT", "Italy"),
    ("NL", "Netherlands"),
];

/// Render the Radio workspace (Tasks 27.3–27.6).
///
/// Issues zero network requests at startup; only triggers initial cache/fetch on first open (R7).
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    if !app.radio.opened_once {
        app.radio.opened_once = true;
        app.radio.selected_country = app.gui_config.radio_country.clone();
        app.radio.country_stations = AsyncState::Loading(format!(
            "Loading {} stations...",
            app.radio.selected_country
        ));
        let _ = app.cmd_tx.send(WorkerCmd::RadioOpenTab {
            country_code: app.radio.selected_country.clone(),
        });
    }

    if let Some((req_id, query)) = app.radio.take_due_global_search(Instant::now()) {
        let _ = app
            .cmd_tx
            .send(WorkerCmd::RadioSearchGlobal { req_id, query });
    }

    show_header(ui, lang, app);
    ui.separator();

    let player_snap = app.player.snapshot();
    let list_action = match app.radio.sub_view {
        RadioSubView::Explore => {
            show_explore_view(ui, app, select_country);
            None
        }
        RadioSubView::Country => {
            show_country_filter_bar(ui, lang, app);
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
                        &player_snap,
                        &mut app.artwork,
                        &app.cmd_tx,
                    )
                }
            }
        }
        RadioSubView::Favorites => {
            let favs = app.radio.favorites.clone();
            let filtered = filter_stations_local(&favs, &app.radio.local_filter, None);
            show_station_rows(
                ui,
                lang,
                &filtered,
                &app.radio,
                &player_snap,
                &mut app.artwork,
                &app.cmd_tx,
            )
        }
        RadioSubView::Recent => {
            let recent = app.radio.recent.clone();
            let filtered = filter_stations_local(&recent, &app.radio.local_filter, None);
            show_station_rows(
                ui,
                lang,
                &filtered,
                &app.radio,
                &player_snap,
                &mut app.artwork,
                &app.cmd_tx,
            )
        }
        RadioSubView::Search => {
            show_global_search_bar(ui, lang, app);
            match &app.radio.global_results {
                AsyncState::Idle => {
                    ui.label(
                        RichText::new("Type a station name to search Radio Browser globally.")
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
                        &player_snap,
                        &mut app.artwork,
                        &app.cmd_tx,
                    )
                }
            }
        }
    };

    if let Some(act) = list_action {
        match act {
            RadioListAction::Play(st) => {
                play_radio_station(st, app);
            }
            RadioListAction::Select(st) => {
                app.radio.selected_station = Some(st);
            }
        }
    }

    if let Some(selected) = app.radio.selected_station.clone() {
        ui.separator();
        show_detail_strip(ui, lang, &selected, &player_snap, app, play_radio_station);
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
        paint_country_flag(ui, &app.radio.selected_country);
        ui.strong(&app.radio.selected_country);
        if ui.small_button(tr(lang, Key::RadioRefresh)).clicked() {
            select_country(app, &app.radio.selected_country.clone(), true);
        }
    });

    // Quick one-click country switcher + M3U8/XSPF import/export path row.
    ui.horizontal_wrapped(|ui| {
        for &(code, _name) in QUICK_COUNTRIES {
            let active = app.radio.selected_country == code;
            let resp = ui.horizontal(|ui| {
                paint_country_flag(ui, code);
                ui.selectable_label(active, code)
            });
            if resp.inner.clicked() {
                app.radio.sub_view = RadioSubView::Country;
                select_country(app, code, false);
            }
        }
        ui.separator();
        ui.add(
            egui::TextEdit::singleline(&mut app.radio.import_export_path)
                .hint_text("/path/to/stations.m3u8 or .xspf")
                .desired_width(190.0),
        );
        if ui.small_button(tr(lang, Key::RadioImportBtn)).clicked() {
            let p = app.radio.import_export_path.trim();
            if !p.is_empty() {
                let _ = app
                    .cmd_tx
                    .send(WorkerCmd::RadioImportFile(PathBuf::from(p)));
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
            }
        }
    });
}

fn show_country_filter_bar(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.radio.local_filter)
                .hint_text(tr(lang, Key::RadioFilterHint))
                .desired_width(280.0),
        );
        if !app.radio.local_filter.trim().is_empty() {
            if ui.small_button("x").clicked() {
                app.radio.local_filter.clear();
            }
            if ui
                .button(format!(
                    "{}: \"{}\"",
                    tr(lang, Key::RadioSearchBrowserBtn),
                    app.radio.local_filter.trim()
                ))
                .clicked()
            {
                let q = app.radio.local_filter.trim().to_string();
                app.radio.global_query = q.clone();
                app.radio.sub_view = RadioSubView::Search;
                let req_id = app.radio.allocate_req_id();
                app.radio.active_search_req_id = req_id;
                app.radio.global_results = AsyncState::Loading(format!("Searching '{q}'..."));
                let _ = app
                    .cmd_tx
                    .send(WorkerCmd::RadioSearchGlobal { req_id, query: q });
            }
        }
        if let Some(tag) = app.radio.tag_filter.clone() {
            ui.label(RichText::new(format!("Tag: #{tag}")).small());
            if ui.small_button("Clear tag").clicked() {
                app.radio.tag_filter = None;
            }
        }
    });
    ui.add_space(4.0);
}

fn show_global_search_bar(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    ui.horizontal(|ui| {
        let resp = ui.add(
            egui::TextEdit::singleline(&mut app.radio.global_query)
                .hint_text(tr(lang, Key::RadioSearchBrowserBtn))
                .desired_width(300.0),
        );
        if resp.changed() {
            app.radio.schedule_global_search(Instant::now());
        }
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button(tr(lang, Key::RadioSearchBrowserBtn)).clicked() || enter)
            && !app.radio.global_query.trim().is_empty()
        {
            let q = app.radio.global_query.trim().to_string();
            app.radio.pending_search_at = None;
            let req_id = app.radio.allocate_req_id();
            app.radio.active_search_req_id = req_id;
            app.radio.global_results = AsyncState::Loading(format!("Searching '{q}'..."));
            let _ = app
                .cmd_tx
                .send(WorkerCmd::RadioSearchGlobal { req_id, query: q });
        }
    });
    ui.add_space(4.0);
}

fn select_country(app: &mut YtmGuiApp, code: &str, force_refresh: bool) {
    let cc = code.trim().to_ascii_uppercase();
    let req_id = app.radio.allocate_req_id();
    app.radio.active_country_req_id = req_id;
    app.radio.selected_country = cc.clone();
    app.radio.tag_filter = None;
    app.radio.country_stations = AsyncState::Loading(format!("Loading {cc} stations..."));
    let _ = app.cmd_tx.send(WorkerCmd::RadioSelectCountry {
        req_id,
        country_code: cc,
        force_refresh,
    });
}

fn play_radio_station(station: RadioStation, app: &mut YtmGuiApp) {
    app.radio.selected_station = Some(station.clone());
    let item = station_to_playable(&station);
    app.play_queue.start_with_items(vec![item.clone()], 0, 1);
    start_playing_item(&item, app);
    let _ = app.cmd_tx.send(WorkerCmd::RadioStationPlayed(station));
}

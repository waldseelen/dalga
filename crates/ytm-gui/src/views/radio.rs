//! Radio workspace (V2): calm header, quiet tabs, one search field, collapsible filters,
//! V4-rhythm station rows with single-click tuning, M3U8/XSPF inside `…`, and reveal scroll.

use eframe::egui;
use egui_extras::{Size, StripBuilder};
use ytm_core::RadioStation;

use crate::app::YtmGuiApp;
use crate::i18n::ResolvedLang;
use crate::play_origin::ListOrigin;
use crate::playback_ops::start_playing_item;
use crate::radio_state::{RadioSubView, station_to_playable};
use crate::state::{AsyncState, WorkerCmd};
use crate::theme::Palette;
use crate::tokens;
use crate::views::layout_helpers::centered_container;
use crate::views::radio_explore::{show_detail_strip, show_explore_view};
use crate::views::radio_list::RadioListAction;

#[path = "radio_chrome.rs"]
mod radio_chrome;
#[path = "radio_filters.rs"]
mod radio_filters;
#[path = "radio_panes.rs"]
mod radio_panes;
#[path = "radio_rail.rs"]
mod radio_rail;

use radio_chrome::visible_stations;
use radio_panes::{show_country_pane, show_local_list_pane, show_search_pane};

fn loading_stations(lang: ResolvedLang, country: &str) -> String {
    match lang {
        ResolvedLang::Tr => format!("{country} istasyonları yükleniyor..."),
        ResolvedLang::En => format!("Loading {country} stations..."),
    }
}

fn filters_open_id() -> egui::Id {
    egui::Id::new("radio_narrow_filters_open")
}

/// Render the Radio workspace inside a centred `CONTENT_MAX_PAGE` column.
/// Issues zero network requests at startup; only triggers cache/fetch on first open (R7).
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    if !app.radio.opened_once {
        app.radio.opened_once = true;
        let reveal_cc = app.reveal.target.as_ref().and_then(|t| match &t.list {
            ListOrigin::RadioStations { country_code } if !country_code.trim().is_empty() => {
                Some(country_code.trim().to_ascii_uppercase())
            }
            _ => None,
        });
        app.radio.selected_country =
            reveal_cc.unwrap_or_else(|| app.gui_config.radio_country.clone());
        app.radio.country_stations =
            AsyncState::Loading(loading_stations(lang, &app.radio.selected_country));
        let req_id = app.radio.allocate_req_id();
        app.radio.active_country_req_id = req_id;
        let _ = app.cmd_tx.send(WorkerCmd::RadioOpenTab {
            req_id,
            country_code: app.radio.selected_country.clone(),
        });
        if app.radio.sub_view == RadioSubView::Explore {
            app.radio.top_tags = AsyncState::Loading("Loading top tags...".to_string());
            let _ = app.cmd_tx.send(WorkerCmd::RadioLoadTopTags);
        }
    }

    centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
        let narrow = ui.available_width() < 680.0;
        let mut filters_open = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(filters_open_id()))
            .unwrap_or(false);

        radio_chrome::show_header(ui, &pal, lang, narrow, &mut filters_open, app);
        ui.ctx()
            .data_mut(|d| d.insert_temp(filters_open_id(), filters_open));
        radio_chrome::show_tabs(ui, &pal, lang, app);

        let player_snap = app.player.snapshot();
        let mut picked_country: Option<String> = None;
        let mut picked_tag: Option<String> = None;

        if narrow {
            if filters_open {
                radio_rail::show_collapsible_panel(
                    ui,
                    &pal,
                    lang,
                    app,
                    &mut picked_country,
                    &mut picked_tag,
                );
            }
            show_main(ui, &pal, lang, app, &player_snap);
        } else {
            StripBuilder::new(ui)
                .size(Size::exact(168.0))
                .size(Size::exact(tokens::SPACE_XL))
                .size(Size::remainder())
                .horizontal(|mut strip| {
                    strip.cell(|ui| {
                        radio_rail::show_rail(
                            ui,
                            &pal,
                            lang,
                            app,
                            &mut picked_country,
                            &mut picked_tag,
                        );
                    });
                    strip.cell(|_| {});
                    strip.cell(|ui| show_main(ui, &pal, lang, app, &player_snap));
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
    });
}

fn show_main(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
    player_snap: &crate::player::PlayerSnapshot,
) {
    let detail_h = if app.radio.selected_station.is_some() {
        40.0
    } else {
        0.0
    };
    let content_h = (ui.available_height() - detail_h).max(120.0);
    let sub_view = app.radio.sub_view;

    let list_action = ui
        .allocate_ui_with_layout(
            egui::vec2(ui.available_width(), content_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| match sub_view {
                RadioSubView::Explore => {
                    show_explore_view(ui, pal, lang, app, select_country);
                    None
                }
                RadioSubView::Country => show_country_pane(ui, pal, lang, app, player_snap),
                RadioSubView::Favorites => {
                    show_local_list_pane(ui, pal, lang, app, player_snap, true)
                }
                RadioSubView::Recent => {
                    show_local_list_pane(ui, pal, lang, app, player_snap, false)
                }
                RadioSubView::Search => show_search_pane(ui, pal, lang, app, player_snap),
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
        show_detail_strip(
            ui,
            pal,
            lang,
            &selected,
            player_snap,
            app,
            play_radio_station,
        );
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
        RadioSubView::Favorites => ListOrigin::RadioFavorites,
        RadioSubView::Recent => ListOrigin::RadioRecent,
        RadioSubView::Country | RadioSubView::Explore | RadioSubView::Search => {
            ListOrigin::RadioStations {
                country_code: app.radio.selected_country.clone(),
            }
        }
    };
    app.play_queue
        .start_with_items_from(vec![item.clone()], origin, 0, 1);
    start_playing_item(&item, app);
    let _ = app.cmd_tx.send(WorkerCmd::RadioStationPlayed(station));
}

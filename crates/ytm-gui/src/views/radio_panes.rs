//! Country, Favorites/Recent, and global Search panes for the Radio workspace.

use eframe::egui::{self, FontId, RichText};
use ytm_core::RadioStation;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::radio_state::{RadioSubView, filter_stations_local};
use crate::state::AsyncState;
use crate::theme::Palette;
use crate::tokens;
use crate::views::radio_list::{RadioListAction, show_station_rows_with_reveal};

use super::radio_chrome::{self, ensure_reveal_visible, resolve_radio_reveal};
use super::radio_filters;

pub(super) fn show_country_pane(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
    player_snap: &crate::player::PlayerSnapshot,
) -> Option<RadioListAction> {
    radio_filters::show_country_filter_bar(ui, pal, lang, app);
    match &app.radio.country_stations {
        AsyncState::Idle => {
            radio_chrome::show_empty_cta(
                ui,
                pal,
                txt(
                    lang,
                    "Başlamak için bir ülke seçin.",
                    "Choose a country to start.",
                ),
                txt(lang, "Keşfet", "Explore"),
                || app.radio.sub_view = RadioSubView::Explore,
            );
            None
        }
        AsyncState::Loading(msg) => {
            radio_chrome::show_loading(ui, pal, msg);
            None
        }
        AsyncState::Failed(err) => {
            let err = err.clone();
            radio_chrome::show_error(ui, pal, lang, &err, app);
            None
        }
        AsyncState::Ready(stations) => {
            let stations = std::sync::Arc::clone(stations);
            ensure_reveal_visible(
                &mut app.reveal,
                &mut app.radio.local_filter,
                &mut app.radio.tag_filter,
                RadioSubView::Country,
                &stations,
            );
            let filtered = filter_stations_local(
                &stations,
                &app.radio.local_filter,
                app.radio.tag_filter.as_deref(),
            );
            let (scroll_to, hl) =
                resolve_radio_reveal(ui, &mut app.reveal, RadioSubView::Country, &filtered);
            show_station_rows_with_reveal(
                ui,
                pal,
                lang,
                &filtered,
                &app.radio,
                player_snap,
                &mut app.artwork,
                &app.cmd_tx,
                scroll_to,
                hl,
            )
        }
    }
}

pub(super) fn show_local_list_pane(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
    player_snap: &crate::player::PlayerSnapshot,
    is_favorites: bool,
) -> Option<RadioListAction> {
    radio_filters::show_country_filter_bar(ui, pal, lang, app);
    let sub_view = if is_favorites {
        RadioSubView::Favorites
    } else {
        RadioSubView::Recent
    };
    let empty = if is_favorites {
        app.radio.favorites.is_empty()
    } else {
        app.radio.recent.is_empty()
    };
    let (msg, cta) = if is_favorites {
        (
            txt(
                lang,
                "Henüz favori istasyon yok.",
                "No favorite stations yet.",
            ),
            txt(lang, "İstasyonlara göz at", "Browse stations"),
        )
    } else {
        (
            txt(
                lang,
                "Henüz dinlenen istasyon yok.",
                "No recently played stations yet.",
            ),
            txt(lang, "İstasyonlara göz at", "Browse stations"),
        )
    };
    if empty {
        radio_chrome::show_empty_cta(ui, pal, msg, cta, || {
            app.radio.sub_view = RadioSubView::Country
        });
        return None;
    }
    let slice = if is_favorites {
        app.radio.favorites.as_slice()
    } else {
        app.radio.recent.as_slice()
    };
    ensure_reveal_visible(
        &mut app.reveal,
        &mut app.radio.local_filter,
        &mut app.radio.tag_filter,
        sub_view,
        slice,
    );
    let filtered = filter_stations_local(slice, &app.radio.local_filter, None);
    let (scroll_to, hl) = resolve_radio_reveal(ui, &mut app.reveal, sub_view, &filtered);
    show_station_rows_with_reveal(
        ui,
        pal,
        lang,
        &filtered,
        &app.radio,
        player_snap,
        &mut app.artwork,
        &app.cmd_tx,
        scroll_to,
        hl,
    )
}

pub(super) fn show_search_pane(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
    player_snap: &crate::player::PlayerSnapshot,
) -> Option<RadioListAction> {
    radio_filters::show_global_search_bar(ui, pal, lang, app);
    match &app.radio.global_results {
        AsyncState::Idle => {
            ui.label(
                RichText::new(tr(lang, Key::RadioGlobalSearchHint))
                    .font(FontId::proportional(tokens::FONT_BODY))
                    .color(pal.text_muted),
            );
            None
        }
        AsyncState::Loading(msg) => {
            radio_chrome::show_loading(ui, pal, msg);
            None
        }
        AsyncState::Failed(err) => {
            let err = err.clone();
            radio_chrome::show_error_search(ui, pal, lang, &err, app);
            None
        }
        AsyncState::Ready(stations) => {
            let stations = std::sync::Arc::clone(stations);
            let refs: Vec<&RadioStation> = stations.iter().collect();
            show_station_rows_with_reveal(
                ui,
                pal,
                lang,
                &refs,
                &app.radio,
                player_snap,
                &mut app.artwork,
                &app.cmd_tx,
                None,
                None,
            )
        }
    }
}

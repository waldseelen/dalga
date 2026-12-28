//! Header, quiet sub-tabs, M3U8/XSPF overflow menu, and empty/loading/error chrome for Radio.

use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::{self, FontId, RichText};
use ytm_core::RadioStation;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::notices::localize;
use crate::play_origin::ListOrigin;
use crate::radio_state::{RadioSubView, filter_stations_local};
use crate::reveal::{REVEAL_HIGHLIGHT_DURATION, RevealState};
use crate::state::{AsyncState, WorkerCmd};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_frame::current_lang;

use super::radio_filters;
use super::select_country;

pub(super) fn reveal_matches_subview(origin: &ListOrigin, sub_view: RadioSubView) -> bool {
    matches!(
        (origin, sub_view),
        (ListOrigin::RadioStations { .. }, RadioSubView::Country)
            | (ListOrigin::RadioFavorites, RadioSubView::Favorites)
            | (ListOrigin::RadioRecent, RadioSubView::Recent)
            | (ListOrigin::None, _)
    )
}

pub(super) fn ensure_reveal_visible(
    reveal: &mut RevealState,
    local_filter: &mut String,
    tag_filter: &mut Option<String>,
    sub_view: RadioSubView,
    list: &[RadioStation],
) {
    let Some(target) = reveal.target.as_ref() else {
        return;
    };
    if target.awaiting_load || !reveal_matches_subview(&target.list, sub_view) {
        return;
    }
    if list.iter().any(|s| s.stationuuid == target.entry.item_id) {
        let tag = (sub_view == RadioSubView::Country)
            .then_some(tag_filter.as_deref())
            .flatten();
        let hidden = !filter_stations_local(list, local_filter, tag)
            .iter()
            .any(|s| s.stationuuid == target.entry.item_id);
        if hidden {
            local_filter.clear();
            *tag_filter = None;
        }
    }
}

pub(super) fn resolve_radio_reveal(
    ui: &egui::Ui,
    reveal: &mut RevealState,
    sub_view: RadioSubView,
    filtered: &[&RadioStation],
) -> (Option<usize>, Option<usize>) {
    let now = Instant::now();
    let ready_idx = reveal.target.as_ref().and_then(|t| {
        if now.saturating_duration_since(t.requested_at) >= crate::reveal::REVEAL_TARGET_TTL {
            return None;
        }
        if t.awaiting_load || !reveal_matches_subview(&t.list, sub_view) {
            return None;
        }
        filtered
            .iter()
            .position(|s| s.stationuuid == t.entry.item_id)
    });
    if let Some(idx) = ready_idx
        && reveal
            .consume_matching(now, |o| reveal_matches_subview(o, sub_view))
            .is_some()
    {
        ui.ctx().request_repaint_after(REVEAL_HIGHLIGHT_DURATION);
        return (Some(idx), Some(idx));
    }
    if let Some((entry, remaining)) =
        reveal.active_highlight(now, |o| reveal_matches_subview(o, sub_view))
        && let Some(idx) = filtered.iter().position(|s| s.stationuuid == entry.item_id)
    {
        ui.ctx().request_repaint_after(remaining);
        return (None, Some(idx));
    }
    (None, None)
}

pub(super) fn visible_stations(app: &YtmGuiApp) -> Vec<&RadioStation> {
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
            AsyncState::Ready(stations) => stations.iter().collect(),
            _ => Vec::new(),
        },
        RadioSubView::Explore => Vec::new(),
    }
}

pub(super) fn show_header(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    narrow: bool,
    filters_open: &mut bool,
    app: &mut YtmGuiApp,
) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(
                RichText::new(tr(lang, Key::RadioTitle))
                    .font(FontId::new(
                        tokens::FONT_PAGE_TITLE,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            )
            .truncate(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
            show_more_menu(ui, pal, lang, app);
            if buttons::icon_button(
                ui,
                pal,
                Icon::Refresh,
                tr(lang, Key::RadioRefresh),
                false,
                true,
            )
            .clicked()
            {
                let cc = app.radio.selected_country.clone();
                select_country(app, &cc, true);
            }
            if narrow
                && buttons::icon_button(
                    ui,
                    pal,
                    Icon::Filter,
                    txt(lang, "Filtreler", "Filters"),
                    *filters_open,
                    true,
                )
                .clicked()
            {
                *filters_open = !*filters_open;
            }
        });
    });
    ui.add_space(tokens::SPACE_SM);
}

pub(super) fn show_tabs(ui: &mut egui::Ui, pal: &Palette, lang: ResolvedLang, app: &mut YtmGuiApp) {
    egui::ScrollArea::horizontal()
        .id_salt("radio_tabs_scroll")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
                for (view, key) in [
                    (RadioSubView::Country, Key::RadioCountryTab),
                    (RadioSubView::Explore, Key::RadioExploreTab),
                    (RadioSubView::Favorites, Key::RadioFavoritesTab),
                    (RadioSubView::Recent, Key::RadioRecentTab),
                    (RadioSubView::Search, Key::RadioSearchTab),
                ] {
                    let label = tr(lang, key);
                    if crate::studio_menu::neutral_tab_button(
                        ui,
                        pal,
                        label,
                        app.radio.sub_view == view,
                        label,
                    )
                    .clicked()
                    {
                        app.radio.sub_view = view;
                        if view == RadioSubView::Explore
                            && matches!(app.radio.top_tags, AsyncState::Idle)
                        {
                            app.radio.top_tags = AsyncState::Loading(
                                txt(lang, "Etiketler yükleniyor...", "Loading top tags...")
                                    .to_string(),
                            );
                            let _ = app.cmd_tx.send(WorkerCmd::RadioLoadTopTags);
                        }
                    }
                }
            });
        });
    ui.add_space(tokens::SPACE_XS);
    ui.separator();
    ui.add_space(tokens::SPACE_MD);
}

fn show_more_menu(ui: &mut egui::Ui, pal: &Palette, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let resp = buttons::icon_button(ui, pal, Icon::More, txt(lang, "Diğer", "More"), false, true);
    let popup_id = ui.make_persistent_id("radio_more_menu");
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(240.0);
            ui.label(
                RichText::new("M3U8 / XSPF")
                    .font(FontId::new(
                        tokens::FONT_SMALL,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_muted),
            );
            ui.add_space(tokens::SPACE_XS);
            radio_filters::path_field(
                ui,
                &mut app.radio.import_export_path,
                "/path/to/stations.m3u8 or .xspf",
                220.0,
            );
            ui.add_space(tokens::SPACE_SM);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                let has_path = !app.radio.import_export_path.trim().is_empty();
                if buttons::secondary(ui, pal, None, tr(lang, Key::RadioImportBtn), has_path)
                    .clicked()
                {
                    let p = app.radio.import_export_path.trim();
                    let _ = app
                        .cmd_tx
                        .send(WorkerCmd::RadioImportFile(PathBuf::from(p)));
                    ui.memory_mut(|m| m.close_popup());
                }
                if buttons::secondary(ui, pal, None, tr(lang, Key::RadioExportBtn), has_path)
                    .clicked()
                {
                    let p = app.radio.import_export_path.trim();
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
                    ui.memory_mut(|m| m.close_popup());
                }
            });
        },
    );
}

pub(super) fn show_loading(ui: &mut egui::Ui, pal: &Palette, msg: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(
            RichText::new(localize(current_lang(ui.ctx()), msg))
                .font(FontId::proportional(tokens::FONT_SMALL))
                .color(pal.text_muted),
        );
    });
}

pub(super) fn show_error(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    err: &str,
    app: &mut YtmGuiApp,
) {
    ui.label(RichText::new(localize(lang, err)).color(pal.status_err));
    ui.add_space(tokens::SPACE_SM);
    if buttons::secondary(
        ui,
        pal,
        Some(Icon::Refresh),
        txt(lang, "Yeniden dene", "Retry"),
        true,
    )
    .clicked()
    {
        let cc = app.radio.selected_country.clone();
        select_country(app, &cc, true);
    }
}

pub(super) fn show_error_search(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    err: &str,
    app: &mut YtmGuiApp,
) {
    ui.label(RichText::new(localize(lang, err)).color(pal.status_err));
    ui.add_space(tokens::SPACE_SM);
    if buttons::secondary(
        ui,
        pal,
        Some(Icon::Refresh),
        txt(lang, "Yeniden dene", "Retry"),
        !app.radio.global_query.trim().is_empty(),
    )
    .clicked()
    {
        let q = app.radio.global_query.trim().to_string();
        let req_id = app.radio.allocate_req_id();
        app.radio.active_search_req_id = req_id;
        app.radio.global_results = AsyncState::Loading(format!("Searching '{q}'..."));
        let _ = app
            .cmd_tx
            .send(WorkerCmd::RadioSearchGlobal { req_id, query: q });
    }
}

pub(super) fn show_empty_cta(
    ui: &mut egui::Ui,
    pal: &Palette,
    msg: &str,
    cta: &str,
    on_click: impl FnOnce(),
) {
    ui.add_space(tokens::SPACE_XL);
    ui.label(
        RichText::new(msg)
            .font(FontId::proportional(tokens::FONT_BODY))
            .color(pal.text_muted),
    );
    ui.add_space(tokens::SPACE_MD);
    if buttons::secondary(ui, pal, None, cta, true).clicked() {
        on_click();
    }
}

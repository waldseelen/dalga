//! Search and filter controls for Radio using the shared `search_box_with_clear` margins.

use std::time::Instant;

use eframe::egui::{self, CornerRadius, FontId, Margin, Stroke};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::interaction::search_box_with_clear;
use crate::radio_state::RadioSubView;
use crate::state::{AsyncState, WorkerCmd};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;

/// Framed path input matching `search_box_with_clear` height and margins (for M3U8/XSPF).
pub(super) fn path_field(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) {
    let margin = Margin {
        left: 8,
        right: 8,
        top: 4,
        bottom: 4,
    };
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .margin(margin)
            .desired_width((width - margin.sum().x).max(60.0)),
    );
}

/// Filter bar for the cached station lists (country / favorites / recent).
pub(super) fn show_country_filter_bar(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
) {
    let avail_w = ui.available_width();
    let has_query = !app.radio.local_filter.trim().is_empty();
    let reserve = if has_query && avail_w >= 420.0 {
        136.0
    } else {
        8.0
    };
    let field_w = (avail_w - reserve).clamp(120.0, 360.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        search_box_with_clear(
            ui,
            "radio_local_filter",
            &mut app.radio.local_filter,
            tr(lang, Key::RadioFilterHint),
            field_w,
            false,
        );
        if has_query
            && buttons::quiet(
                ui,
                pal,
                Some(Icon::Search),
                txt(lang, "Tümünde ara", "Search all"),
                true,
            )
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
        if let Some(tag) = app.radio.tag_filter.clone() {
            let mut clear = false;
            egui::Frame::NONE
                .fill(pal.bg_elevated)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(tokens::RADIUS_CONTROL))
                .inner_margin(Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
                        ui.label(
                            egui::RichText::new(format!("#{tag}"))
                                .font(FontId::proportional(tokens::FONT_SMALL))
                                .color(pal.text_primary),
                        );
                        clear = buttons::icon_button(
                            ui,
                            pal,
                            Icon::Close,
                            txt(lang, "Etiketi temizle", "Clear tag"),
                            false,
                            true,
                        )
                        .clicked();
                    });
                });
            if clear {
                app.radio.tag_filter = None;
            }
        }
    });
    ui.add_space(tokens::SPACE_SM);
}

/// Global Radio Browser search bar (debounced 400 ms + explicit submit).
pub(super) fn show_global_search_bar(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
) {
    let avail_w = ui.available_width();
    let reserve = if avail_w >= 380.0 { 120.0 } else { 8.0 };
    let field_w = (avail_w - reserve).clamp(120.0, 380.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        let prev = app.radio.global_query.clone();
        let out = search_box_with_clear(
            ui,
            "radio_global_search",
            &mut app.radio.global_query,
            tr(lang, Key::RadioSearchBrowserBtn),
            field_w,
            false,
        );
        if app.radio.global_query != prev {
            app.radio.schedule_global_search(Instant::now());
        }
        let search_clicked = buttons::secondary(
            ui,
            pal,
            Some(Icon::Search),
            txt(lang, "Ara", "Search"),
            !app.radio.global_query.trim().is_empty(),
        )
        .clicked();
        if (search_clicked || out.submitted) && !app.radio.global_query.trim().is_empty() {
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
    ui.add_space(tokens::SPACE_SM);
}

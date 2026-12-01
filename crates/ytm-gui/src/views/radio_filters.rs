use std::time::Instant;

use eframe::egui::{self, Stroke};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::radio_state::RadioSubView;
use crate::state::{AsyncState, WorkerCmd};

/// Framed search input with a leading magnifier and a trailing clear button.
fn search_field(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    max_width: f32,
) -> egui::Response {
    let width = (ui.available_width() - 8.0).clamp(160.0, max_width);
    let inner_w = (width - 20.0).max(120.0);
    let field_w = (inner_w - 14.0 - 8.0 - 26.0).max(60.0);
    let mut response = None;
    egui::Frame::NONE
        .fill(ui.visuals().extreme_bg_color)
        .stroke(Stroke::new(
            1.0_f32,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.horizontal(|ui| {
                paint_icon(ui, Icon::Search, 14.0, ui.visuals().weak_text_color());
                response = Some(
                    ui.add(
                        egui::TextEdit::singleline(text)
                            .frame(false)
                            .hint_text(hint)
                            .desired_width(field_w),
                    ),
                );
                if !text.is_empty() && ui.small_button("x").clicked() {
                    text.clear();
                }
            });
        });
    response.unwrap_or_else(|| ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover()))
}

/// Framed path input used by the M3U8/XSPF import/export row.
pub(super) fn path_field(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) {
    egui::Frame::NONE
        .fill(ui.visuals().extreme_bg_color)
        .stroke(Stroke::new(
            1.0_f32,
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .frame(false)
                    .hint_text(hint)
                    .desired_width(width),
            );
        });
}

/// Filter bar for the cached station lists (country / favorites / recent).
pub(super) fn show_country_filter_bar(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let field_max = (ui.available_width() - 190.0).clamp(160.0, 360.0);
    ui.horizontal(|ui| {
        search_field(
            ui,
            &mut app.radio.local_filter,
            tr(lang, Key::RadioFilterHint),
            field_max,
        );
        if !app.radio.local_filter.trim().is_empty()
            && ui.button(tr(lang, Key::RadioSearchBrowserBtn)).clicked()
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
            ui.label(egui::RichText::new(format!("#{tag}")).small());
            if ui.small_button("x").clicked() {
                app.radio.tag_filter = None;
            }
        }
    });
    ui.add_space(6.0);
}

/// Global Radio Browser search bar (debounced 400 ms + explicit submit).
pub(super) fn show_global_search_bar(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let field_max = (ui.available_width() - 190.0).clamp(160.0, 360.0);
    ui.horizontal(|ui| {
        let resp = search_field(
            ui,
            &mut app.radio.global_query,
            tr(lang, Key::RadioSearchBrowserBtn),
            field_max,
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
    ui.add_space(6.0);
}

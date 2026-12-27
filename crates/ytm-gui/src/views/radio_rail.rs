//! Tidy, collapsible country and tag filters for Radio (flag-only pinned buttons per H-D5).

use eframe::egui::{self, CornerRadius, FontId, Margin, RichText, ScrollArea};

use crate::app::YtmGuiApp;
use crate::flags::flag_button;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::state::AsyncState;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;

/// Curated quick-access countries (all have hand-drawn flag art; H-D5 keeps flag-only buttons).
const PINNED: [&str; 8] = ["TR", "US", "DE", "GB", "FR", "NL", "IT", "ES"];

/// Wide-layout left filter rail (borderless, calm).
pub(super) fn show_rail(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
    picked_country: &mut Option<String>,
    picked_tag: &mut Option<String>,
) {
    ScrollArea::vertical()
        .id_salt("radio_rail_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            render_filter_contents(ui, pal, lang, app, picked_country, picked_tag);
            ui.add_space(tokens::PLAYER_CLEARANCE);
        });
}

/// Narrow-layout collapsible filter panel (shown when the user toggles the Filter icon).
pub(super) fn show_collapsible_panel(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
    picked_country: &mut Option<String>,
    picked_tag: &mut Option<String>,
) {
    let max_h = (ui.available_height() * 0.42).clamp(96.0, 180.0);
    egui::Frame::NONE
        .fill(pal.bg_elevated)
        .corner_radius(CornerRadius::same(tokens::RADIUS_CARD))
        .inner_margin(Margin::symmetric(
            tokens::SPACE_LG as i8,
            tokens::SPACE_MD as i8,
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ScrollArea::vertical()
                .id_salt("radio_narrow_filters_scroll")
                .max_height(max_h)
                .show(ui, |ui| {
                    render_filter_contents(ui, pal, lang, app, picked_country, picked_tag);
                });
        });
    ui.add_space(tokens::SPACE_MD);
}

fn render_filter_contents(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
    picked_country: &mut Option<String>,
    picked_tag: &mut Option<String>,
) {
    ui.label(
        RichText::new(tr(lang, Key::RadioCountriesHeader))
            .font(FontId::proportional(tokens::FONT_CAPTION))
            .color(pal.text_muted),
    );
    ui.add_space(tokens::SPACE_XS);

    if let AsyncState::Ready(countries) = &app.radio.countries {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(tokens::SPACE_XS, tokens::SPACE_XS);
            for code in PINNED {
                let tip = countries
                    .iter()
                    .find(|c| c.code == code)
                    .map(|c| format!("{} · {}", c.name, c.station_count))
                    .unwrap_or_else(|| code.to_string());
                let selected = app.radio.selected_country == code;
                if flag_button(ui, code, &tip, selected).clicked() {
                    *picked_country = Some(code.to_string());
                }
            }
        });

        ui.add_space(tokens::SPACE_MD);
        ui.add(
            egui::TextEdit::singleline(&mut app.radio.country_query)
                .hint_text(tr(lang, Key::RadioFindCountry))
                .margin(Margin {
                    left: 8,
                    right: 8,
                    top: 4,
                    bottom: 4,
                })
                .desired_width((ui.available_width() - 16.0).max(80.0)),
        );
        ui.add_space(tokens::SPACE_XS);

        let query = app.radio.country_query.trim().to_ascii_lowercase();
        let limit = if query.is_empty() { 8 } else { 30 };
        for c in countries
            .iter()
            .filter(|c| {
                query.is_empty()
                    || c.name.to_ascii_lowercase().contains(&query)
                    || c.code.to_ascii_lowercase().contains(&query)
            })
            .take(limit)
        {
            let selected = app.radio.selected_country == c.code;
            let color = if selected {
                pal.text_primary
            } else {
                pal.text_muted
            };
            let font = if selected {
                FontId::new(tokens::FONT_SMALL, crate::fonts::semibold_family())
            } else {
                FontId::proportional(tokens::FONT_SMALL)
            };
            let resp = ui
                .add(
                    egui::Label::new(RichText::new(&c.name).font(font).color(color))
                        .truncate()
                        .sense(egui::Sense::click()),
                )
                .on_hover_text(format!("{} · {}", c.name, c.station_count));
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                *picked_country = Some(c.code.clone());
            }
        }
    }

    if let AsyncState::Ready(tags) = &app.radio.top_tags
        && !tags.is_empty()
    {
        ui.add_space(tokens::SPACE_MD);
        ui.label(
            RichText::new(tr(lang, Key::RadioTagsHeader))
                .font(FontId::proportional(tokens::FONT_CAPTION))
                .color(pal.text_muted),
        );
        ui.add_space(tokens::SPACE_XS);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(tokens::SPACE_XS, tokens::SPACE_XS);
            for t in tags.iter().take(16) {
                let tip = format!("{} ({})", t.name, t.station_count);
                if buttons::quiet(ui, pal, None, &t.name, true)
                    .on_hover_text(tip)
                    .clicked()
                {
                    *picked_tag = Some(t.name.clone());
                }
            }
        });
    }
}

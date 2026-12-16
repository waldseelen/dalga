use eframe::egui::{self, RichText, ScrollArea};

use crate::app::YtmGuiApp;
use crate::flags::flag_button;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::state::AsyncState;

/// Curated quick-access countries (all have hand-drawn flag art; H-D5 keeps the flag-only button).
const PINNED: [&str; 8] = ["TR", "US", "DE", "GB", "FR", "NL", "IT", "ES"];

/// Left rail: pinned country shortcuts + searchable all-country list + tag chips.
///
/// Borrows `app` mutably for the search field and reports the picked country/tag through
/// out-params so the caller applies the selection after the frame.
pub(super) fn show_rail(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
    picked_country: &mut Option<String>,
    picked_tag: &mut Option<String>,
) {
    ScrollArea::vertical()
        .id_salt("radio_rail_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(crate::fonts::semibold(tr(lang, Key::RadioCountriesHeader)).strong());
            ui.add_space(4.0);

            if let AsyncState::Ready(countries) = &app.radio.countries {
                ui.horizontal_wrapped(|ui| {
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

                ui.add_space(8.0);
                ui.strong(tr(lang, Key::RadioAllCountries));
                ui.add(
                    egui::TextEdit::singleline(&mut app.radio.country_query)
                        .hint_text(tr(lang, Key::RadioFindCountry))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);

                let query = app.radio.country_query.trim().to_ascii_lowercase();
                let limit = if query.is_empty() { 12 } else { 40 };
                let accent = ui.visuals().selection.stroke.color;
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
                        accent
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    let resp = ui
                        .add(
                            egui::Label::new(RichText::new(&c.name).small().color(color))
                                .truncate()
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_text(format!("{} · {}", c.name, c.station_count));
                    if resp.clicked() {
                        *picked_country = Some(c.code.clone());
                    }
                }
            }

            ui.add_space(8.0);
            ui.label(crate::fonts::semibold(tr(lang, Key::RadioTagsHeader)).strong());
            ui.add_space(2.0);
            if let AsyncState::Ready(tags) = &app.radio.top_tags {
                ui.horizontal_wrapped(|ui| {
                    for t in tags.iter().take(24) {
                        let tip = format!("{} ({})", t.name, t.station_count);
                        if ui.small_button(&t.name).on_hover_text(tip).clicked() {
                            *picked_tag = Some(t.name.clone());
                        }
                    }
                });
            }
        });
}

/// Narrow-layout top strip: pinned countries only (horizontal scroll).
pub(super) fn show_top_flag_strip(
    ui: &mut egui::Ui,
    app: &YtmGuiApp,
    picked_country: &mut Option<String>,
) {
    ScrollArea::horizontal()
        .id_salt("radio_flag_strip")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for code in PINNED {
                    let tip = app
                        .radio
                        .countries
                        .data()
                        .and_then(|countries| countries.iter().find(|c| c.code == code))
                        .map(|c| format!("{} · {}", c.name, c.station_count))
                        .unwrap_or_else(|| code.to_string());
                    let selected = app.radio.selected_country == code;
                    if flag_button(ui, code, &tip, selected).clicked() {
                        *picked_country = Some(code.to_string());
                    }
                }
            });
        });
}

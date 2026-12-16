use eframe::egui::{self, Color32, RichText, ScrollArea};
use ytm_core::RadioStation;

use crate::app::YtmGuiApp;
use crate::flags::paint_country_flag;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::media_source::MediaSource;
use crate::player::{PlayerSnapshot, PlayerState};
use crate::radio_state::RadioSubView;
use crate::state::AsyncState;

/// Render the Radio Explore sub-view (top tags + country grid with 20×15 SVG flags).
pub(crate) fn show_explore_view(
    ui: &mut egui::Ui,
    app: &mut YtmGuiApp,
    select_country_fn: fn(&mut YtmGuiApp, &str, bool),
) {
    ScrollArea::vertical()
        .id_salt("radio_explore_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(crate::fonts::semibold("Top Tags").strong());
            ui.add_space(4.0);
            match &app.radio.top_tags {
                AsyncState::Ready(tags) => {
                    let tags = tags.clone();
                    ui.horizontal_wrapped(|ui| {
                        for tag in tags.iter().take(24) {
                            let label = format!("{} ({})", tag.name, tag.station_count);
                            if ui.small_button(label).clicked() {
                                app.radio.tag_filter = Some(tag.name.clone());
                                app.radio.sub_view = RadioSubView::Country;
                            }
                        }
                    });
                }
                AsyncState::Loading(m) => {
                    ui.label(m);
                }
                AsyncState::Failed(e) => {
                    ui.colored_label(Color32::from_rgb(239, 68, 68), e);
                }
                AsyncState::Idle => {}
            }

            ui.add_space(12.0);
            ui.label(crate::fonts::semibold("Countries").strong());
            ui.add_space(4.0);
            if let AsyncState::Ready(countries) = &app.radio.countries {
                let countries = countries.clone();
                ui.horizontal_wrapped(|ui| {
                    for c in countries.iter().take(60) {
                        let resp = ui.horizontal(|ui| {
                            paint_country_flag(ui, &c.code);
                            ui.button(format!("{} ({})", c.name, c.station_count))
                        });
                        if resp.inner.clicked() {
                            app.radio.sub_view = RadioSubView::Country;
                            select_country_fn(app, &c.code, false);
                        }
                    }
                });
            }
        });
}

/// Bottom detail strip for the selected station showing live ICY `media_title` and status.
pub(crate) fn show_detail_strip(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    st: &RadioStation,
    snap: &PlayerSnapshot,
    app: &mut YtmGuiApp,
    play_fn: fn(RadioStation, &mut YtmGuiApp),
) {
    let is_active = matches!(
        snap.current_source.as_ref(),
        Some(MediaSource::Radio { stationuuid, .. }) if stationuuid == &st.stationuuid
    );
    ui.horizontal_wrapped(|ui| {
        paint_country_flag(ui, &st.countrycode);
        ui.strong(&st.name);
        if is_active {
            if let Some(icy) = snap.media_title.as_deref().filter(|s| !s.trim().is_empty()) {
                ui.separator();
                ui.label(
                    RichText::new(format!("{}: {icy}", tr(lang, Key::RadioNowPlaying))).italics(),
                );
            }
            if matches!(snap.state, PlayerState::Offline) {
                ui.colored_label(
                    Color32::from_rgb(239, 68, 68),
                    tr(lang, Key::RadioOfflineBadge),
                );
            }
        }
        if ui.small_button("Play").clicked() {
            play_fn(st.clone(), app);
        }
    });
}

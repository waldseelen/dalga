//! Radio Explore sub-view (top tags + country grid) and calm selected-station detail strip.

use eframe::egui::{self, FontId, RichText, ScrollArea};
use ytm_core::RadioStation;

use crate::app::YtmGuiApp;
use crate::flags::paint_country_flag;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::media_source::MediaSource;
use crate::notices::localize;
use crate::player::{PlayerSnapshot, PlayerState};
use crate::radio_state::RadioSubView;
use crate::state::{AsyncState, WorkerCmd};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;

/// Render the Radio Explore sub-view (top tags + country grid with SVG flags).
pub(crate) fn show_explore_view(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
    select_country_fn: fn(&mut YtmGuiApp, &str, bool),
) {
    let mut picked_tag: Option<String> = None;
    let mut picked_country: Option<String> = None;
    let mut retry_tags = false;

    ScrollArea::vertical()
        .id_salt("radio_explore_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(
                RichText::new(txt(lang, "Popüler etiketler", "Top tags"))
                    .font(FontId::new(
                        tokens::FONT_SECTION,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            );
            ui.add_space(tokens::SPACE_SM);
            match &app.radio.top_tags {
                AsyncState::Ready(tags) => {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing =
                            egui::vec2(tokens::GAP_BUTTONS, tokens::SPACE_XS);
                        for tag in tags.iter().take(24) {
                            let label = format!("{} ({})", tag.name, tag.station_count);
                            if buttons::quiet(ui, pal, None, &label, true).clicked() {
                                picked_tag = Some(tag.name.clone());
                            }
                        }
                    });
                }
                AsyncState::Loading(m) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(localize(lang, m)).color(pal.text_muted));
                    });
                }
                AsyncState::Failed(e) => {
                    ui.label(RichText::new(localize(lang, e)).color(pal.status_err));
                    ui.add_space(tokens::SPACE_XS);
                    retry_tags = buttons::secondary(
                        ui,
                        pal,
                        Some(Icon::Refresh),
                        txt(lang, "Yeniden dene", "Retry"),
                        true,
                    )
                    .clicked();
                }
                AsyncState::Idle => {}
            }

            ui.add_space(tokens::SPACE_2XL);
            ui.label(
                RichText::new(txt(lang, "Ülkeler", "Countries"))
                    .font(FontId::new(
                        tokens::FONT_SECTION,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            );
            ui.add_space(tokens::SPACE_SM);
            if let AsyncState::Ready(countries) = &app.radio.countries {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(tokens::SPACE_LG, tokens::SPACE_SM);
                    for c in countries.iter().take(60) {
                        let resp = ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
                            paint_country_flag(ui, &c.code);
                            buttons::quiet(
                                ui,
                                pal,
                                None,
                                &format!("{} ({})", c.name, c.station_count),
                                true,
                            )
                        });
                        if resp.inner.clicked() {
                            picked_country = Some(c.code.clone());
                        }
                    }
                });
            }
            ui.add_space(tokens::PLAYER_CLEARANCE);
        });

    if retry_tags {
        app.radio.top_tags = AsyncState::Loading(
            txt(lang, "Etiketler yükleniyor...", "Loading top tags...").to_string(),
        );
        let _ = app.cmd_tx.send(WorkerCmd::RadioLoadTopTags);
    }
    if let Some(tag) = picked_tag {
        app.radio.tag_filter = Some(tag);
        app.radio.sub_view = RadioSubView::Country;
    }
    if let Some(code) = picked_country {
        app.radio.sub_view = RadioSubView::Country;
        select_country_fn(app, &code, false);
    }
}

/// Compact bottom detail strip for the selected station (live ICY `media_title` and status).
pub(crate) fn show_detail_strip(
    ui: &mut egui::Ui,
    pal: &Palette,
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
        ui.spacing_mut().item_spacing.x = tokens::SPACE_MD;
        paint_country_flag(ui, &st.countrycode);
        ui.label(
            RichText::new(&st.name)
                .font(FontId::proportional(tokens::FONT_BODY))
                .color(if is_active {
                    pal.playing_accent
                } else {
                    pal.text_primary
                }),
        );
        if is_active {
            if let Some(icy) = snap.media_title.as_deref().filter(|s| !s.trim().is_empty()) {
                ui.label(
                    RichText::new(format!("· {icy}"))
                        .font(FontId::proportional(tokens::FONT_SMALL))
                        .color(pal.text_muted),
                );
            }
            if matches!(snap.state, PlayerState::Offline) {
                ui.label(
                    RichText::new(tr(lang, Key::RadioOfflineBadge))
                        .font(FontId::proportional(tokens::FONT_CAPTION))
                        .color(pal.status_err),
                );
            }
        } else if buttons::quiet(ui, pal, Some(Icon::Play), txt(lang, "Çal", "Play"), true)
            .clicked()
        {
            play_fn(st.clone(), app);
        }
    });
}

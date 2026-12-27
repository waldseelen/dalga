//! Header line and `…` options menu for the V2 lyrics panel.

use eframe::egui::{self, FontId};
use ytm_core::LyricsProvider;

use crate::gui_config::LyricsTextSize;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::lyrics_panel_model::source_key;
use crate::views::menu_layout;

const OFFSET_STEPS_MS: [i64; 4] = [-500, -100, 100, 500];

/// Actions emitted by the compact lyrics header line and its `…` menu.
#[derive(Default)]
pub(super) struct HeaderOutcome {
    pub(super) resume: bool,
    pub(super) reload: bool,
    pub(super) copy: bool,
    /// `Some(None)` resets pin to Auto; `Some(Some(p))` pins `p`.
    pub(super) set_pin: Option<Option<LyricsProvider>>,
    pub(super) set_offset: Option<i64>,
    pub(super) set_text_size: Option<LyricsTextSize>,
}

/// Inputs to [`show_header_line`].
pub(super) struct HeaderInput<'a> {
    pub(super) lang: ResolvedLang,
    pub(super) pal: &'a Palette,
    pub(super) has_track: bool,
    pub(super) is_radio: bool,
    pub(super) source: Option<LyricsProvider>,
    pub(super) pinned: Option<LyricsProvider>,
    pub(super) candidates: &'a [LyricsProvider],
    pub(super) show_resume: bool,
    pub(super) show_timing: bool,
    pub(super) offset_ms: i64,
    pub(super) text_size: LyricsTextSize,
    pub(super) can_copy: bool,
}

/// Single calm header line: source name on the left; optional Resume + `…` menu on the right.
pub(super) fn show_header_line(ui: &mut egui::Ui, input: HeaderInput<'_>) -> HeaderOutcome {
    let mut out = HeaderOutcome::default();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
        if let Some(provider) = input.source {
            let label = tr(input.lang, source_key(provider));
            let text = if input.pinned == Some(provider) {
                format!("{label} · {}", txt(input.lang, "sabit", "pinned"))
            } else {
                label.to_string()
            };
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .font(FontId::proportional(tokens::FONT_SMALL))
                        .color(input.pal.text_subtle),
                )
                .truncate(),
            );
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
            let more_resp = buttons::icon_button(
                ui,
                input.pal,
                Icon::More,
                txt(input.lang, "Söz seçenekleri", "Lyrics options"),
                false,
                true,
            );
            let popup_id = ui.make_persistent_id("lyrics_options_menu");
            if more_resp.clicked() {
                ui.memory_mut(|m| m.toggle_popup(popup_id));
            }
            egui::popup_below_widget(
                ui,
                popup_id,
                &more_resp,
                egui::PopupCloseBehavior::CloseOnClickOutside,
                |ui| {
                    ui.set_min_width(220.0);
                    menu_layout::scroll(ui, |ui| {
                        render_options_menu(ui, &input, &mut out);
                    });
                },
            );

            if input.show_resume
                && buttons::quiet(
                    ui,
                    input.pal,
                    Some(Icon::ArrowDown),
                    txt(input.lang, "Devam et", "Resume"),
                    true,
                )
                .clicked()
            {
                out.resume = true;
            }
        });
    });
    out
}

fn render_options_menu(ui: &mut egui::Ui, input: &HeaderInput<'_>, out: &mut HeaderOutcome) {
    let lang = input.lang;

    menu_layout::section(ui, txt(lang, "Kaynak", "Source"), |ui| {
        if input.candidates.is_empty() {
            ui.label(
                egui::RichText::new(txt(lang, "Kaynak yok", "No sources yet"))
                    .size(tokens::FONT_SMALL)
                    .color(input.pal.text_subtle),
            );
        } else {
            if ui
                .selectable_label(input.pinned.is_none(), txt(lang, "Otomatik", "Auto"))
                .clicked()
            {
                out.set_pin = Some(None);
                ui.memory_mut(|m| m.close_popup());
            }
            for &provider in input.candidates {
                let selected = input.pinned == Some(provider);
                if ui
                    .selectable_label(selected, tr(lang, source_key(provider)))
                    .clicked()
                {
                    out.set_pin = Some(Some(provider));
                    ui.memory_mut(|m| m.close_popup());
                }
            }
            if let Some(pin) = input.pinned
                && !input.candidates.contains(&pin)
            {
                let label = format!(
                    "{} ({})",
                    tr(lang, source_key(pin)),
                    txt(lang, "yok", "unavailable")
                );
                let _ = ui.add_enabled(false, egui::Button::new(label).selected(true));
            }
        }
    });

    if input.show_timing {
        menu_layout::section(
            ui,
            format!("{} ({:+} ms)", tr(lang, Key::LyricsTiming), input.offset_ms),
            |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {:+} ms",
                        tr(lang, Key::LyricsTiming),
                        input.offset_ms
                    ))
                    .size(tokens::FONT_SMALL)
                    .color(input.pal.text_muted),
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
                    for step in OFFSET_STEPS_MS {
                        if ui.small_button(format!("{step:+}")).clicked() {
                            out.set_offset = Some(ytm_store::clamp_offset_ms(
                                input.offset_ms.saturating_add(step),
                            ));
                        }
                    }
                });
                if ui
                    .add_enabled(
                        input.offset_ms != 0,
                        egui::Button::new(tr(lang, Key::LyricsTimingReset)),
                    )
                    .clicked()
                {
                    out.set_offset = Some(0);
                }
            },
        );
    }

    menu_layout::section(ui, txt(lang, "Yazı boyutu", "Text size"), |ui| {
        for size in LyricsTextSize::ALL {
            if ui
                .selectable_label(input.text_size == size, size.label(lang))
                .clicked()
            {
                out.set_text_size = Some(size);
                ui.memory_mut(|m| m.close_popup());
            }
        }
    });

    ui.separator();

    if ui
        .add_enabled(
            input.can_copy,
            egui::Button::new(txt(lang, "Sözleri kopyala", "Copy lyrics")),
        )
        .clicked()
    {
        out.copy = true;
        ui.memory_mut(|m| m.close_popup());
    }

    if ui
        .add_enabled(
            input.has_track && !input.is_radio,
            egui::Button::new(tr(lang, Key::LyricsReload)),
        )
        .clicked()
    {
        out.reload = true;
        ui.memory_mut(|m| m.close_popup());
    }
}

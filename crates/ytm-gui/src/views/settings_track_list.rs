//! Appearance → Track list settings (V11): edits `gui_config.inspect_columns` with a live
//! preview rendered by the real `views::track_row::track_row` component.

use eframe::egui::{self, CornerRadius, FontId, Margin, Stroke};

use crate::i18n::{ResolvedLang, txt};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::inspect_columns::{ColumnPreferences, TableColumnId};
use crate::views::track_row::{RowPlayState, TrackRowInput, track_row};

/// Render track-list field switches and a live preview built from [`track_row`].
pub(crate) fn render_track_list_settings(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    prefs: &mut ColumnPreferences,
) {
    ui.add_space(tokens::SPACE_MD);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(txt(lang, "Şarkı listesi", "Track list"))
                .font(FontId::new(
                    tokens::FONT_BODY,
                    crate::fonts::semibold_family(),
                ))
                .color(pal.text_primary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if buttons::quiet(
                ui,
                pal,
                None,
                txt(lang, "Varsayılana sıfırla", "Reset defaults"),
                true,
            )
            .clicked()
            {
                prefs.reset_default();
            }
        });
    });
    ui.add(
        egui::Label::new(
            egui::RichText::new(txt(
                lang,
                "Şarkı satırlarında gösterilen alanları ve satır yoğunluğunu seçin.",
                "Choose which fields appear on each track row and toggle compact spacing.",
            ))
            .font(FontId::proportional(tokens::FONT_SMALL))
            .color(pal.text_subtle),
        )
        .wrap(),
    );
    ui.add_space(tokens::SPACE_SM);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XL;
        if ui
            .checkbox(&mut prefs.cover, txt(lang, "Kapak", "Cover"))
            .changed()
        {
            prefs.v2_schema = true;
        }
        for col in [
            TableColumnId::Artist,
            TableColumnId::Album,
            TableColumnId::Duration,
            TableColumnId::Type,
            TableColumnId::Status,
        ] {
            let mut vis = prefs.is_visible(col);
            if ui.checkbox(&mut vis, col.label(lang)).changed() {
                prefs.toggle(col);
            }
        }
        if ui
            .checkbox(&mut prefs.track_id, txt(lang, "Parça kimliği", "Track ID"))
            .changed()
        {
            prefs.v2_schema = true;
        }
        if ui
            .checkbox(
                &mut prefs.compact,
                txt(lang, "Sıkışık satırlar", "Compact rows"),
            )
            .changed()
        {
            prefs.v2_schema = true;
        }
    });

    ui.add_space(tokens::SPACE_MD);
    render_live_preview(ui, lang, pal, prefs);
}

fn render_live_preview(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    prefs: &ColumnPreferences,
) {
    let fields = prefs.to_track_row_fields();
    egui::Frame::NONE
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(tokens::RADIUS_CARD))
        .inner_margin(Margin::symmetric(
            tokens::SPACE_MD as i8,
            tokens::SPACE_SM as i8,
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let artists_a = ["Daft Punk"];
            let artists_b = ["Barış Manço"];
            let rows = [
                TrackRowInput {
                    id: egui::Id::new("settings_preview_row_0"),
                    number: Some(1),
                    artwork: None,
                    title: "Instant Crush",
                    artists: &artists_a,
                    album: Some("Random Access Memories"),
                    duration: Some("5:37"),
                    media_type: Some("ATV"),
                    track_id: Some("O9MvdMqKvpU"),
                    play_state: RowPlayState::Playing,
                    unavailable: false,
                    selected: false,
                    fields,
                },
                TrackRowInput {
                    id: egui::Id::new("settings_preview_row_1"),
                    number: Some(2),
                    artwork: None,
                    title: txt(lang, "Gülpembe", "Gülpembe"),
                    artists: &artists_b,
                    album: Some("Sözüm Meclisten Dışarı"),
                    duration: Some("5:04"),
                    media_type: Some("OMV"),
                    track_id: Some("dQw4w9WgXcQ"),
                    play_state: RowPlayState::Idle,
                    unavailable: true,
                    selected: false,
                    fields,
                },
            ];
            for row in &rows {
                let _ = track_row(ui, pal, lang, row);
            }
        });
}

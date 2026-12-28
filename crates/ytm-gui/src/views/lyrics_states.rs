//! Calm designed empty, loading, instrumental, radio, offline, and not-found lyrics states.

use eframe::egui::{self, FontId, Vec2};
use ytm_core::LyricsProvider;

use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::{Icon, paint_icon};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::lyrics_panel_model::source_key;

fn centered_state(
    ui: &mut egui::Ui,
    pal: &Palette,
    icon: Icon,
    title: &str,
    body: Option<&str>,
    extra: impl FnOnce(&mut egui::Ui),
) {
    let top_pad = (ui.available_height() * 0.18).clamp(tokens::SPACE_XL, 72.0);
    ui.add_space(top_pad);
    ui.vertical_centered(|ui| {
        paint_icon(ui, icon, tokens::ICON_LG, pal.text_subtle);
        ui.add_space(tokens::SPACE_MD);
        ui.add(
            egui::Label::new(
                egui::RichText::new(title)
                    .font(FontId::proportional(tokens::FONT_BODY))
                    .color(pal.text_primary),
            )
            .wrap(),
        );
        if let Some(detail) = body {
            ui.add_space(tokens::SPACE_XS);
            wrapped_center(ui, detail, tokens::FONT_SMALL, pal.text_muted);
        }
        extra(ui);
    });
}

fn wrapped_center(ui: &mut egui::Ui, text: &str, size: f32, color: egui::Color32) {
    let max_w = ui.available_width().min(360.0);
    ui.allocate_ui_with_layout(
        Vec2::new(max_w, 0.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .font(FontId::proportional(size))
                        .color(color),
                )
                .wrap(),
            );
        },
    );
}

pub(super) fn show_no_track(ui: &mut egui::Ui, pal: &Palette, lang: ResolvedLang) {
    centered_state(
        ui,
        pal,
        Icon::Mic,
        tr(lang, Key::LyricsPlayToFetch),
        None,
        |_| {},
    );
}

pub(super) fn show_radio(ui: &mut egui::Ui, pal: &Palette, lang: ResolvedLang) {
    centered_state(
        ui,
        pal,
        Icon::Radio,
        txt(
            lang,
            "Radyo için şarkı sözü yok",
            "No lyrics for live radio",
        ),
        Some(txt(
            lang,
            "Canlı yayın akışları için şarkı sözü aranmaz.",
            "Lyrics aren't fetched for live streams.",
        )),
        |_| {},
    );
}

pub(super) fn show_loading(ui: &mut egui::Ui, pal: &Palette, lang: ResolvedLang) {
    let top_pad = (ui.available_height() * 0.20).clamp(tokens::SPACE_XL, 72.0);
    ui.add_space(top_pad);
    ui.vertical_centered(|ui| {
        ui.spinner();
        ui.add_space(tokens::SPACE_SM);
        wrapped_center(
            ui,
            tr(lang, Key::LyricsLoading),
            tokens::FONT_SMALL,
            pal.text_muted,
        );
    });
}

pub(super) fn show_instrumental(ui: &mut egui::Ui, pal: &Palette, lang: ResolvedLang) {
    centered_state(
        ui,
        pal,
        Icon::Music,
        tr(lang, Key::LyricsInstrumental),
        Some(txt(
            lang,
            "Bu parçada vokal yok.",
            "This track has no vocals.",
        )),
        |_| {},
    );
}

pub(super) fn show_offline(ui: &mut egui::Ui, pal: &Palette, lang: ResolvedLang) -> bool {
    let mut reload = false;
    centered_state(
        ui,
        pal,
        Icon::Globe,
        txt(lang, "Çevrimdışı", "Offline"),
        Some(txt(
            lang,
            "İnternet bağlantısı yok. Çevrimiçi söz kaynaklarına ulaşılamadı; varsa yerel .lrc dosyası kullanılabilir.",
            "No internet connection. Online lyrics sources couldn't be reached; local .lrc files still work.",
        )),
        |ui| {
            ui.add_space(tokens::SPACE_LG);
            reload = buttons::secondary(
                ui,
                pal,
                Some(Icon::Refresh),
                tr(lang, Key::LyricsReload),
                true,
            )
            .clicked();
        },
    );
    reload
}

pub(super) fn show_not_found(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    tried: &[LyricsProvider],
    lyrics_key: Option<&str>,
    error_detail: Option<&str>,
) -> bool {
    let mut reload = false;
    let tried_line = if tried.is_empty() {
        None
    } else {
        let names = tried
            .iter()
            .map(|&p| tr(lang, source_key(p)))
            .collect::<Vec<_>>()
            .join(", ");
        Some(format!("{}: {names}", txt(lang, "Denenen", "Tried")))
    };
    let local_file = lyrics_key
        .and_then(|key| key.strip_prefix("file:"))
        .and_then(|path| std::path::Path::new(path).file_stem()?.to_str());
    let file_hint = match lyrics_key {
        _ if local_file.is_some() => format!(
            "{} {}.lrc {}",
            txt(lang, "Şarkının yanına", "Put"),
            local_file.unwrap_or_default(),
            txt(
                lang,
                "(veya .ttml) dosyası koyup yeniden yükleyin.",
                "(or .ttml) next to the song file, then reload."
            )
        ),
        Some(id) => format!(
            "{} lyrics/{id}.lrc {}",
            txt(lang, "Kendi söz dosyanızı", "Add your own file at"),
            txt(
                lang,
                "(veya .ttml) konumuna ekleyip yeniden yükleyin.",
                "(or .ttml) in Dalga's data folder, then reload."
            )
        ),
        None => txt(
            lang,
            "Kendi .lrc veya .ttml dosyanızı Dalga veri klasöründeki lyrics/ içine ekleyebilirsiniz.",
            "You can add your own .lrc or .ttml file in the lyrics/ folder inside Dalga's data folder.",
        )
        .to_string(),
    };
    centered_state(
        ui,
        pal,
        Icon::Mic,
        txt(lang, "Şarkı sözü bulunamadı", "No lyrics found"),
        tried_line.as_deref(),
        |ui| {
            if let Some(err) = error_detail {
                ui.add_space(tokens::SPACE_XS);
                wrapped_center(
                    ui,
                    &crate::notices::localize(lang, err),
                    tokens::FONT_CAPTION,
                    pal.text_subtle,
                );
            }
            ui.add_space(tokens::SPACE_SM);
            wrapped_center(ui, &file_hint, tokens::FONT_SMALL, pal.text_subtle);
            ui.add_space(tokens::SPACE_LG);
            reload = buttons::secondary(
                ui,
                pal,
                Some(Icon::Refresh),
                tr(lang, Key::LyricsReload),
                true,
            )
            .clicked();
        },
    );
    reload
}

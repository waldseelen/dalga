use std::sync::mpsc;

use eframe::egui::{self, Pos2, Rect, Vec2};

use super::settings_track_list::render_track_list_settings;
use super::*;
use crate::contracts::{AccentPalette, ThemeMode};
use crate::i18n::{Key, ResolvedLang, tr};
use crate::state::GuiAppConfig;
use crate::theme::Palette;
use crate::views::inspect_columns::TableColumnId;

fn setup_ctx(font_scale: f32) -> egui::Context {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, font_scale);
    ctx
}

fn collect_texts(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_string(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Vec(all) => all.iter().for_each(|s| collect_texts(s, out)),
        _ => {}
    }
}

fn count_filled_primaries(shapes: &[egui::epaint::ClippedShape], pal: &Palette) -> usize {
    fn walk(shape: &egui::Shape, pal: &Palette, count: &mut usize) {
        match shape {
            egui::Shape::Rect(r) => {
                if r.fill == pal.primary_btn_bg
                    && (r.rect.height() - tokens::PRIMARY_BTN_H).abs() < 1.5
                {
                    *count += 1;
                }
            }
            egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, pal, count)),
            _ => {}
        }
    }
    let mut count = 0;
    for s in shapes {
        walk(&s.shape, pal, &mut count);
    }
    count
}

#[test]
fn settings_renders_all_existing_fields_and_one_primary_button() {
    let ctx = setup_ctx(1.0);
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let mut cfg = GuiAppConfig::default();
    let (tx, _rx) = mpsc::channel();
    let mut open_mode_picker = false;
    let mut ui_scale = 1.0;

    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 3600.0))),
        ..Default::default()
    };
    let out = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            show(
                ui,
                ResolvedLang::En,
                &pal,
                &mut cfg,
                &tx,
                &mut open_mode_picker,
                &mut ui_scale,
            );
        });
    });
    assert_eq!(count_filled_primaries(&out.shapes, &pal), 1);

    let mut texts = Vec::new();
    for s in &out.shapes {
        collect_texts(&s.shape, &mut texts);
    }
    let all: String = texts
        .iter()
        .map(|(t, _)| t.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    let all_flat = all.replace('\n', " ");
    for expected in [
        tr(ResolvedLang::En, Key::SettingsAppMode),
        tr(ResolvedLang::En, Key::SettingsSafetyHeading),
        tr(ResolvedLang::En, Key::SettingsAutoRefreshCookies),
        tr(ResolvedLang::En, Key::ThemeModeLabel),
        tr(ResolvedLang::En, Key::SettingsUiScale),
        tr(ResolvedLang::En, Key::SettingsLangLabel),
        tr(ResolvedLang::En, Key::AccentLabel),
        tr(ResolvedLang::En, Key::DynamicAccentLabel),
        tr(ResolvedLang::En, Key::SettingsReducedMotion),
        tr(ResolvedLang::En, Key::SettingsGreetingsToggle),
        tr(ResolvedLang::En, Key::SettingsTickerSpeed),
        tr(ResolvedLang::En, Key::SettingsTrayEnabled),
        tr(ResolvedLang::En, Key::SettingsCloseAction),
        tr(ResolvedLang::En, Key::MiniPlayerOpacityIdle),
        "Mini player lyrics",
        tr(ResolvedLang::En, Key::SettingsBrowserLabel),
        tr(ResolvedLang::En, Key::SettingsAllowLanStreams),
        tr(ResolvedLang::En, Key::SettingsFastMode),
        tr(ResolvedLang::En, Key::SettingsDeezerFallback),
        tr(ResolvedLang::En, Key::SettingsListenBrainzFallback),
        tr(ResolvedLang::En, Key::SettingsLastfmKey),
        tr(ResolvedLang::En, Key::SettingsProtocolHeading),
        tr(ResolvedLang::En, Key::SettingsMaintDirLabel),
        tr(ResolvedLang::En, Key::SettingsVersionLabel),
        tr(ResolvedLang::En, Key::SettingsShortcutsHeading),
        tr(ResolvedLang::En, Key::DlSystemCheckBtn),
        "Save",
        "Track list",
        "High contrast",
        "Font scale",
        "Notifications",
    ] {
        assert!(
            all_flat.contains(expected),
            "missing settings field: {expected}"
        );
    }
}

#[test]
fn settings_controls_mutate_config_fields() {
    let ctx = setup_ctx(1.0);
    let pal = Palette::resolve(ThemeMode::Dark, true, AccentPalette::Emerald, None);
    let mut cfg = GuiAppConfig::default();
    let (tx, _rx) = mpsc::channel();
    let mut open_mode_picker = false;
    let mut ui_scale = 1.0;
    let size = Vec2::new(900.0, 2400.0);

    let out = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(
                    ui,
                    ResolvedLang::En,
                    &pal,
                    &mut cfg,
                    &tx,
                    &mut open_mode_picker,
                    &mut ui_scale,
                );
            });
        },
    );

    let mut texts = Vec::new();
    for s in &out.shapes {
        collect_texts(&s.shape, &mut texts);
    }
    let change_pos = texts
        .iter()
        .find(|(t, _)| t == tr(ResolvedLang::En, Key::SettingsAppModeChange))
        .expect("change mode button")
        .1
        .center();
    let scale_pos = texts
        .iter()
        .find(|(t, _)| t == "125%")
        .expect("125% scale button")
        .1
        .center();

    let click = |pos: Pos2| egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events: vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        ..Default::default()
    };

    let _ = ctx.run(click(change_pos), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            show(
                ui,
                ResolvedLang::En,
                &pal,
                &mut cfg,
                &tx,
                &mut open_mode_picker,
                &mut ui_scale,
            );
        });
    });
    assert!(open_mode_picker, "Change button must open mode picker");

    let _ = ctx.run(click(scale_pos), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            show(
                ui,
                ResolvedLang::En,
                &pal,
                &mut cfg,
                &tx,
                &mut open_mode_picker,
                &mut ui_scale,
            );
        });
    });
    assert!(
        (ui_scale - 1.25).abs() < 0.01,
        "125% button must update ui_scale"
    );
}

#[test]
fn track_list_live_preview_follows_switches() {
    let ctx = setup_ctx(1.0);
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let mut cfg = GuiAppConfig::default();

    let render =
        |prefs: &mut crate::views::inspect_columns::ColumnPreferences| -> Vec<(String, Rect)> {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(820.0, 400.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        render_track_list_settings(ui, ResolvedLang::En, &pal, prefs);
                    });
                },
            );
            let mut texts = Vec::new();
            for s in &out.shapes {
                collect_texts(&s.shape, &mut texts);
            }
            texts
        };

    let base = render(&mut cfg.inspect_columns);
    assert!(base.iter().any(|(t, _)| t == "Daft Punk"));
    assert!(base.iter().any(|(t, _)| t == "Random Access Memories"));
    assert!(base.iter().any(|(t, _)| t == "5:37"));
    assert!(!base.iter().any(|(t, _)| t == "ATV"));
    assert!(!base.iter().any(|(t, _)| t == "O9MvdMqKvpU"));
    assert!(!base.iter().any(|(t, _)| t == "Available"));

    cfg.inspect_columns.toggle(TableColumnId::Type);
    cfg.inspect_columns.toggle(TableColumnId::Status);
    cfg.inspect_columns.track_id = true;
    cfg.inspect_columns.toggle(TableColumnId::Album);
    cfg.inspect_columns.toggle(TableColumnId::Duration);
    cfg.inspect_columns.compact = true;

    let updated = render(&mut cfg.inspect_columns);
    assert!(updated.iter().any(|(t, _)| t == "ATV"));
    assert!(updated.iter().any(|(t, _)| t == "O9MvdMqKvpU"));
    assert!(updated.iter().any(|(t, _)| t == "Available"));
    assert!(!updated.iter().any(|(t, _)| t == "Random Access Memories"));
    assert!(!updated.iter().any(|(t, _)| t == "5:37"));
}

#[test]
fn settings_turkish_125_percent_fits_inside_560x480() {
    let ctx = setup_ctx(1.25);
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let mut cfg = GuiAppConfig::default();
    let (tx, _rx) = mpsc::channel();
    let mut open_mode_picker = false;
    let mut ui_scale = 1.25;
    let size = Vec2::new(560.0, 480.0);

    let out = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(
                    ui,
                    ResolvedLang::Tr,
                    &pal,
                    &mut cfg,
                    &tx,
                    &mut open_mode_picker,
                    &mut ui_scale,
                );
            });
        },
    );

    let mut texts = Vec::new();
    for s in &out.shapes {
        collect_texts(&s.shape, &mut texts);
    }
    for (text, rect) in texts {
        assert!(
            rect.right() <= size.x + 2.0,
            "Settings TR 125% overflowed right edge: '{text}' right={} > {}",
            rect.right(),
            size.x
        );
    }
}

#[test]
fn settings_texts_never_overlap_at_any_width() {
    for (w, lang) in [
        (1100.0, ResolvedLang::En),
        (1100.0, ResolvedLang::Tr),
        (700.0, ResolvedLang::Tr),
        (528.0, ResolvedLang::Tr),
    ] {
        let ctx = setup_ctx(1.0);
        let pal = Palette::ultra_dark(AccentPalette::Emerald);
        let mut cfg = GuiAppConfig::default();
        let (tx, _rx) = mpsc::channel();
        let (mut picker, mut scale) = (false, 1.0);
        // Tall enough that every section is laid out and painted.
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 6000.0))),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(ui, lang, &pal, &mut cfg, &tx, &mut picker, &mut scale);
            });
        });
        let mut texts = Vec::new();
        for s in &out.shapes {
            collect_texts(&s.shape, &mut texts);
        }
        texts.retain(|(t, _)| !t.trim().is_empty());
        for (i, (a, ra)) in texts.iter().enumerate() {
            for (b, rb) in &texts[i + 1..] {
                let hit = ra.intersect(*rb);
                assert!(
                    hit.width() <= 2.0 || hit.height() <= 3.0,
                    "{lang:?} at {w}: {a:?} {ra:?} overlaps {b:?} {rb:?}"
                );
            }
        }
    }
}

use eframe::egui::Color32;

use super::*;
use crate::contracts::AccentPalette;
use crate::theme::Palette;

#[test]
fn dominant_accent_extracts_stable_hue_and_rejects_grayscale() {
    let mut blue_img = Vec::with_capacity(16 * 16 * 4);
    for _ in 0..(16 * 16) {
        blue_img.extend_from_slice(&[35, 115, 225, 255]);
    }
    let col = extract_dominant_accent_rgba(&blue_img, 16, 16).expect("dominant blue");
    assert!(col.b() > col.r() && col.b() > col.g());

    let mut gray_img = Vec::with_capacity(8 * 8 * 4);
    for _ in 0..(8 * 8) {
        gray_img.extend_from_slice(&[90, 90, 90, 255]);
    }
    assert!(extract_dominant_accent_rgba(&gray_img, 8, 8).is_none());
}

#[test]
fn tune_accent_for_pale_dark_and_saturated_accents_meets_wcag() {
    let samples = [
        ("pale_yellow", Color32::from_rgb(252, 248, 200)),
        ("pale_cyan", Color32::from_rgb(210, 248, 255)),
        ("pale_pink", Color32::from_rgb(255, 220, 232)),
        ("dark_navy", Color32::from_rgb(8, 12, 48)),
        ("dark_maroon", Color32::from_rgb(42, 4, 12)),
        ("dark_forest", Color32::from_rgb(4, 32, 16)),
        ("sat_blue", Color32::from_rgb(0, 0, 255)),
        ("sat_red", Color32::from_rgb(255, 0, 0)),
        ("sat_green", Color32::from_rgb(0, 255, 0)),
        ("sat_yellow", Color32::from_rgb(255, 255, 0)),
        ("sat_magenta", Color32::from_rgb(255, 0, 255)),
        ("v2_coral_dark", Color32::from_rgb(232, 112, 90)),
        ("v2_coral_light", Color32::from_rgb(184, 67, 46)),
    ];

    for dark in [true, false] {
        for (name, raw) in samples {
            let pal = Palette::resolve(
                if dark {
                    crate::contracts::ThemeMode::Dark
                } else {
                    crate::contracts::ThemeMode::Light
                },
                dark,
                AccentPalette::Emerald,
                Some(raw),
            );
            let fg_ratio = contrast_ratio(pal.playing_accent, pal.playing_accent_fg);
            assert!(
                fg_ratio >= 4.5,
                "{name} dark={dark}: playing_accent_fg {fg_ratio:.2} < 4.5"
            );
            for (sname, bg) in [
                ("canvas", pal.bg_canvas),
                ("panel", pal.bg_panel),
                ("elevated", pal.bg_elevated),
                ("floating", pal.bg_floating),
                ("hover", pal.bg_hover),
                ("selection", pal.selection_bg),
            ] {
                let ratio = contrast_ratio(pal.playing_accent, bg);
                assert!(
                    ratio >= 4.5,
                    "{name} dark={dark} on {sname}: playing_accent {ratio:.2} < 4.5"
                );
            }
        }
    }
}

#[test]
fn tune_accent_full_hue_sweep_keeps_text_and_mark_contrast() {
    for dark in [true, false] {
        for step in 0..36 {
            let hue = f64::from(step) / 36.0;
            let raw = hsl_to_rgb(hue, 1.0, 0.5);
            let (accent, _, ink) = tune_accent_for_mode(raw, dark);
            assert!(
                contrast_ratio(accent, ink) >= 4.5,
                "hue={hue:.2} dark={dark}: ink contrast < 4.5"
            );
            let pal = if dark {
                Palette::ultra_dark(AccentPalette::Emerald)
            } else {
                Palette::light(AccentPalette::Emerald)
            };
            for bg in [
                pal.bg_canvas,
                pal.bg_floating,
                pal.bg_hover,
                pal.selection_bg,
            ] {
                let ratio = contrast_ratio(accent, bg);
                assert!(
                    ratio >= 4.5,
                    "hue={hue:.2} dark={dark}: accent {ratio:.2} < 4.5"
                );
            }
        }
    }
}

#[test]
fn all_palettes_meet_wcag_aa_contrast_on_every_surface() {
    for dark in [true, false] {
        for accent in AccentPalette::ALL {
            let pal = if dark {
                Palette::ultra_dark(accent)
            } else {
                Palette::light(accent)
            };
            let surfaces = [
                ("canvas", pal.bg_canvas),
                ("panel", pal.bg_panel),
                ("elevated", pal.bg_elevated),
                ("floating", pal.bg_floating),
                ("hover", pal.bg_hover),
                ("selection", pal.selection_bg),
            ];
            for (name, bg) in surfaces {
                for (tier, fg) in [
                    ("primary", pal.text_primary),
                    ("muted", pal.text_muted),
                    ("subtle", pal.text_subtle),
                ] {
                    let ratio = contrast_ratio(fg, bg);
                    assert!(
                        ratio >= 4.5,
                        "{tier} contrast {ratio:.2} < 4.5 on {name} (dark={dark}, accent={accent:?})"
                    );
                }
            }
            let primary_btn = contrast_ratio(pal.primary_btn_bg, pal.primary_btn_fg);
            assert!(
                primary_btn >= 4.5,
                "primary button contrast {primary_btn:.2} < 4.5 (dark={dark})"
            );
            let playing_btn = contrast_ratio(pal.playing_accent_fg, pal.playing_accent);
            assert!(
                playing_btn >= 4.5,
                "playing accent text contrast {playing_btn:.2} < 4.5 (dark={dark}, accent={accent:?})"
            );
            for (name, bg) in surfaces {
                let mark = contrast_ratio(pal.selection_border, bg);
                assert!(
                    mark >= 3.0,
                    "selection_border contrast {mark:.2} < 3.0 on {name} (dark={dark})"
                );
                let playing_mark = contrast_ratio(pal.playing_accent, bg);
                assert!(
                    playing_mark >= 3.0,
                    "playing_accent mark contrast {playing_mark:.2} < 3.0 on {name} (dark={dark}, accent={accent:?})"
                );
            }
        }
    }
}

/// Worst-case ratio table recorded in PROGRESS.md (`cargo test contrast_table -- --nocapture`).
#[test]
fn contrast_table_status_and_accent_meet_aa() {
    for dark in [true, false] {
        for accent in AccentPalette::ALL {
            let pal = if dark {
                Palette::ultra_dark(accent)
            } else {
                Palette::light(accent)
            };
            let surfaces = [
                pal.bg_canvas,
                pal.bg_panel,
                pal.bg_elevated,
                pal.bg_floating,
                pal.bg_hover,
            ];
            let worst = |fg: Color32| {
                surfaces
                    .iter()
                    .map(|bg| contrast_ratio(fg, *bg))
                    .fold(f64::INFINITY, f64::min)
            };
            let (ok, warn, err) = (
                worst(pal.status_ok),
                worst(pal.status_warn),
                worst(pal.status_err),
            );
            let (primary, muted, subtle) = (
                worst(pal.text_primary),
                worst(pal.text_muted),
                worst(pal.text_subtle),
            );
            let accent_ui = worst(pal.playing_accent);
            println!(
                "CONTRAST dark={dark} accent={accent:?} primary={primary:.2} muted={muted:.2} subtle={subtle:.2} ok={ok:.2} warn={warn:.2} err={err:.2} playing={accent_ui:.2}"
            );
            assert!(
                primary >= 4.5 && muted >= 4.5 && subtle >= 4.5,
                "text tiers on all surfaces"
            );
            for (name, ratio) in [("ok", ok), ("warn", warn), ("err", err)] {
                assert!(ratio >= 4.5, "status_{name} {ratio:.2} < 4.5 (dark={dark})");
            }
            assert!(
                accent_ui >= 4.5,
                "playing accent {accent_ui:.2} < 4.5 (dark={dark}, {accent:?})"
            );
        }
    }
}

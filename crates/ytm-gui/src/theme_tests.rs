use eframe::egui;

use super::*;

/// Applying the light palette from a dark context must style the light theme, not the dark one.
#[test]
fn apply_palette_styles_the_target_theme_not_the_active_one() {
    let ctx = egui::Context::default();
    apply_theme(&ctx, false, 1.0);
    let light = Palette::resolve(ThemeMode::Light, false, AccentPalette::Emerald, None);
    apply_palette(&ctx, &light, false, 1.0);

    let light_style = ctx.style_of(egui::Theme::Light);
    assert_eq!(light_style.spacing.button_padding, egui::vec2(10.0, 5.0));
    let size = |style: &egui::TextStyle| light_style.text_styles[style].size;
    assert!((size(&egui::TextStyle::Body) - crate::tokens::FONT_BODY).abs() < f32::EPSILON);
    assert!((size(&egui::TextStyle::Small) - crate::tokens::FONT_SMALL).abs() < f32::EPSILON);
    assert!(
        ctx.style_of(egui::Theme::Dark).visuals.dark_mode,
        "the dark theme's style was overwritten with light visuals"
    );
}

#[test]
fn v2_palette_roles_keep_controls_neutral_and_set_subtle_and_floating_tones() {
    let dark = Palette::resolve(
        ThemeMode::Dark,
        true,
        AccentPalette::Emerald,
        Some(Color32::from_rgb(232, 112, 90)),
    );
    assert_eq!(dark.text_subtle, Color32::from_rgb(142, 142, 153));
    assert_eq!(dark.bg_floating, Color32::from_rgb(25, 25, 32));
    assert_eq!(dark.primary_btn_bg, Color32::from_rgb(255, 255, 255));
    assert_eq!(dark.primary_btn_fg, Color32::from_rgb(9, 9, 11));
    assert_eq!(dark.selection_bg.r(), dark.selection_bg.g());
    assert_ne!(dark.playing_accent, dark.primary_btn_bg);
    assert_eq!(dark.accent_selection, dark.selection_bg);

    let light = Palette::resolve(
        ThemeMode::Light,
        false,
        AccentPalette::Emerald,
        Some(Color32::from_rgb(184, 67, 46)),
    );
    assert_eq!(light.text_subtle, Color32::from_rgb(82, 82, 91));
    assert_eq!(light.bg_floating, Color32::from_rgb(244, 244, 247));
    assert_eq!(light.primary_btn_bg, Color32::from_rgb(9, 9, 11));
    assert_eq!(light.primary_btn_fg, Color32::from_rgb(255, 255, 255));
    assert_eq!(light.accent_selection, light.selection_bg);

    let ctx = egui::Context::default();
    apply_palette(&ctx, &dark, false, 1.0);
    let vis = &ctx.style_of(egui::Theme::Dark).visuals;
    assert_eq!(vis.selection.bg_fill, dark.selection_bg);
    assert_eq!(vis.selection.stroke.color, dark.selection_border);
    assert_eq!(vis.widgets.active.bg_fill, dark.selection_bg);
}

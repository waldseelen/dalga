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

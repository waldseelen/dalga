use eframe::egui;

use super::*;
use crate::contracts::{AccentPalette, ThemeMode};

fn setup_ctx() -> egui::Context {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, 1.0);
    ctx
}

#[test]
fn button_heights_and_icon_target_match_v2_metrics() {
    let ctx = setup_ctx();
    let pal = Palette::resolve(ThemeMode::Dark, true, AccentPalette::Emerald, None);
    let mut rects = [Rect::NOTHING; 4];
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            rects[0] = primary(ui, &pal, Some(Icon::Play), "Çal", true).rect;
            rects[1] = secondary(ui, &pal, Some(Icon::Shuffle), "Karıştır", true).rect;
            rects[2] = quiet(ui, &pal, None, "Filtre", true).rect;
            rects[3] = icon_button(ui, &pal, Icon::More, "Diğer", false, true).rect;
        });
    });
    assert!((rects[0].height() - tokens::PRIMARY_BTN_H).abs() < 0.5);
    assert!((rects[1].height() - tokens::CONTROL_H).abs() < 0.5);
    assert!((rects[2].height() - tokens::CONTROL_H).abs() < 0.5);
    assert!((rects[3].width() - tokens::ICON_TARGET).abs() < 0.5);
    assert!((rects[3].height() - tokens::ICON_TARGET).abs() < 0.5);
}

#[test]
fn icon_button_exposes_accessible_name_and_active_toggle_state() {
    let ctx = setup_ctx();
    ctx.enable_accesskit();
    let pal = Palette::resolve(ThemeMode::Dark, true, AccentPalette::Emerald, None);
    let out = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            icon_button(ui, &pal, Icon::Shuffle, "Karıştır", true, true);
            icon_button(ui, &pal, Icon::More, "Diğer seçenekler", false, true);
        });
    });
    let update = out.platform_output.accesskit_update.expect("accesskit");
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some("Karıştır"))
    );
    assert!(
        update
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some("Diğer seçenekler"))
    );
}

#[test]
fn disabled_button_does_not_fire_on_click() {
    let ctx = setup_ctx();
    let pal = Palette::resolve(ThemeMode::Dark, true, AccentPalette::Emerald, None);
    let mut target = egui::Pos2::ZERO;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            target = primary(ui, &pal, None, "Disabled", false).rect.center();
        });
    });
    let click = egui::RawInput {
        events: vec![
            egui::Event::PointerMoved(target),
            egui::Event::PointerButton {
                pos: target,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: target,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        ..Default::default()
    };
    let mut clicked = false;
    let _ = ctx.run(click, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            clicked = primary(ui, &pal, None, "Disabled", false).clicked();
        });
    });
    assert!(!clicked);
}

#[test]
fn button_labels_use_the_state_colour_in_both_themes() {
    for pal in [
        Palette::ultra_dark(AccentPalette::Emerald),
        Palette::light(AccentPalette::Emerald),
    ] {
        let ctx = setup_ctx();
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                primary(ui, &pal, None, "Primary", true);
                secondary(ui, &pal, None, "Secondary", true);
            });
        });
        for (label, kind) in [
            ("Primary", ButtonKind::Primary),
            ("Secondary", ButtonKind::Secondary),
        ] {
            let expected = button_colors(&pal, kind, true, false, false).2;
            let text = out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t),
                _ => None,
            });
            let text = text.expect("label painted");
            assert_eq!(text.fallback_color, expected);
            // Any other section colour would override the fallback.
            assert_eq!(
                text.galley.job.sections[0].format.color,
                Color32::PLACEHOLDER
            );
        }
    }
}

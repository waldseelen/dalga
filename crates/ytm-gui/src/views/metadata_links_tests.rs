use eframe::egui;

use super::*;
use crate::contracts::{AccentPalette, ThemeMode};

fn setup_ctx() -> egui::Context {
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, 1.0);
    ctx
}

#[test]
fn metadata_link_exposes_hyperlink_role_and_truncates_long_turkish_text() {
    let ctx = setup_ctx();
    ctx.enable_accesskit();
    let pal = Palette::resolve(ThemeMode::Dark, true, AccentPalette::Emerald, None);
    let long = "Çok Uzun Bir Şarkıcı Adı — ğĞüÜşŞıİöÖçÇ İle Birlikte";
    let mut link_rect = Rect::NOTHING;
    let out = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let style = LinkStyle::secondary(ui, &pal);
            link_rect = metadata_link(ui, egui::Id::new("ml_test"), long, 120.0, &style)
                .response
                .rect;
        });
    });
    assert!(link_rect.width() <= 121.0, "link overflowed: {link_rect:?}");
    let update = out.platform_output.accesskit_update.expect("accesskit");
    let found = update
        .nodes
        .iter()
        .any(|(_, n)| n.role() == egui::accesskit::Role::Link && n.label() == Some(long));
    assert!(
        found,
        "metadata link must expose Role::Link with full label"
    );
}

#[test]
fn metadata_link_activates_on_enter_when_focused() {
    let ctx = setup_ctx();
    let pal = Palette::resolve(ThemeMode::Dark, true, AccentPalette::Emerald, None);
    let id = egui::Id::new("ml_enter");

    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let style = LinkStyle::secondary(ui, &pal);
            metadata_link(ui, id, "King Crimson", 200.0, &style);
        });
        ctx.memory_mut(|m| m.request_focus(id));
    });

    let enter = egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let mut activated = false;
    let _ = ctx.run(enter, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let style = LinkStyle::secondary(ui, &pal);
            activated = metadata_link(ui, id, "King Crimson", 200.0, &style).activated;
        });
    });
    assert!(activated, "focused metadata link must activate on Enter");
}

#[test]
fn artist_links_returns_activated_index_and_stays_within_max_width() {
    let ctx = setup_ctx();
    let pal = Palette::resolve(ThemeMode::Light, false, AccentPalette::Emerald, None);
    let artists = ["Rehber", "Emre Aydın", "Çok Uzun Üçüncü Sanatçı Adı"];
    let mut second_pos = Pos2::ZERO;
    let rect = Rect::from_min_size(Pos2::new(16.0, 16.0), egui::vec2(260.0, 20.0));
    let salt = egui::Id::new("artists_test");

    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let style = LinkStyle::secondary(ui, &pal);
            let _ = artist_links_at(ui, rect, salt, &artists, &style);
            if let Some(r) = ctx.read_response(salt.with(("artist", 1))) {
                second_pos = r.rect.center();
            }
        });
    });
    assert_ne!(second_pos, Pos2::ZERO, "second artist link not laid out");

    let click = egui::RawInput {
        events: vec![
            egui::Event::PointerMoved(second_pos),
            egui::Event::PointerButton {
                pos: second_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: second_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        ..Default::default()
    };
    let mut picked = None;
    let _ = ctx.run(click, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let style = LinkStyle::secondary(ui, &pal);
            picked = artist_links_at(ui, rect, salt, &artists, &style);
        });
    });
    assert_eq!(picked, Some(1));
}

use std::collections::HashSet;

use super::*;

#[test]
fn every_icon_variant_maps_to_unique_valid_svg_and_rasterizes() {
    let mut uris = HashSet::new();
    for icon in Icon::ALL {
        assert!(uris.insert(icon.uri()), "duplicate URI for {icon:?}");
        let bytes = icon.svg_bytes();
        let text = std::str::from_utf8(bytes).expect("utf-8 svg");
        assert!(text.contains("<svg"), "{icon:?} missing <svg tag");
        let img =
            egui_extras::image::load_svg_bytes_with_size(bytes, Some(egui::SizeHint::Size(16, 16)))
                .expect("rasterize svg");
        assert_eq!(img.size, [16, 16]);
    }
}

/// Icons are drawn white and tinted at paint time; a stroke that resolves to black (for
/// example `currentColor`) multiplies to black and vanishes on dark surfaces (the Download
/// nav icon had this bug).
#[test]
fn every_icon_rasterizes_to_white_ink_so_tinting_stays_visible() {
    for icon in Icon::ALL {
        let img = egui_extras::image::load_svg_bytes_with_size(
            icon.svg_bytes(),
            Some(egui::SizeHint::Size(32, 32)),
        )
        .expect("rasterize svg");
        let (mut ink, mut dark_ink) = (0usize, 0usize);
        for px in &img.pixels {
            if px.a() >= 250 {
                ink += 1;
                if u16::from(px.r()) + u16::from(px.g()) + u16::from(px.b()) < 3 * 200 {
                    dark_ink += 1;
                }
            }
        }
        assert!(ink > 8, "{icon:?} draws nothing");
        assert_eq!(
            dark_ink, 0,
            "{icon:?} has dark ink and would vanish when tinted"
        );
    }
}

#[test]
fn icon_only_button_exposes_its_tooltip_as_accessible_label() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let out = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            icon_button(ui, Icon::Close, 14.0, true, "Close drawer");
        });
    });
    let update = out
        .platform_output
        .accesskit_update
        .expect("accesskit tree update");
    let labelled = update
        .nodes
        .iter()
        .any(|(_, node)| node.label() == Some("Close drawer"));
    assert!(labelled, "icon-only button must carry an AccessKit label");
}

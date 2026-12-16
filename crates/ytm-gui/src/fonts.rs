//! Bundled UI typeface (Inter Regular + SemiBold, SIL OFL 1.1; licence shipped as `assets/fonts/Inter-LICENSE.txt`).
//!
//! Inter leads the proportional family; egui's built-in fonts stay behind it as glyph fallbacks
//! (symbols, emoji, scripts Inter lacks) so multilingual track titles render no worse than before.
//! egui's `RichText::strong` only changes colour, so real weight comes from the named `semibold`
//! family: headings use it through `TextStyle::Heading`, other emphasis spots through [`semibold`].
//! Any context that lays out such text must run [`install`] first (egui panics on unbound names).
//!
//! Monospace keeps egui's default (Hack) for logs and diagnostics only; times and counters use
//! Inter, held still by `views::clock_label` where they tick.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, RichText};
use std::sync::{Arc, LazyLock};

const INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const INTER_NAME: &str = "Inter-Regular";
const SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
const SEMIBOLD_NAME: &str = "Inter-SemiBold";

/// Built once: naming a family allocates, and labels are rebuilt every frame.
static SEMIBOLD_FAMILY: LazyLock<FontFamily> =
    LazyLock::new(|| FontFamily::Name("semibold".into()));

/// The bundled SemiBold family.
#[must_use]
pub(crate) fn semibold_family() -> FontFamily {
    SEMIBOLD_FAMILY.clone()
}

/// Text in the SemiBold face; size and colour stay whatever the widget would use.
#[must_use]
pub(crate) fn semibold(text: impl Into<String>) -> RichText {
    RichText::new(text).family(semibold_family())
}

/// Egui font set with Inter first in the proportional and semibold families.
#[must_use]
pub(crate) fn font_definitions() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    defs.font_data.insert(
        INTER_NAME.to_owned(),
        Arc::new(FontData::from_static(INTER_REGULAR)),
    );
    defs.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, INTER_NAME.to_owned());
    defs.font_data.insert(
        SEMIBOLD_NAME.to_owned(),
        Arc::new(FontData::from_static(SEMIBOLD)),
    );
    // Same fallbacks as proportional (Regular included), behind SemiBold.
    let mut semibold = defs.families[&FontFamily::Proportional].clone();
    semibold.insert(0, SEMIBOLD_NAME.to_owned());
    defs.families.insert(semibold_family(), semibold);
    defs
}

/// Install the bundled typeface once at startup.
pub(crate) fn install(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inter_leads_proportional_and_defaults_remain_as_fallbacks() {
        let defs = font_definitions();
        let prop = &defs.families[&FontFamily::Proportional];
        assert_eq!(prop[0], INTER_NAME);
        assert!(prop.len() > 1, "egui default fonts must stay as fallbacks");
        assert!(
            !defs.families[&FontFamily::Monospace]
                .iter()
                .any(|n| n == INTER_NAME),
            "monospace (logs/diagnostics) must keep its fixed-pitch default"
        );
    }

    #[test]
    fn inter_alone_covers_turkish_letters() {
        let mut defs = font_definitions();
        defs.families
            .insert(FontFamily::Proportional, vec![INTER_NAME.to_owned()]);
        let ctx = egui::Context::default();
        ctx.set_fonts(defs);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let id = egui::FontId::proportional(14.0);
        for ch in "ğĞüÜşŞıİöÖçÇ".chars() {
            assert!(ctx.fonts(|f| f.has_glyph(&id, ch)), "Inter lacks {ch}");
        }
    }

    #[test]
    fn semibold_family_leads_with_semibold_and_shares_proportional_fallbacks() {
        let defs = font_definitions();
        let semi = &defs.families[&semibold_family()];
        assert_eq!(semi[0], SEMIBOLD_NAME);
        assert_eq!(semi[1..], defs.families[&FontFamily::Proportional][..]);
    }

    #[test]
    fn semibold_alone_covers_turkish_letters() {
        let mut defs = font_definitions();
        defs.families
            .insert(semibold_family(), vec![SEMIBOLD_NAME.to_owned()]);
        let ctx = egui::Context::default();
        ctx.set_fonts(defs);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let id = egui::FontId::new(14.0, semibold_family());
        for ch in "ğĞüÜşŞıİöÖçÇ".chars() {
            assert!(ctx.fonts(|f| f.has_glyph(&id, ch)), "SemiBold lacks {ch}");
        }
    }

    #[test]
    fn headings_and_semibold_labels_lay_out_after_install() {
        let ctx = egui::Context::default();
        install(&ctx);
        crate::theme::apply_theme(&ctx, false, 1.0);
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading("Başlık");
                ui.label(semibold("Şarkı").strong());
            });
        });
        assert!(!out.shapes.is_empty());
    }
}

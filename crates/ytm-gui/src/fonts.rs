//! Bundled UI typeface (Inter, SIL OFL 1.1; licence shipped as `assets/fonts/Inter-LICENSE.txt`).
//!
//! Inter leads the proportional family; egui's built-in fonts stay behind it as glyph fallbacks
//! (symbols, emoji, scripts Inter lacks) so multilingual track titles render no worse than before.
//! Monospace keeps egui's default (Hack) for logs and diagnostics only; times and counters use
//! Inter, held still by `views::clock_label` where they tick.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const INTER_NAME: &str = "Inter-Regular";

/// Egui font set with Inter first in the proportional family.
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
}

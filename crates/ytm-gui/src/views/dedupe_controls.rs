use eframe::egui;
use ytm_ops::{DedupePlan, KeeperStrategy};

use crate::i18n::ResolvedLang;
use crate::interaction::search_box_with_clear;
use crate::tokens;
use crate::views::buttons;
use crate::views::dedupe_state::{DedupeFilterMode, DedupeViewState};
use crate::views::tool_frame::current_palette;

pub fn txt(lang: ResolvedLang, tr_s: &'static str, en_s: &'static str) -> &'static str {
    crate::i18n::txt(lang, tr_s, en_s)
}

pub fn keeper_label(lang: ResolvedLang, strategy: KeeperStrategy) -> &'static str {
    match (lang, strategy) {
        (ResolvedLang::Tr, KeeperStrategy::Quality) => "En yüksek kalite (ATV)",
        (ResolvedLang::Tr, KeeperStrategy::Oldest) => "En eski (ilk sıra)",
        (ResolvedLang::Tr, KeeperStrategy::Newest) => "En yeni (son sıra)",
        (ResolvedLang::En, KeeperStrategy::Quality) => "Best quality (ATV)",
        (ResolvedLang::En, KeeperStrategy::Oldest) => "Oldest (first position)",
        (ResolvedLang::En, KeeperStrategy::Newest) => "Newest (last position)",
    }
}

pub fn show_filter_and_summary(
    ui: &mut egui::Ui,
    plan: &DedupePlan,
    ui_state: &mut DedupeViewState,
    lang: ResolvedLang,
) {
    let pal = current_palette(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        search_box_with_clear(
            ui,
            "dedupe_cluster_filter",
            &mut ui_state.search_query,
            txt(lang, "Kümelerde ara...", "Filter clusters..."),
            180.0,
            false,
        );
        for (flt, label) in [
            (DedupeFilterMode::All, txt(lang, "Tümü", "All")),
            (DedupeFilterMode::ExactOnly, txt(lang, "Birebir", "Exact")),
            (DedupeFilterMode::FuzzyOnly, txt(lang, "Benzer", "Fuzzy")),
        ] {
            if ui.selectable_label(ui_state.filter == flt, label).clicked() {
                ui_state.filter = flt;
            }
        }
        if buttons::quiet(ui, &pal, None, txt(lang, "Tümü", "All"), true).clicked() {
            ui_state.set_all_included(plan, true);
        }
        if buttons::quiet(ui, &pal, None, txt(lang, "Hiçbiri", "None"), true).clicked() {
            ui_state.set_all_included(plan, false);
        }
        ui.label(
            egui::RichText::new(match lang {
                ResolvedLang::Tr => format!(
                    "{} küme · {}/{} seçili · {} atlandı",
                    plan.clusters.len(),
                    ui_state.cached_selected_count,
                    plan.total_removals,
                    plan.skipped_without_set_id
                ),
                ResolvedLang::En => format!(
                    "{} clusters · {}/{} selected · {} skipped",
                    plan.clusters.len(),
                    ui_state.cached_selected_count,
                    plan.total_removals,
                    plan.skipped_without_set_id
                ),
            })
            .small()
            .color(pal.text_subtle),
        );
    });
}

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
        (ResolvedLang::Tr, KeeperStrategy::Quality) => "En iyi kalite",
        (ResolvedLang::Tr, KeeperStrategy::Oldest) => "Listede ilk gelen",
        (ResolvedLang::Tr, KeeperStrategy::Newest) => "Listede son gelen",
        (ResolvedLang::En, KeeperStrategy::Quality) => "Best quality",
        (ResolvedLang::En, KeeperStrategy::Oldest) => "First in the playlist",
        (ResolvedLang::En, KeeperStrategy::Newest) => "Last in the playlist",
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
            txt(lang, "Sonuçlarda ara…", "Search results…"),
            180.0,
            false,
        );
        for (flt, label) in [
            (DedupeFilterMode::All, txt(lang, "Tümü", "All")),
            (
                DedupeFilterMode::ExactOnly,
                txt(lang, "Aynı video", "Same video"),
            ),
            (DedupeFilterMode::FuzzyOnly, txt(lang, "Benzer", "Similar")),
        ] {
            if ui.selectable_label(ui_state.filter == flt, label).clicked() {
                ui_state.filter = flt;
            }
        }
        if buttons::quiet(ui, &pal, None, txt(lang, "Tümünü seç", "Select all"), true).clicked()
        {
            ui_state.set_all_included(plan, true);
        }
        if buttons::quiet(
            ui,
            &pal,
            None,
            txt(lang, "Seçimi kaldır", "Select none"),
            true,
        )
        .clicked()
        {
            ui_state.set_all_included(plan, false);
        }
        let mut summary = match lang {
            ResolvedLang::Tr => format!(
                "{} tekrar grubu · {} şarkıdan {} silinecek",
                plan.clusters.len(),
                plan.total_removals,
                ui_state.cached_selected_count,
            ),
            ResolvedLang::En => format!(
                "{} duplicate groups · {} of {} songs will be removed",
                plan.clusters.len(),
                ui_state.cached_selected_count,
                plan.total_removals,
            ),
        };
        if plan.skipped_without_set_id > 0 {
            summary.push_str(&match lang {
                ResolvedLang::Tr => format!(" · {} silinemiyor", plan.skipped_without_set_id),
                ResolvedLang::En => format!(" · {} cannot be removed", plan.skipped_without_set_id),
            });
        }
        ui.label(egui::RichText::new(summary).small().color(pal.text_subtle));
    });
}

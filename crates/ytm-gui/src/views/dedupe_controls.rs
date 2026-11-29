use eframe::egui;
use ytm_ops::{DedupePlan, KeeperStrategy};

use crate::i18n::ResolvedLang;
use crate::views::dedupe_state::{DedupeFilterMode, DedupeViewState};

pub fn txt(lang: ResolvedLang, tr_s: &'static str, en_s: &'static str) -> &'static str {
    match lang {
        ResolvedLang::Tr => tr_s,
        ResolvedLang::En => en_s,
    }
}

pub fn keeper_label(lang: ResolvedLang, strategy: KeeperStrategy) -> &'static str {
    match (lang, strategy) {
        (ResolvedLang::Tr, KeeperStrategy::Quality) => "En Yüksek Kalite (ATV)",
        (ResolvedLang::Tr, KeeperStrategy::Oldest) => "En Eski (İlk Sıra)",
        (ResolvedLang::Tr, KeeperStrategy::Newest) => "En Yeni (Son Sıra)",
        (ResolvedLang::En, KeeperStrategy::Quality) => "Best Quality (ATV)",
        (ResolvedLang::En, KeeperStrategy::Oldest) => "Oldest (First Position)",
        (ResolvedLang::En, KeeperStrategy::Newest) => "Newest (Last Position)",
    }
}

pub fn show_filter_and_summary(
    ui: &mut egui::Ui,
    plan: &DedupePlan,
    ui_state: &mut DedupeViewState,
    lang: ResolvedLang,
) {
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut ui_state.search_query)
                .desired_width(180.0)
                .hint_text(txt(lang, "Kümelerde ara...", "Filter clusters...")),
        );
        if !ui_state.search_query.is_empty() && ui.small_button("x").clicked() {
            ui_state.search_query.clear();
        }
        ui.separator();

        for (flt, label) in [
            (DedupeFilterMode::All, txt(lang, "Tümü", "All")),
            (DedupeFilterMode::ExactOnly, txt(lang, "Birebir", "Exact")),
            (DedupeFilterMode::FuzzyOnly, txt(lang, "Benzer", "Fuzzy")),
        ] {
            if ui.selectable_label(ui_state.filter == flt, label).clicked() {
                ui_state.filter = flt;
            }
        }
        ui.separator();

        if ui
            .small_button(txt(lang, "Tümünü Seç", "Select All"))
            .clicked()
        {
            ui_state.set_all_included(plan, true);
        }
        if ui.small_button(txt(lang, "Temizle", "None")).clicked() {
            ui_state.set_all_included(plan, false);
        }
        ui.separator();

        ui.small(match lang {
            ResolvedLang::Tr => format!(
                "Küme: {} | Seçili silme: {}/{} | Atlanan (setVideoId yok): {}",
                plan.clusters.len(),
                ui_state.cached_selected_count,
                plan.total_removals,
                plan.skipped_without_set_id
            ),
            ResolvedLang::En => format!(
                "Clusters: {} | Selected removals: {}/{} | Skipped (missing setVideoId): {}",
                plan.clusters.len(),
                ui_state.cached_selected_count,
                plan.total_removals,
                plan.skipped_without_set_id
            ),
        });
    });
}

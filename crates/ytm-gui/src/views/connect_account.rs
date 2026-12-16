use eframe::egui::{self, RichText};

use crate::account_view::{AccountAction, AccountView};
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::state::GuiTab;

/// Empty state shown on YouTube-backed tabs when no credentials are configured.
///
/// Radio and local files stay fully usable, so the card offers both a way to connect
/// an account and a one-click exit to Radio (zero red errors on first run).
pub(crate) fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    view: AccountView,
    active_tab: &mut GuiTab,
) -> Option<AccountAction> {
    let max_w = 520.0_f32.min(ui.available_width() - 24.0).max(280.0);
    let mut clicked = None;
    ui.add_space((ui.available_height() * 0.18).clamp(12.0, 120.0));
    ui.vertical_centered(|ui| {
        egui::Frame::NONE
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(12.0)
            .inner_margin(egui::Margin::symmetric(24, 22))
            .show(ui, |ui| {
                ui.set_width(max_w);
                ui.vertical_centered(|ui| {
                    paint_icon(ui, Icon::User, 26.0, ui.visuals().weak_text_color());
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr(lang, Key::NoAccountTitle)).heading());
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(tr(lang, Key::NoAccountBody))
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                    if matches!(view, AccountView::Connecting(_)) {
                        ui.add_space(8.0);
                        ui.spinner();
                        ui.label(tr(lang, view.message()));
                    }
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        let total = 220.0_f32.min(max_w);
                        ui.add_space(((max_w - total) * 0.5).max(0.0));
                        clicked = crate::views::account_strip::action_button(ui, lang, view);
                        if ui
                            .add(egui::Button::new(tr(lang, Key::NoAccountUseRadio)))
                            .clicked()
                        {
                            *active_tab = GuiTab::Radio;
                        }
                    });
                });
            });
    });
    clicked
}

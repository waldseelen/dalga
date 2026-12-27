//! Calm empty state shown on YouTube-backed tabs when no credentials are configured.

use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

use crate::account_view::{AccountAction, AccountView};
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::state::GuiTab;
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_frame::{current_palette, loading_state, player_clearance, title_font};

/// Empty state card offering Connect (single filled primary) and a quiet exit to Radio.
pub(crate) fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    view: AccountView,
    active_tab: &mut GuiTab,
) -> Option<AccountAction> {
    let pal = current_palette(ui);
    let max_w = 500.0_f32
        .min(ui.available_width() - tokens::SPACE_XL)
        .max(240.0);
    let mut clicked = None;

    egui::ScrollArea::vertical()
        .id_salt("connect_account_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space((ui.available_height() * 0.14).clamp(12.0, 96.0));
            ui.vertical_centered(|ui| {
                egui::Frame::NONE
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .corner_radius(CornerRadius::same(tokens::RADIUS_OVERLAY))
                    .inner_margin(Margin::symmetric(
                        tokens::SPACE_3XL as i8,
                        tokens::SPACE_2XL as i8,
                    ))
                    .show(ui, |ui| {
                        ui.set_max_width(max_w);
                        ui.vertical_centered(|ui| {
                            paint_icon(ui, Icon::User, tokens::ICON_LG, pal.text_muted);
                            ui.add_space(tokens::SPACE_MD);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tr(lang, Key::NoAccountTitle))
                                        .font(title_font(tokens::FONT_SECTION, ui))
                                        .color(pal.text_primary),
                                )
                                .wrap(),
                            );
                            ui.add_space(tokens::SPACE_SM);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tr(lang, Key::NoAccountBody))
                                        .small()
                                        .color(pal.text_muted),
                                )
                                .wrap(),
                            );
                            if matches!(view, AccountView::Connecting(_)) {
                                ui.add_space(tokens::SPACE_MD);
                                loading_state(ui, &pal, tr(lang, view.message()));
                            }
                            ui.add_space(tokens::SPACE_XL);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                                if let Some(act) = view.action()
                                    && buttons::primary(ui, &pal, None, tr(lang, act.key()), true)
                                        .on_hover_text(tr(lang, Key::AuthExtHint))
                                        .clicked()
                                {
                                    clicked = Some(act);
                                }
                                if buttons::secondary(
                                    ui,
                                    &pal,
                                    None,
                                    tr(lang, Key::NoAccountUseRadio),
                                    true,
                                )
                                .clicked()
                                {
                                    *active_tab = GuiTab::Radio;
                                }
                            });
                        });
                    });
            });
            player_clearance(ui);
        });
    clicked
}

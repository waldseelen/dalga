//! Rule rows and the preview table of `views::sort`.

use eframe::egui::{self, RichText};
use egui_extras::{Column, TableBuilder};
use ytm_ops::{SortDirection, SortField, SortKey, SortPlan};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_labels::{sort_direction, sort_field};

const ALL_FIELDS: [SortField; 8] = [
    SortField::Artist,
    SortField::Album,
    SortField::Title,
    SortField::Year,
    SortField::Duration,
    SortField::Genre,
    SortField::Type,
    SortField::Shuffle,
];

/// One row per rule, applied from top to bottom.
pub(super) fn render_rules(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    keys: &mut Vec<SortKey>,
) {
    ui.spacing_mut().item_spacing.y = tokens::SPACE_SM;
    let mut remove_idx = None;
    let mut swap_pair: Option<(usize, usize)> = None;
    let key_count = keys.len();
    for (idx, key) in keys.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
            let order = if idx == 0 {
                txt(lang, "Önce", "First by")
            } else {
                txt(lang, "Sonra", "Then by")
            };
            ui.label(RichText::new(order).small().color(pal.text_muted));
            egui::ComboBox::from_id_salt(("sort_field", idx))
                .selected_text(sort_field(lang, key.field))
                .show_ui(ui, |ui| {
                    for f in ALL_FIELDS {
                        ui.selectable_value(&mut key.field, f, sort_field(lang, f));
                    }
                });
            if key.field != SortField::Shuffle {
                egui::ComboBox::from_id_salt(("sort_dir", idx))
                    .selected_text(sort_direction(lang, key.field, key.direction))
                    .show_ui(ui, |ui| {
                        for d in [SortDirection::Asc, SortDirection::Desc] {
                            let label = sort_direction(lang, key.field, d);
                            ui.selectable_value(&mut key.direction, d, label);
                        }
                    });
            }
            if key_count > 1 {
                let up = txt(lang, "Kuralı yukarı taşı", "Move rule up");
                if buttons::icon_button(ui, pal, Icon::ArrowUp, up, false, idx > 0).clicked() {
                    swap_pair = Some((idx, idx - 1));
                }
                let down = txt(lang, "Kuralı aşağı taşı", "Move rule down");
                let can_down = idx + 1 < key_count;
                if buttons::icon_button(ui, pal, Icon::ArrowDown, down, false, can_down).clicked() {
                    swap_pair = Some((idx, idx + 1));
                }
                let remove = txt(lang, "Kuralı kaldır", "Remove rule");
                if buttons::icon_button(ui, pal, Icon::Close, remove, false, true).clicked() {
                    remove_idx = Some(idx);
                }
            }
        });
    }
    if let Some((a, b)) = swap_pair {
        keys.swap(a, b);
    }
    if let Some(i) = remove_idx {
        keys.remove(i);
    }
    let add = txt(lang, "Kural ekle", "Add rule");
    if buttons::quiet(ui, pal, Some(Icon::Plus), add, true).clicked() {
        keys.push(SortKey {
            field: SortField::Title,
            direction: SortDirection::Asc,
        });
    }
}

pub(super) fn render_order_table(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    plan: &SortPlan,
) {
    let table_h = (ui.available_height() - tokens::PLAYER_CLEARANCE).clamp(160.0, 420.0);
    ui.allocate_ui(egui::vec2(ui.available_width(), table_h), |ui| {
        TableBuilder::new(ui)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .id_salt("sort_v2_table")
            .resizable(true)
            .column(Column::exact(64.0))
            .column(Column::exact(64.0))
            .column(Column::initial(180.0).clip(true))
            .column(Column::remainder().clip(true))
            .header(24.0, |mut h| {
                for label in [
                    txt(lang, "Yeni sıra", "New #"),
                    txt(lang, "Eski sıra", "Old #"),
                    txt(lang, "Sanatçı", "Artist"),
                    txt(lang, "Şarkı", "Title"),
                ] {
                    h.col(|ui| {
                        ui.label(RichText::new(label).small().color(pal.text_subtle));
                    });
                }
            })
            .body(|body| {
                body.rows(24.0, plan.target_order.len(), |mut row| {
                    let idx = row.index();
                    let t = &plan.target_order[idx];
                    for number in [idx + 1, t.position + 1] {
                        row.col(|ui| {
                            ui.label(
                                RichText::new(number.to_string())
                                    .small()
                                    .color(pal.text_subtle),
                            );
                        });
                    }
                    row.col(|ui| {
                        ui.label(
                            RichText::new(t.primary_artist_name().unwrap_or("-"))
                                .small()
                                .color(pal.text_muted),
                        );
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&t.title).color(pal.text_primary));
                    });
                });
            });
    });
}

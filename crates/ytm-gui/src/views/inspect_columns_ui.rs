//! UI helpers for [`super::inspect_columns`]: V11 column checklist, menus, and status cell.

use eframe::egui;
use ytm_core::TrackAvailability;

use super::{ColumnPreferences, TableColumnId};
use crate::i18n::{ResolvedLang, txt};
use crate::icons::{Icon, paint_icon};

/// Render V11 Columns checklist items (reusable in header right-click and the `…` menu).
pub fn render_columns_menu_items(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    prefs: &mut ColumnPreferences,
) -> bool {
    let mut changed = false;
    if ui
        .checkbox(&mut prefs.cover, txt(lang, "Kapak", "Cover"))
        .changed()
    {
        prefs.v2_schema = true;
        changed = true;
    }
    for col in [
        TableColumnId::Artist,
        TableColumnId::Album,
        TableColumnId::Duration,
    ] {
        let mut vis = prefs.is_visible(col);
        if ui.checkbox(&mut vis, col.label(lang)).changed() {
            changed |= prefs.toggle(col);
        }
    }
    ui.separator();
    for col in [TableColumnId::Type, TableColumnId::Status] {
        let mut vis = prefs.is_visible(col);
        if ui.checkbox(&mut vis, col.label(lang)).changed() {
            changed |= prefs.toggle(col);
        }
    }
    if ui
        .checkbox(&mut prefs.track_id, txt(lang, "Parça kimliği", "Track ID"))
        .changed()
    {
        prefs.v2_schema = true;
        changed = true;
    }
    ui.separator();
    if ui
        .checkbox(
            &mut prefs.compact,
            txt(lang, "Sıkışık satırlar", "Compact rows"),
        )
        .changed()
    {
        prefs.v2_schema = true;
        changed = true;
    }
    ui.separator();
    if ui
        .button(txt(lang, "Sütunları sıfırla", "Reset Columns to Default"))
        .clicked()
    {
        prefs.reset_default();
        changed = true;
        ui.close_menu();
    }
    changed
}

/// Render header right-click menu with the V11 column toggles.
pub fn render_column_context_menu(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    active_col: TableColumnId,
    prefs: &mut ColumnPreferences,
) -> bool {
    let _ = active_col;
    ui.label(crate::fonts::semibold(txt(lang, "Sütunlar", "Columns")).strong());
    ui.separator();
    render_columns_menu_items(ui, lang, prefs)
}

/// Render a discoverable `"Columns"` toolbar menu button with show/hide & reset controls.
pub fn render_columns_picker_button(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    prefs: &mut ColumnPreferences,
) -> bool {
    let mut changed = false;
    ui.menu_button(txt(lang, "Sütunlar", "Columns"), |ui| {
        changed |= render_columns_menu_items(ui, lang, prefs);
    });
    changed
}

/// Render the availability status cell for a track row (retained for studio tool tables).
pub fn render_status_cell(ui: &mut egui::Ui, availability: &TrackAvailability) {
    let (icon, color, text) = match availability {
        TrackAvailability::Available => (Icon::Check, crate::theme::ok_color(ui.visuals()), "OK"),
        TrackAvailability::Deleted => (Icon::Close, ui.visuals().error_fg_color, "Deleted"),
        TrackAvailability::Private => (Icon::Warn, ui.visuals().error_fg_color, "Private"),
        TrackAvailability::RegionBlocked => {
            (Icon::Warn, ui.visuals().error_fg_color, "RegionBlocked")
        }
        TrackAvailability::Unplayable(r) => (Icon::Close, ui.visuals().error_fg_color, r.as_str()),
    };
    ui.horizontal(|ui| {
        paint_icon(ui, icon, 12.0, color);
        ui.colored_label(color, text);
    });
}

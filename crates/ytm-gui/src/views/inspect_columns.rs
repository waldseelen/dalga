//! Windows File Explorer-style list column management (visibility, drag-resize, reorder & TOML persistence).

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use eframe::egui;
use serde::{Deserialize, Serialize};
use ytm_core::TrackAvailability;

use crate::i18n::{ResolvedLang, txt};
use crate::icons::{Icon, paint_icon};
use crate::state::InspectColumn;

/// Strongly-typed customizable columns for track list tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TableColumnId {
    Index,
    Title,
    Artist,
    Album,
    Duration,
    Type,
    Status,
}

impl TableColumnId {
    pub const DEFAULT_ORDER: [Self; 7] = [
        Self::Index,
        Self::Title,
        Self::Artist,
        Self::Album,
        Self::Duration,
        Self::Type,
        Self::Status,
    ];

    #[must_use]
    pub const fn label(self, lang: ResolvedLang) -> &'static str {
        match self {
            Self::Index => "#",
            Self::Title => txt(lang, "Şarkı", "Title"),
            Self::Artist => txt(lang, "Sanatçı", "Artist"),
            Self::Album => txt(lang, "Albüm", "Album"),
            Self::Duration => txt(lang, "Süre", "Duration"),
            Self::Type => txt(lang, "Tür", "Type"),
            Self::Status => txt(lang, "Durum", "Status"),
        }
    }

    #[must_use]
    pub const fn sort_column(self) -> InspectColumn {
        match self {
            Self::Index => InspectColumn::Position,
            Self::Title => InspectColumn::Title,
            Self::Artist => InspectColumn::Artist,
            Self::Album => InspectColumn::Album,
            Self::Duration => InspectColumn::Duration,
            Self::Type => InspectColumn::Type,
            Self::Status => InspectColumn::Status,
        }
    }

    #[must_use]
    pub const fn default_width(self) -> f32 {
        match self {
            Self::Index => 38.0,
            Self::Title => 240.0,
            Self::Artist => 160.0,
            Self::Album => 150.0,
            Self::Duration => 62.0,
            Self::Type => 56.0,
            Self::Status => 100.0,
        }
    }

    #[must_use]
    pub const fn width_bounds(self) -> (f32, f32) {
        match self {
            Self::Index => (30.0, 90.0),
            Self::Title => (140.0, 720.0),
            Self::Artist => (80.0, 480.0),
            Self::Album => (80.0, 480.0),
            Self::Duration => (48.0, 140.0),
            Self::Type => (42.0, 140.0),
            Self::Status => (60.0, 260.0),
        }
    }
}

/// Persisted Explorer-style column order, visibility, and user-resized widths.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnPreferences {
    pub order: Vec<TableColumnId>,
    pub visible: HashSet<TableColumnId>,
    pub widths: HashMap<TableColumnId, f32>,
}

impl Default for ColumnPreferences {
    fn default() -> Self {
        Self {
            order: TableColumnId::DEFAULT_ORDER.to_vec(),
            visible: TableColumnId::DEFAULT_ORDER.into_iter().collect(),
            widths: TableColumnId::DEFAULT_ORDER
                .into_iter()
                .map(|c| (c, c.default_width()))
                .collect(),
        }
    }
}

impl ColumnPreferences {
    #[must_use]
    pub fn is_visible(&self, col: TableColumnId) -> bool {
        col == TableColumnId::Title || self.visible.contains(&col)
    }

    pub fn toggle(&mut self, col: TableColumnId) -> bool {
        if col == TableColumnId::Title {
            return false;
        }
        if self.visible.contains(&col) {
            self.visible.remove(&col);
        } else {
            self.visible.insert(col);
        }
        true
    }

    #[must_use]
    pub fn visible_columns(&self) -> Vec<TableColumnId> {
        let mut seen = HashSet::new();
        let mut out = Vec::with_capacity(TableColumnId::DEFAULT_ORDER.len());
        for &c in &self.order {
            if seen.insert(c) && self.is_visible(c) {
                out.push(c);
            }
        }
        for c in TableColumnId::DEFAULT_ORDER {
            if seen.insert(c) && self.is_visible(c) {
                out.push(c);
            }
        }
        out
    }

    #[must_use]
    pub fn width_for(&self, col: TableColumnId) -> f32 {
        let (min_w, max_w) = col.width_bounds();
        self.widths
            .get(&col)
            .copied()
            .unwrap_or_else(|| col.default_width())
            .clamp(min_w, max_w)
    }

    pub fn set_width(&mut self, col: TableColumnId, width: f32) -> bool {
        if !width.is_finite() {
            return false;
        }
        let (min_w, max_w) = col.width_bounds();
        let clamped = width.clamp(min_w, max_w);
        let prev = self.width_for(col);
        if (prev - clamped).abs() >= 1.5 {
            self.widths.insert(col, clamped);
            return true;
        }
        false
    }

    pub fn move_left(&mut self, col: TableColumnId) -> bool {
        self.ensure_complete_order();
        if let Some(pos) = self.order.iter().position(|&c| c == col)
            && pos > 0
        {
            self.order.swap(pos, pos - 1);
            return true;
        }
        false
    }

    pub fn move_right(&mut self, col: TableColumnId) -> bool {
        self.ensure_complete_order();
        if let Some(pos) = self.order.iter().position(|&c| c == col)
            && pos + 1 < self.order.len()
        {
            self.order.swap(pos, pos + 1);
            return true;
        }
        false
    }

    pub fn reset_default(&mut self) {
        *self = Self::default();
    }

    /// Stable hash of visible column sequence so `egui_extras::TableBuilder` rebuilds cleanly when columns change.
    #[must_use]
    pub fn layout_hash(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.visible_columns().hash(&mut h);
        h.finish()
    }

    fn ensure_complete_order(&mut self) {
        for c in TableColumnId::DEFAULT_ORDER {
            if !self.order.contains(&c) {
                self.order.push(c);
            }
        }
    }
}

/// Render Explorer-style header right-click menu (show/hide, move left/right, reset).
pub fn render_column_context_menu(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    active_col: TableColumnId,
    prefs: &mut ColumnPreferences,
) -> bool {
    let mut changed = false;
    ui.label(crate::fonts::semibold(txt(lang, "Sütunlar", "Columns")).strong());
    ui.separator();
    for col in TableColumnId::DEFAULT_ORDER {
        if col == TableColumnId::Title {
            continue;
        }
        let mut vis = prefs.is_visible(col);
        if ui.checkbox(&mut vis, col.label(lang)).changed() {
            changed |= prefs.toggle(col);
        }
    }
    ui.separator();
    if ui
        .button(format!(
            "{}: {}",
            txt(lang, "Sola taşı", "Move left"),
            active_col.label(lang)
        ))
        .clicked()
    {
        changed |= prefs.move_left(active_col);
        ui.close_menu();
    }
    if ui
        .button(format!(
            "{}: {}",
            txt(lang, "Sağa taşı", "Move right"),
            active_col.label(lang)
        ))
        .clicked()
    {
        changed |= prefs.move_right(active_col);
        ui.close_menu();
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

/// Render a discoverable `"Columns"` toolbar menu button with show/hide & reset controls.
pub fn render_columns_picker_button(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    prefs: &mut ColumnPreferences,
) -> bool {
    let mut changed = false;
    ui.menu_button(txt(lang, "Sütunlar", "Columns"), |ui| {
        for col in TableColumnId::DEFAULT_ORDER {
            if col == TableColumnId::Title {
                continue;
            }
            let mut vis = prefs.is_visible(col);
            if ui.checkbox(&mut vis, col.label(lang)).changed() {
                changed |= prefs.toggle(col);
            }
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
    });
    changed
}

/// Render the availability status cell for a track row.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_hide_and_reorder_preserve_title_and_clamp_widths() {
        let mut prefs = ColumnPreferences::default();
        assert!(!prefs.toggle(TableColumnId::Title));
        assert!(prefs.is_visible(TableColumnId::Title));

        assert!(prefs.toggle(TableColumnId::Type));
        assert!(prefs.toggle(TableColumnId::Status));
        assert!(!prefs.is_visible(TableColumnId::Type));
        assert!(!prefs.is_visible(TableColumnId::Status));

        let before = prefs.layout_hash();
        assert!(prefs.move_left(TableColumnId::Album));
        assert_ne!(before, prefs.layout_hash());

        assert!(prefs.set_width(TableColumnId::Title, 9999.0));
        assert_eq!(prefs.width_for(TableColumnId::Title), 720.0);

        prefs.reset_default();
        assert!(prefs.is_visible(TableColumnId::Type));
        assert!(prefs.is_visible(TableColumnId::Status));
    }
}

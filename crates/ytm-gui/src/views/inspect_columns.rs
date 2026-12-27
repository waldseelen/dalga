//! V11 track-list column and display preferences with backward-compatible TOML migration.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Deserializer, Serialize};

use crate::i18n::{ResolvedLang, txt};
use crate::state::InspectColumn;
use crate::views::track_row::TrackRowFields;

#[path = "inspect_columns_ui.rs"]
mod ui_helpers;
pub use ui_helpers::{
    render_column_context_menu, render_columns_menu_items, render_columns_picker_button,
    render_status_cell,
};

fn default_true() -> bool {
    true
}

fn default_v2_visible() -> HashSet<TableColumnId> {
    TableColumnId::V2_DEFAULT_VISIBLE.into_iter().collect()
}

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

    /// Columns visible by default under V11 (Index/Title/Artist/Album/Duration; Type/Status off).
    pub const V2_DEFAULT_VISIBLE: [Self; 5] = [
        Self::Index,
        Self::Title,
        Self::Artist,
        Self::Album,
        Self::Duration,
    ];

    #[must_use]
    pub const fn label(self, lang: ResolvedLang) -> &'static str {
        match self {
            Self::Index => "#",
            Self::Title => txt(lang, "Şarkı", "Title"),
            Self::Artist => txt(lang, "Sanatçı", "Artist"),
            Self::Album => txt(lang, "Albüm", "Album"),
            Self::Duration => txt(lang, "Süre", "Duration"),
            Self::Type => txt(lang, "Medya türü", "Media type"),
            Self::Status => txt(lang, "Erişilebilirlik", "Availability"),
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

/// Persisted column order, visibility, widths, and V11 display options.
///
/// Old configs that saved all 7 legacy columns before `v2_schema` existed are treated
/// as never changed and migrated to the calmer V11 default (`cover, artist, album, duration`).
/// Any custom saved subset is preserved verbatim.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ColumnPreferences {
    pub order: Vec<TableColumnId>,
    pub visible: HashSet<TableColumnId>,
    pub widths: HashMap<TableColumnId, f32>,
    pub cover: bool,
    pub compact: bool,
    pub track_id: bool,
    pub v2_schema: bool,
}

#[derive(Deserialize)]
struct RawColumnPreferences {
    #[serde(default = "default_order")]
    order: Vec<TableColumnId>,
    #[serde(default = "default_v2_visible")]
    visible: HashSet<TableColumnId>,
    #[serde(default)]
    widths: HashMap<TableColumnId, f32>,
    #[serde(default = "default_true")]
    cover: bool,
    #[serde(default)]
    compact: bool,
    #[serde(default)]
    track_id: bool,
    #[serde(default)]
    v2_schema: bool,
}

fn default_order() -> Vec<TableColumnId> {
    TableColumnId::DEFAULT_ORDER.to_vec()
}

impl<'de> Deserialize<'de> for ColumnPreferences {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut raw = RawColumnPreferences::deserialize(deserializer)?;
        if !raw.v2_schema && is_legacy_all_on(&raw.visible) {
            raw.visible = default_v2_visible();
        }
        Ok(Self {
            order: raw.order,
            visible: raw.visible,
            widths: raw.widths,
            cover: raw.cover,
            compact: raw.compact,
            track_id: raw.track_id,
            v2_schema: true,
        })
    }
}

fn is_legacy_all_on(visible: &HashSet<TableColumnId>) -> bool {
    TableColumnId::DEFAULT_ORDER
        .iter()
        .all(|c| visible.contains(c))
}

impl Default for ColumnPreferences {
    fn default() -> Self {
        Self {
            order: default_order(),
            visible: default_v2_visible(),
            widths: TableColumnId::DEFAULT_ORDER
                .into_iter()
                .map(|c| (c, c.default_width()))
                .collect(),
            cover: true,
            compact: false,
            track_id: false,
            v2_schema: true,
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
        self.v2_schema = true;
        true
    }

    /// Convert saved preferences into [`TrackRowFields`] for the shared V4 track row.
    #[must_use]
    pub fn to_track_row_fields(&self) -> TrackRowFields {
        TrackRowFields {
            cover: self.cover,
            artist: self.is_visible(TableColumnId::Artist),
            album: self.is_visible(TableColumnId::Album),
            duration: self.is_visible(TableColumnId::Duration),
            compact: self.compact,
            media_type: self.is_visible(TableColumnId::Type),
            availability: self.is_visible(TableColumnId::Status),
            track_id: self.track_id,
        }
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

    /// Stable hash of visible column sequence so table layouts rebuild cleanly when changed.
    #[must_use]
    pub fn layout_hash(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.visible_columns().hash(&mut h);
        self.cover.hash(&mut h);
        self.compact.hash(&mut h);
        self.track_id.hash(&mut h);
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

#[cfg(test)]
#[path = "inspect_columns_tests.rs"]
mod tests;

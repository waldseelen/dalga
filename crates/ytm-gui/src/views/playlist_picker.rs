//! The one playlist picker shared by the Studio tools.

use eframe::egui;
use ytm_core::{PlaylistAccess, PlaylistSummary};

use crate::i18n::{ResolvedLang, txt};
use crate::theme::Palette;
use crate::tokens;

/// The playlist a Studio tool reads, shown as the first row of its options card.
pub(crate) struct PlaylistSource<'a> {
    pub id_salt: &'a str,
    pub playlists: &'a [PlaylistSummary],
    pub selected: Option<&'a str>,
}

impl PlaylistSource<'_> {
    /// Why a scan cannot start yet, or `None` when a playlist is chosen.
    #[must_use]
    pub(crate) fn blocked(&self, lang: ResolvedLang) -> Option<&'static str> {
        if self.selected.is_some() {
            None
        } else if self.playlists.is_empty() {
            Some(txt(
                lang,
                "Kullanılabilecek liste yok.",
                "There is no playlist to use yet.",
            ))
        } else {
            Some(txt(
                lang,
                "Önce bir liste seçin.",
                "Choose a playlist first.",
            ))
        }
    }
}

/// How one picker behaves.
#[derive(Clone, Copy, Default)]
pub(crate) struct PickerOptions<'a> {
    pub enabled: bool,
    /// Offer only playlists the user can edit.
    pub editable_only: bool,
    /// Label of an entry that clears the choice (picked as an empty id).
    pub none_label: Option<&'a str>,
}

/// Label + picker row. Returns a newly picked playlist id.
pub(crate) fn source_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    source: &PlaylistSource<'_>,
    enabled: bool,
) -> Option<String> {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        ui.label(
            egui::RichText::new(txt(lang, "Liste", "Playlist"))
                .small()
                .color(pal.text_muted),
        );
        playlist_picker(
            ui,
            lang,
            source,
            PickerOptions {
                enabled,
                ..Default::default()
            },
        )
    })
    .inner
}

/// Virtualized drop-down of playlists. Returns the id only when the choice changed.
pub(crate) fn playlist_picker(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    source: &PlaylistSource<'_>,
    options: PickerOptions<'_>,
) -> Option<String> {
    let selected = source.selected.filter(|id| !id.is_empty());
    let label = source
        .playlists
        .iter()
        .find(|pl| Some(pl.id.as_str()) == selected)
        .map(|pl| pl.title.as_str())
        .or(selected)
        .or(options.none_label)
        .unwrap_or_else(|| txt(lang, "Liste seçin…", "Choose a playlist…"));
    let width = ui.available_width().min(260.0);
    ui.add_enabled_ui(options.enabled && !source.playlists.is_empty(), |ui| {
        egui::ComboBox::from_id_salt(source.id_salt)
            .width(width)
            .truncate()
            .height(280.0)
            .selected_text(label)
            .show_ui(ui, |ui| {
                let mut picked = None;
                if let Some(none) = options.none_label
                    && ui.selectable_label(selected.is_none(), none).clicked()
                    && selected.is_some()
                {
                    picked = Some(String::new());
                }
                let rows: Vec<&PlaylistSummary> = source
                    .playlists
                    .iter()
                    .filter(|pl| {
                        !options.editable_only || pl.access() == PlaylistAccess::EditableOwned
                    })
                    .collect();
                let row_height = ui.spacing().interact_size.y;
                egui::ScrollArea::vertical().max_height(240.0).show_rows(
                    ui,
                    row_height,
                    rows.len(),
                    |ui, range| {
                        for pl in &rows[range] {
                            let active = Some(pl.id.as_str()) == selected;
                            let text = pl.track_count.map_or_else(
                                || pl.title.clone(),
                                |count| format!("{} ({count})", pl.title),
                            );
                            if ui.selectable_label(active, text).clicked() && !active {
                                picked = Some(pl.id.clone());
                            }
                        }
                    },
                );
                if picked.is_some() {
                    ui.close_menu();
                }
                picked
            })
            .inner
            .flatten()
    })
    .inner
}

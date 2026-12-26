//! Contextual row of the YouTube Music workspace: the four browse destinations plus the two
//! sibling pages (Search, Queue & Lyrics) in one strip, replacing the former sub-tab row *and*
//! the Browse toolbar below it.

use eframe::egui;
use ytm_core::{BROWSE_EXPLORE, BROWSE_HISTORY, BROWSE_HOME, BROWSE_LIKED_ALBUMS};

use crate::i18n::{Key, ResolvedLang, tr};
use crate::state::GuiTab;
use crate::tab_bar::tab_tooltip;

/// What the user picked in the row this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavPick {
    /// Open a browse page (`FEmusic_*` id).
    Browse(&'static str),
    /// Switch to a sibling tab.
    Tab(GuiTab),
}

/// Browse destinations in display order.
pub const BROWSE_DESTINATIONS: [(&str, Key); 4] = [
    (BROWSE_HOME, Key::BrowseHome),
    (BROWSE_EXPLORE, Key::BrowseExplore),
    (BROWSE_HISTORY, Key::BrowseHistory),
    (BROWSE_LIKED_ALBUMS, Key::BrowseLibraryAlbums),
];

/// Heading for a browse page. YouTube sends no header title for the built-in pages, and the
/// parser then falls back to the raw `FEmusic_*` id, which must never reach the screen.
#[must_use]
pub fn page_title<'a>(lang: ResolvedLang, browse_id: &str, parsed_title: &'a str) -> &'a str {
    if !parsed_title.starts_with("FEmusic_") {
        return parsed_title;
    }
    BROWSE_DESTINATIONS
        .iter()
        .find(|(id, _)| *id == browse_id || *id == parsed_title)
        .map_or_else(|| tr(lang, Key::BrowseKindOther), |(_, key)| tr(lang, *key))
}

/// Which entry is highlighted: a browse destination only while the Browse tab shows it.
#[must_use]
pub fn is_selected_destination(active_tab: GuiTab, browse_target: &str, id: &str) -> bool {
    active_tab == GuiTab::Browse && browse_target == id
}

pub fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    active_tab: GuiTab,
    browse_target: &str,
) -> Option<NavPick> {
    let mut pick = None;
    ui.horizontal_wrapped(|ui| {
        for (id, key) in BROWSE_DESTINATIONS {
            let selected = is_selected_destination(active_tab, browse_target, id);
            if ui.selectable_label(selected, tr(lang, key)).clicked() {
                pick = Some(NavPick::Browse(id));
            }
        }
        ui.separator();
        for (tab, key) in [
            (GuiTab::Search, Key::BrowseSearchTab),
            (GuiTab::QueueLyrics, Key::BrowseQueueTab),
        ] {
            if ui
                .selectable_label(active_tab == tab, tr(lang, key))
                .on_hover_text(tab_tooltip(tab, lang))
                .clicked()
            {
                pick = Some(NavPick::Tab(tab));
            }
        }
    });
    ui.separator();
    pick
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_browse_ids_never_become_a_page_heading() {
        let en = ResolvedLang::En;
        assert_eq!(
            page_title(en, BROWSE_HISTORY, BROWSE_HISTORY),
            tr(en, Key::BrowseHistory)
        );
        assert_eq!(
            page_title(en, BROWSE_LIKED_ALBUMS, BROWSE_LIKED_ALBUMS),
            tr(en, Key::BrowseLibraryAlbums)
        );
        assert_eq!(
            page_title(en, "FEmusic_moods_and_genres", "FEmusic_moods_and_genres"),
            tr(en, Key::BrowseKindOther)
        );
        assert_eq!(page_title(en, "MPREb_x", "Some Album"), "Some Album");
    }

    #[test]
    fn only_the_page_shown_by_the_browse_tab_is_selected() {
        assert!(is_selected_destination(
            GuiTab::Browse,
            BROWSE_HOME,
            BROWSE_HOME
        ));
        assert!(!is_selected_destination(
            GuiTab::Browse,
            BROWSE_HOME,
            BROWSE_EXPLORE
        ));
        assert!(!is_selected_destination(
            GuiTab::Search,
            BROWSE_HOME,
            BROWSE_HOME
        ));
    }

    #[test]
    fn every_destination_has_text_in_both_languages() {
        for (_, key) in BROWSE_DESTINATIONS {
            assert!(!tr(ResolvedLang::En, key).is_empty());
            assert!(!tr(ResolvedLang::Tr, key).is_empty());
        }
    }
}

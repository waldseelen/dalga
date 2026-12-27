//! Light sub-tabs inside Home (`Home`, `Explore`, `History`).
//! Albums moved to the sidebar under Library; Search opens from the top bar; Queue/Lyrics from the drawer.

use eframe::egui;
use ytm_core::{BROWSE_EXPLORE, BROWSE_HISTORY, BROWSE_HOME, BROWSE_LIKED_ALBUMS};

use crate::i18n::{Key, ResolvedLang, tr};
use crate::state::GuiTab;
use crate::theme::Palette;

/// What the user picked in the row this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavPick {
    /// Open a browse page (`FEmusic_*` id).
    Browse(&'static str),
    /// Switch to a sibling tab.
    Tab(GuiTab),
}

/// All built-in browse destinations (including Albums for `page_title` lookup).
pub const BROWSE_DESTINATIONS: [(&str, Key); 4] = [
    (BROWSE_HOME, Key::BrowseHome),
    (BROWSE_EXPLORE, Key::BrowseExplore),
    (BROWSE_HISTORY, Key::BrowseHistory),
    (BROWSE_LIKED_ALBUMS, Key::BrowseLibraryAlbums),
];

/// Light sub-tabs displayed inside Home (Albums lives in the sidebar Library section).
pub const HOME_TABS: [(&str, Key); 3] = [
    (BROWSE_HOME, Key::BrowseHome),
    (BROWSE_EXPLORE, Key::BrowseExplore),
    (BROWSE_HISTORY, Key::BrowseHistory),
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

/// Show the quiet `Home / Explore / History` tab row inside Home, centred to `CONTENT_MAX_PAGE`.
pub fn show(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    active_tab: GuiTab,
    browse_target: &str,
) -> Option<NavPick> {
    let mut pick = None;
    let avail_w = ui.available_width();
    let target_w = avail_w.clamp(160.0, crate::tokens::CONTENT_MAX_PAGE);
    let pad_left = ((avail_w - target_w) * 0.5).max(0.0);
    ui.horizontal(|ui| {
        if pad_left > 0.0 {
            ui.add_space(pad_left);
        }
        ui.allocate_ui_with_layout(
            egui::vec2(target_w, crate::tokens::CONTROL_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("home_sub_tabs_scroll")
                    .max_width(target_w - crate::tokens::ICON_TARGET - crate::tokens::SPACE_MD)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = crate::tokens::SPACE_XS;
                            for (id, key) in HOME_TABS {
                                let selected =
                                    is_selected_destination(active_tab, browse_target, id);
                                let label = tr(lang, key);
                                if crate::studio_menu::neutral_tab_button(
                                    ui, pal, label, selected, label,
                                )
                                .clicked()
                                {
                                    pick = Some(NavPick::Browse(id));
                                }
                            }
                        });
                    });
                // Refresh reopens the page these tabs show, so it needs no row of its own.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = tr(lang, Key::BrowseRefresh);
                    let icon = crate::icons::Icon::Refresh;
                    let refresh =
                        crate::views::buttons::icon_button(ui, pal, icon, label, false, true);
                    if refresh.clicked()
                        && let Some((id, _)) = HOME_TABS.iter().find(|(id, _)| *id == browse_target)
                    {
                        pick = Some(NavPick::Browse(id));
                    }
                });
            },
        );
    });
    let sep_y = ui.cursor().top() + crate::tokens::SPACE_XS;
    let sep_left = ui.max_rect().left() + pad_left;
    ui.painter().line_segment(
        [
            egui::pos2(sep_left, sep_y),
            egui::pos2(sep_left + target_w, sep_y),
        ],
        egui::Stroke::new(1.0_f32, pal.border_subtle),
    );
    ui.add_space(crate::tokens::SPACE_MD);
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
    fn home_tabs_only_contain_home_explore_and_history() {
        let ids: Vec<&str> = HOME_TABS.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, vec![BROWSE_HOME, BROWSE_EXPLORE, BROWSE_HISTORY]);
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

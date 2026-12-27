//! Source-mode sidebar groups (`Home/Radio/Local`, `Library`, `Local-only`, `Watch/Downloads/Studio`).

use eframe::egui;
use ytm_core::{BROWSE_HOME, BROWSE_LIKED_ALBUMS};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::local_state::LocalSubView;
use crate::shell_icons::{NavGlyph, ShellIcon};
use crate::sidebar_row::{nav_row, section_caption};
use crate::state::GuiTab;
use crate::tab_bar::{Workspace, workspace_of};
use crate::theme::Palette;
use crate::tokens;

/// Navigation action emitted when a sidebar item is clicked or activated by keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SidebarAction {
    Home,
    Tab(GuiTab),
    LikedSongs,
    LibraryAlbums,
    LocalSub(LocalSubView),
    ModePicker,
}

/// Render the top group of the full V2 sidebar (`Home`, `Radio`, `Local files`).
pub(crate) fn render_full_top_group(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    active_tab: GuiTab,
    browse_target: &str,
    expanded: bool,
) -> Option<SidebarAction> {
    let mut act = None;
    let home_selected = active_tab == GuiTab::Browse && browse_target != BROWSE_LIKED_ALBUMS;
    if nav_row(
        ui,
        pal,
        NavGlyph::Shell(ShellIcon::Home),
        txt(lang, "Ana sayfa", "Home"),
        home_selected,
        expanded,
        None,
    )
    .clicked()
    {
        act = Some(SidebarAction::Home);
    }
    if nav_row(
        ui,
        pal,
        NavGlyph::Std(Icon::Radio),
        txt(lang, "Radyo", "Radio"),
        active_tab == GuiTab::Radio,
        expanded,
        None,
    )
    .clicked()
    {
        act = Some(SidebarAction::Tab(GuiTab::Radio));
    }
    if nav_row(
        ui,
        pal,
        NavGlyph::Std(Icon::Music),
        txt(lang, "Yerel dosyalar", "Local files"),
        active_tab == GuiTab::LocalLibrary,
        expanded,
        None,
    )
    .clicked()
    {
        act = Some(SidebarAction::Tab(GuiTab::LocalLibrary));
    }
    let _ = BROWSE_HOME;
    act
}

/// Render the `Library` section (`Liked songs`, `Albums`).
pub(crate) fn render_library_group(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    active_tab: GuiTab,
    browse_target: &str,
    selected_playlist_id: Option<&str>,
    expanded: bool,
) -> Option<SidebarAction> {
    let mut act = None;
    if expanded {
        section_caption(ui, pal, txt(lang, "Kitaplık", "Library"));
    } else {
        ui.add_space(tokens::SPACE_MD);
    }
    let liked_selected = active_tab == GuiTab::Inspector
        && selected_playlist_id.is_some_and(|id| id.eq_ignore_ascii_case("LM"));
    if nav_row(
        ui,
        pal,
        NavGlyph::Std(Icon::Heart),
        txt(lang, "Beğenilenler", "Liked songs"),
        liked_selected,
        expanded,
        None,
    )
    .clicked()
    {
        act = Some(SidebarAction::LikedSongs);
    }
    let albums_selected = active_tab == GuiTab::Browse && browse_target == BROWSE_LIKED_ALBUMS;
    if nav_row(
        ui,
        pal,
        NavGlyph::Shell(ShellIcon::Disc),
        txt(lang, "Albümler", "Albums"),
        albums_selected,
        expanded,
        None,
    )
    .clicked()
    {
        act = Some(SidebarAction::LibraryAlbums);
    }
    act
}

/// Render the local-only sidebar entries matching the mode picker description.
pub(crate) fn render_local_only_group(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    active_tab: GuiTab,
    local_sub: LocalSubView,
    expanded: bool,
) -> Option<SidebarAction> {
    let mut act = None;
    let in_local = active_tab == GuiTab::LocalLibrary;
    if nav_row(
        ui,
        pal,
        NavGlyph::Std(Icon::Music),
        txt(lang, "Yerel dosyalar", "Local files"),
        in_local && local_sub == LocalSubView::Songs,
        expanded,
        None,
    )
    .clicked()
    {
        act = Some(SidebarAction::LocalSub(LocalSubView::Songs));
    }
    if expanded {
        section_caption(ui, pal, txt(lang, "Kitaplık", "Library"));
    } else {
        ui.add_space(tokens::SPACE_MD);
    }
    for (sub, glyph, label) in [
        (
            LocalSubView::Favorites,
            NavGlyph::Std(Icon::Heart),
            txt(lang, "Beğenilenler", "Favorites"),
        ),
        (
            LocalSubView::Albums,
            NavGlyph::Shell(ShellIcon::Disc),
            txt(lang, "Albümler", "Albums"),
        ),
        (
            LocalSubView::Artists,
            NavGlyph::Std(Icon::User),
            txt(lang, "Sanatçılar", "Artists"),
        ),
        (
            LocalSubView::Playlists,
            NavGlyph::Std(Icon::ListMusic),
            txt(lang, "Listeler", "Playlists"),
        ),
    ] {
        if nav_row(
            ui,
            pal,
            glyph,
            label,
            in_local && local_sub == sub,
            expanded,
            None,
        )
        .clicked()
        {
            act = Some(SidebarAction::LocalSub(sub));
        }
    }
    act
}

/// Render pinned bottom rows (`Watch`, `Downloads`, `Studio`).
pub(crate) fn render_bottom_group(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    active_tab: GuiTab,
    running_downloads: usize,
    expanded: bool,
) -> Option<SidebarAction> {
    let mut act = None;
    let badge = (running_downloads > 0).then_some(running_downloads);
    if nav_row(
        ui,
        pal,
        NavGlyph::Std(Icon::Monitor),
        txt(lang, "İzle", "Watch"),
        active_tab == GuiTab::Watch,
        expanded,
        None,
    )
    .clicked()
    {
        act = Some(SidebarAction::Tab(GuiTab::Watch));
    }
    if nav_row(
        ui,
        pal,
        NavGlyph::Std(Icon::Download),
        txt(lang, "İndirilenler", "Downloads"),
        active_tab == GuiTab::Download,
        expanded,
        badge,
    )
    .clicked()
    {
        act = Some(SidebarAction::Tab(GuiTab::Download));
    }
    if nav_row(
        ui,
        pal,
        NavGlyph::Shell(ShellIcon::Sliders),
        txt(lang, "Stüdyo", "Studio"),
        workspace_of(active_tab) == Workspace::Studio,
        expanded,
        None,
    )
    .clicked()
    {
        act = Some(SidebarAction::Tab(Workspace::Studio.default_tab()));
    }
    act
}

/// Quiet "Add source" entry shown only in restricted source modes (Radio / Local / Watch).
pub(crate) fn render_add_source_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    expanded: bool,
) -> Option<SidebarAction> {
    nav_row(
        ui,
        pal,
        NavGlyph::Std(Icon::Plus),
        txt(lang, "Kaynak ekle", "Add source"),
        false,
        expanded,
        None,
    )
    .clicked()
    .then_some(SidebarAction::ModePicker)
}

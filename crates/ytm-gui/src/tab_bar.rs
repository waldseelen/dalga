use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::state::GuiTab;
use crate::theme::Palette;
use eframe::egui;

/// Workspaces grouping related tabs. The first five preserve `Ctrl+1..5` shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Workspace {
    HomeExplore,
    Radio,
    LocalLibrary,
    Watch,
    Download,
    LibraryPlaylist,
    Studio,
    SettingsAuth,
}

impl Workspace {
    pub const ALL: [Self; 8] = [
        Self::HomeExplore,
        Self::Radio,
        Self::LocalLibrary,
        Self::Watch,
        Self::Download,
        Self::LibraryPlaylist,
        Self::Studio,
        Self::SettingsAuth,
    ];

    #[must_use]
    pub const fn label(self, lang: ResolvedLang) -> &'static str {
        match self {
            Self::HomeExplore => txt(lang, "Ana sayfa", "Home"),
            Self::Radio => tr(lang, Key::RadioTitle),
            Self::LocalLibrary => txt(lang, "Yerel dosyalar", "Local files"),
            Self::Watch => tr(lang, Key::WatchTitle),
            Self::Download => tr(lang, Key::DlTitle),
            Self::LibraryPlaylist => txt(lang, "Kitaplık", "Library"),
            Self::Studio => tr(lang, Key::NavStudio),
            Self::SettingsAuth => tr(lang, Key::SidebarSettings),
        }
    }

    #[must_use]
    pub const fn default_tab(self) -> GuiTab {
        match self {
            Self::HomeExplore => GuiTab::Browse,
            Self::Radio => GuiTab::Radio,
            Self::LocalLibrary => GuiTab::LocalLibrary,
            Self::Watch => GuiTab::Watch,
            Self::Download => GuiTab::Download,
            Self::LibraryPlaylist => GuiTab::Inspector,
            Self::Studio => GuiTab::Dedupe,
            Self::SettingsAuth => GuiTab::Settings,
        }
    }

    #[must_use]
    pub const fn sub_tabs(self) -> &'static [GuiTab] {
        match self {
            Self::HomeExplore => &[GuiTab::Browse, GuiTab::Search, GuiTab::QueueLyrics],
            Self::Radio => &[GuiTab::Radio],
            Self::LocalLibrary => &[GuiTab::LocalLibrary],
            Self::Watch => &[GuiTab::Watch],
            Self::Download => &[GuiTab::Download],
            Self::LibraryPlaylist => &[GuiTab::Inspector],
            Self::Studio => &[
                GuiTab::Dedupe,
                GuiTab::SmartRoute,
                GuiTab::Sort,
                GuiTab::SetOps,
                GuiTab::Health,
                GuiTab::GenreSplit,
                GuiTab::Sync,
                GuiTab::Snapshots,
            ],
            Self::SettingsAuth => &[GuiTab::Settings, GuiTab::Auth],
        }
    }
}

#[must_use]
pub const fn workspace_of(tab: GuiTab) -> Workspace {
    match tab {
        GuiTab::Browse | GuiTab::Search | GuiTab::QueueLyrics => Workspace::HomeExplore,
        GuiTab::Radio => Workspace::Radio,
        GuiTab::LocalLibrary => Workspace::LocalLibrary,
        GuiTab::Watch => Workspace::Watch,
        GuiTab::Download => Workspace::Download,
        GuiTab::Inspector => Workspace::LibraryPlaylist,
        GuiTab::Dedupe
        | GuiTab::SmartRoute
        | GuiTab::Sort
        | GuiTab::SetOps
        | GuiTab::Health
        | GuiTab::GenreSplit
        | GuiTab::Snapshots
        | GuiTab::Sync => Workspace::Studio,
        GuiTab::Auth | GuiTab::Settings => Workspace::SettingsAuth,
    }
}

#[must_use]
pub const fn tab_tooltip(tab: GuiTab, lang: ResolvedLang) -> &'static str {
    match tab {
        GuiTab::Browse => txt(
            lang,
            "YouTube Music ana sayfası, keşfet, geçmiş ve kitaplık albümleri.",
            "Browse YouTube Music Home, Explore, History, and Library Albums.",
        ),
        GuiTab::Radio => txt(
            lang,
            "Dünyadan canlı radyolar, favoriler ve M3U8/XSPF listeleri.",
            "Stream live global radio stations via Radio Browser, favorites, and M3U8/XSPF.",
        ),
        GuiTab::LocalLibrary => txt(
            lang,
            "Bilgisayarındaki müzik klasörleri, albümler, sanatçılar ve listeler.",
            "Browse watched local music folders, albums, artists, and local M3U8 playlists.",
        ),
        GuiTab::Watch => txt(
            lang,
            "Video adresini mpv video penceresinde oynat.",
            "Stream video URLs directly in the borderless mpv video window.",
        ),
        GuiTab::Download => txt(
            lang,
            "Video veya ses indir (yt-dlp + ffmpeg).",
            "Probe media URLs and download video or audio via yt-dlp + ffmpeg.",
        ),
        GuiTab::Search => txt(
            lang,
            "YouTube Music kataloğunda şarkı, video, albüm, sanatçı ve liste ara.",
            "Full YouTube Music catalog search across Songs, Videos, Albums, Artists, Playlists.",
        ),
        GuiTab::QueueLyrics => txt(
            lang,
            "Çalma sırası, radyo başlatma ve şarkı sözleri.",
            "Manage playback queue, Start Radio, and inspect synced/plain lyrics.",
        ),
        GuiTab::Inspector => txt(
            lang,
            "Listenin şarkılarını gör, sırala, kaydet ve iki listeyi yan yana karşılaştır.",
            "Inspect playlist tracks, sort columns, save permanent order, and open Split Diff.",
        ),
        GuiTab::SetOps => txt(
            lang,
            "İki listeyi birleştir, ortak şarkılarını veya farkını bul.",
            "Compute Union, Intersection, or Difference (A - B) across two playlists.",
        ),
        GuiTab::Sort => txt(
            lang,
            "Listeyi sanatçı, albüm, yıl veya türe göre en az taşımayla sırala.",
            "Multi-key sorting (Artist, Album, Year, Genre) using minimal LIS moves.",
        ),
        GuiTab::Dedupe => txt(
            lang,
            "Aynı şarkının kopyalarını bul ve kaldır.",
            "Detect and remove duplicate tracks or redundant UGC/ATV versions.",
        ),
        GuiTab::SmartRoute => txt(
            lang,
            "Büyük bir listedeki şarkıları sanatçı, albüm veya ada göre ilgili listelere dağıt.",
            "Distribute tracks from a large pool into matching playlists by Artist, Album, or Title.",
        ),
        GuiTab::Health => txt(
            lang,
            "Silinmiş veya kullanılamayan şarkıları bul, resmi sürümleriyle değiştir.",
            "Scan for unavailable/greyed-out tracks and upgrade UGC to Official ATV.",
        ),
        GuiTab::GenreSplit => txt(
            lang,
            "Şarkıları türlerine göre ayrı listelere böl.",
            "Classify tracks via MusicBrainz/Deezer tags and split into genre playlists.",
        ),
        GuiTab::Snapshots => txt(
            lang,
            "Her değişiklikten önce alınan yerel yedekleri gör ve geri yükle.",
            "Inspect local pre-mutation SQLite backups, visual diffs, and restore any snapshot.",
        ),
        GuiTab::Sync => txt(
            lang,
            "YouTube Music'e gönderilmeyi bekleyen değişiklikler.",
            "Full-page staged mutation preview & verified POST dispatch.",
        ),
        GuiTab::Auth => txt(
            lang,
            "YouTube Music hesabını bağla ve ses kalitesini seç.",
            "Connect your YouTube Music account and choose the audio quality.",
        ),
        GuiTab::Settings => txt(
            lang,
            "Uygulama ayarları.",
            "Configure MutationPolicy, InnerTube pacing, and enrichment options.",
        ),
    }
}

/// Renders contextual workspace tabs: Studio uses the single-line overflowing row,
/// Settings/Account shows a quiet two-item switch; single-tab views show nothing.
pub fn show_tab_bar(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    active_tab: &mut GuiTab,
    sync_len: usize,
) {
    let active_ws = workspace_of(*active_tab);
    if active_ws == Workspace::Studio {
        crate::studio_menu::show_studio_bar(ui, pal, lang, active_tab, sync_len);
        return;
    }
    let subs = active_ws.sub_tabs();
    if subs.len() <= 1 {
        return;
    }

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = crate::tokens::SPACE_XS;
        for &sub in subs {
            let selected = *active_tab == sub;
            let resp = crate::studio_menu::neutral_tab_button(
                ui,
                pal,
                sub.label(lang),
                selected,
                tab_tooltip(sub, lang),
            );
            if resp.clicked() {
                *active_tab = sub;
            }
        }
    });
    ui.add_space(crate::tokens::SPACE_XS);
    ui.separator();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_workspace_groups_tools_changes_and_backups() {
        let subs = Workspace::Studio.sub_tabs();
        assert_eq!(subs.len(), 8);
        assert!(subs.contains(&GuiTab::Dedupe));
        assert!(subs.contains(&GuiTab::SmartRoute));
        assert!(subs.contains(&GuiTab::Sort));
        assert!(subs.contains(&GuiTab::SetOps));
        assert!(subs.contains(&GuiTab::Health));
        assert!(subs.contains(&GuiTab::GenreSplit));
        assert!(subs.contains(&GuiTab::Sync));
        assert!(subs.contains(&GuiTab::Snapshots));
    }

    #[test]
    fn every_gui_tab_maps_to_a_workspace_and_sub_tab() {
        for tab in GuiTab::ALL {
            for lang in [ResolvedLang::En, ResolvedLang::Tr] {
                assert!(!tab_tooltip(tab, lang).trim().is_empty());
            }
            let ws = workspace_of(tab);
            assert!(
                ws.sub_tabs().contains(&tab),
                "tab {tab:?} missing from workspace {ws:?} sub_tabs"
            );
        }
    }
}

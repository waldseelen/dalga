use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::state::GuiTab;
use eframe::egui::{self, Color32};

/// Five primary workspaces replacing the legacy 11-tab flat strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Workspace {
    HomeExplore,
    Radio,
    LocalLibrary,
    Watch,
    Download,
    LibraryPlaylist,
    StudioTools,
    SafetyHistory,
    SettingsAuth,
}

impl Workspace {
    pub const ALL: [Self; 9] = [
        Self::HomeExplore,
        Self::Radio,
        Self::LocalLibrary,
        Self::Watch,
        Self::Download,
        Self::LibraryPlaylist,
        Self::StudioTools,
        Self::SafetyHistory,
        Self::SettingsAuth,
    ];

    #[must_use]
    pub const fn label(self, lang: ResolvedLang) -> &'static str {
        match self {
            Self::HomeExplore => "YouTube Music",
            Self::Radio => tr(lang, Key::RadioTitle),
            Self::LocalLibrary => txt(lang, "Yerel Dosyalar", "Local Files"),
            Self::Watch => tr(lang, Key::WatchTitle),
            Self::Download => tr(lang, Key::DlTitle),
            Self::LibraryPlaylist => txt(lang, "Kitaplık ve Liste", "Library & Playlist"),
            Self::StudioTools => txt(lang, "Liste Araçları", "Studio Tools"),
            Self::SafetyHistory => txt(lang, "Yedek ve Geçmiş", "Safety & History"),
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
            Self::StudioTools => GuiTab::Dedupe,
            Self::SafetyHistory => GuiTab::Snapshots,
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
            Self::StudioTools => &[
                GuiTab::Dedupe,
                GuiTab::SmartRoute,
                GuiTab::Sort,
                GuiTab::SetOps,
                GuiTab::Health,
                GuiTab::GenreSplit,
            ],
            Self::SafetyHistory => &[GuiTab::Snapshots, GuiTab::Sync],
            Self::SettingsAuth => &[GuiTab::Settings, GuiTab::Auth],
        }
    }

    #[must_use]
    pub const fn accent(self) -> Color32 {
        match self {
            Self::HomeExplore => Color32::from_rgb(66, 150, 210),
            Self::Radio => Color32::from_rgb(220, 108, 72),
            Self::LocalLibrary => Color32::from_rgb(76, 168, 154),
            Self::Watch => Color32::from_rgb(138, 114, 214),
            Self::Download => Color32::from_rgb(72, 164, 198),
            Self::LibraryPlaylist => Color32::from_rgb(66, 168, 112),
            Self::StudioTools => Color32::from_rgb(206, 146, 56),
            Self::SafetyHistory => Color32::from_rgb(148, 120, 196),
            Self::SettingsAuth => Color32::from_rgb(122, 144, 178),
        }
    }

    #[must_use]
    pub const fn idle_fill(self) -> Color32 {
        match self {
            Self::HomeExplore => Color32::from_rgb(24, 34, 46),
            Self::Radio => Color32::from_rgb(46, 30, 26),
            Self::LocalLibrary => Color32::from_rgb(24, 40, 38),
            Self::Watch => Color32::from_rgb(32, 28, 46),
            Self::Download => Color32::from_rgb(24, 38, 44),
            Self::LibraryPlaylist => Color32::from_rgb(24, 40, 32),
            Self::StudioTools => Color32::from_rgb(44, 36, 24),
            Self::SafetyHistory => Color32::from_rgb(35, 30, 46),
            Self::SettingsAuth => Color32::from_rgb(30, 34, 42),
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
        | GuiTab::GenreSplit => Workspace::StudioTools,
        GuiTab::Snapshots | GuiTab::Sync => Workspace::SafetyHistory,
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

/// Renders Apple-style contextual sub-tabs when the active workspace has multiple views.
pub fn show_tab_bar(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    active_tab: &mut GuiTab,
    sync_len: usize,
) {
    let active_ws = workspace_of(*active_tab);
    let subs = active_ws.sub_tabs();
    if subs.len() <= 1 {
        return;
    }

    let center_strip = active_ws == Workspace::SettingsAuth;
    ui.horizontal_wrapped(|ui| {
        if center_strip {
            let avail_w = ui.available_width();
            let est_w = 130.0_f32;
            if avail_w > est_w + 16.0 {
                ui.add_space(((avail_w - est_w) * 0.5).max(0.0));
            }
        }
        for &sub in subs {
            let selected = *active_tab == sub;
            let label = if sub == GuiTab::Sync && sync_len > 0 {
                format!("{} ({sync_len})", sub.label(lang))
            } else {
                sub.label(lang).to_string()
            };
            if ui
                .selectable_label(selected, label)
                .on_hover_text(tab_tooltip(sub, lang))
                .clicked()
            {
                *active_tab = sub;
            }
        }
    });
    ui.separator();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_explore_workspace_is_labeled_youtube_music() {
        assert_eq!(
            Workspace::HomeExplore.label(ResolvedLang::Tr),
            "YouTube Music"
        );
        assert_eq!(Workspace::HomeExplore.default_tab(), GuiTab::Browse);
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

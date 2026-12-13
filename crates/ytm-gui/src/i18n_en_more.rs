use super::Key;

/// Second EN catalog file (the first one reached the 400-line cap); new keys go here.
pub(super) const fn lookup(key: Key) -> &'static str {
    match key {
        Key::BrowseHome => "Home",
        Key::BrowseExplore => "Explore",
        Key::BrowseHistory => "History",
        Key::BrowseLibraryAlbums => "Library Albums",
        Key::BrowseSearchTab => "Search",
        Key::BrowseQueueTab => "Queue & Lyrics",
        Key::BrowseRefresh => "Refresh",
        Key::BrowsePlayAll => "Play All",
        Key::BrowseQueueAll => "+ Queue All",
        Key::BrowseStageAll => "+ Stage All",
        Key::BrowseStagedFmt => "Staged {} tracks -> '{}'",
        Key::BrowseSeeAll => "See all ->",
        Key::BrowseLoadMore => "Load More",
        Key::BrowseRetry => "Retry",
        Key::BrowseIntro => {
            "Browse YouTube Music Home recommendations, Artist profiles, or Album pages."
        }
        Key::BrowseLoadHome => "Load Home Recommendations",
        Key::BrowseLoading => "Loading...",
        Key::BrowseKindHome => "Home",
        Key::BrowseKindArtist => "Artist",
        Key::BrowseKindAlbum => "Album",
        Key::BrowseKindPlaylist => "Playlist",
        Key::BrowseKindOther => "Browse",
        Key::SettingsAppModeUnset => "Not chosen yet (all sources available)",
        Key::SettingsUiScale => "Interface size",
        Key::SettingsUiScaleHint => "Also Ctrl +/- ; Ctrl 0 resets. Saved in config.toml.",
        Key::SettingsRadioHeading => "Radio",
        Key::SettingsAllowLanStreams => "Allow local-network radio streams",
        Key::SettingsAllowLanWarning => {
            "Off by default. When on, a station URL may point at devices on your home or office network (10.x, 172.16-31.x, 192.168.x, fd00::/8, *.local). A hostile playlist could then make Dalga contact those devices. Loopback, link-local and cloud-metadata addresses stay blocked either way. Only enable it for stations you run yourself."
        }
        Key::DlTorrentHint => {
            "Magnet links and .torrent files are downloaded with aria2c (optional tool)."
        }
        Key::DlTorrentNeedsAria2 => {
            "aria2c is not installed. Install it from System Check (optional tool) to download magnet links and .torrent files."
        }
        Key::DlTorrentInvalid => {
            "Only magnet: links with a valid info hash and existing .torrent files (full path) are supported."
        }
        Key::DlTorrentBadFolder => "The download folder does not exist. Pick an existing folder.",
        _ => "",
    }
}

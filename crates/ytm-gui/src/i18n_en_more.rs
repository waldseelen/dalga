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
        Key::AuthBrowserTitle => "Import from a browser",
        Key::AuthBrowserNote => {
            "Uses the YouTube Music sign-in already saved in a local browser. Firefox works best; Chrome, Edge and Brave may refuse. If it fails, use the manual steps below."
        }
        Key::AuthManualTitle => "Manual import (works with any browser)",
        Key::AuthHowStep1 => {
            "1. Sign in at music.youtube.com, press F12, open the Network tab and press F5."
        }
        Key::AuthHowStep2 => {
            "2. Right-click a request whose name starts with 'browse' -> Copy -> Copy as cURL (or Copy request headers)."
        }
        Key::AuthHowStep3 => "3. Paste it below (Ctrl+V) and press Verify & Save Credentials.",
        Key::AuthHowFile => {
            "Or export cookies.txt with a browser extension while signed in, then press Import from File... and pick it."
        }
        Key::AuthPasteHint => "Paste what you copied, or a file path, here",
        Key::AuthFileHover => {
            "Opens a file picker for cookies.txt, headers or browser.json. A file path typed in the box is used directly."
        }
        Key::AuthErrorHeading => "Import failed (select the text to copy it):",
        Key::AuthCopyError => "Copy error",
        Key::AuthDismissError => "Dismiss",
        Key::LyricsTitle => "Lyrics",
        Key::LyricsReload => "Reload",
        Key::LyricsPlayToFetch => "Play a track to see its lyrics.",
        Key::LyricsLoading => "Loading lyrics...",
        Key::LyricsUnavailable => "No lyrics found for this track.",
        Key::LyricsInstrumental => "Instrumental",
        Key::LyricsResumeScroll => "Resume auto-scroll",
        Key::LyricsTiming => "Timing",
        Key::LyricsTimingReset => "Reset",
        Key::LyricsTimingHint => "Shift the lyrics earlier (-) or later (+) for this track.",
        Key::LyricsSeekHint => "Click to jump to this line",
        Key::LyricsSourceYtm => "YouTube Music",
        Key::LyricsSourceLrclib => "LRCLIB",
        Key::LyricsSourceCaptions => "YouTube captions",
        Key::LyricsSourceLocal => "Local file",
        Key::LyricsSourceCycleHint => "Switch lyrics source for this track",
        Key::PlayerConnecting => "Connecting…",
        Key::PlayerBuffering => "Buffering…",
        Key::AuthUnreachable => "Can't reach YouTube. Check your connection, then try again.",
        Key::AuthCheckFailed => "Couldn't check your YouTube sign-in.",
        Key::AuthTryAgain => "Try again",
        Key::AuthChecking => "Checking your sign-in…",
        Key::AccountConnect => "Connect",
        Key::AccountReconnect => "Reconnect",
        Key::AccountCancel => "Cancel",
        Key::AccountConnected => "Connected",
        Key::AccountNotConnected => "Not connected",
        Key::AccountExpired => "Sign-in ended",
        Key::AccountUnreachable => "Can't reach YouTube",
        Key::AccountConnecting => "Connecting…",
        Key::AccountOpeningBrowser => "Opening your browser…",
        Key::AccountWaitingBrowser => {
            "Waiting for the browser… Allow Dalga there, and sign in to YouTube Music if asked."
        }
        Key::AccountVerifying => "Verifying…",
        Key::AccountOtherWays => "Other ways to sign in",
        Key::AccountNoAnswer => "No answer from extension",
        Key::AccountNoExtension => {
            "The browser extension didn't answer — is it installed and enabled?"
        }
        Key::AccountConfirmBrowser => "Continue in your browser: allow Dalga to use your sign-in.",
        Key::AccountSignInBrowser => {
            "Sign in to YouTube Music in your browser. Dalga will pick it up."
        }
        Key::StatusTitle => "System status",
        Key::StatusOpenHint => "Click for system status and recent messages",
        Key::StatusAccount => "Account",
        Key::StatusYouTube => "YouTube",
        Key::StatusLibrary => "Library",
        Key::StatusMusic => "Playback",
        Key::StatusRadioList => "Radio list",
        Key::StatusLocal => "Local files",
        Key::StatusDownloads => "Downloads",
        Key::StatusCache => "Saved copies",
        Key::StatusTasks => "Background tasks",
        Key::StatusUnchecked => "Not checked yet",
        Key::StatusNothing => "Nothing running",
        Key::StatusAnswering => "Answering",
        Key::StatusFailing => "Requests are failing; saved copies are shown",
        Key::StatusPlaying => "Playing",
        Key::StatusPaused => "Paused",
        Key::StatusStopped => "Stopped",
        Key::StatusScanning => "Scanning folders...",
        Key::StatusSavedPage => "The page on screen is a saved copy",
        Key::StatusSearchMsFmt => "last search {} ms",
        Key::StatusStagedFmt => "{} staged changes waiting",
        Key::StatusDownloadsFmt => "{} running, {} waiting, {} failed",
        Key::StatusStationsFmt => "{} stations",
        Key::StatusPlaylistsFmt => "{} playlists",
        Key::SidebarNoLists => "No playlists in your library.",
        Key::SidebarNoMatch => "No list matches the filter.",
        Key::PlaylistPartialFmt => {
            "{} tracks so far; editing unlocks when the whole list has loaded."
        }
        _ => "",
    }
}

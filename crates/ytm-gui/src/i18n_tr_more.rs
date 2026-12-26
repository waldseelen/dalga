use super::Key;

/// Second TR catalog file (the first one reached the 400-line cap); new keys go here.
/// All entries use proper Turkish spelling (UTF-8).
pub(super) const fn lookup(key: Key) -> &'static str {
    match key {
        Key::BrowseHome => "Ana Sayfa",
        Key::BrowseExplore => "Keşfet",
        Key::BrowseHistory => "Geçmiş",
        Key::BrowseLibraryAlbums => "Kütüphane Albümleri",
        Key::BrowseSearchTab => "Ara",
        Key::BrowseQueueTab => "Sıra ve Sözler",
        Key::BrowseRefresh => "Yenile",
        Key::BrowsePlayAll => "Tümünü Çal",
        Key::BrowseQueueAll => "+ Hepsini Sıraya Ekle",
        Key::BrowseStageAll => "+ Hepsini Hazırla",
        Key::BrowseStagedFmt => "{} şarkı hazırlandı -> '{}'",
        Key::BrowseSeeAll => "Tümünü gör ->",
        Key::BrowseLoadMore => "Daha Fazla Yükle",
        Key::BrowseRetry => "Tekrar Dene",
        Key::BrowseIntro => {
            "YouTube Music ana sayfa önerilerine, sanatçı profillerine veya albüm sayfalarına göz at."
        }
        Key::BrowseLoadHome => "Ana Sayfa Önerilerini Yükle",
        Key::BrowseLoading => "Yükleniyor...",
        Key::BrowseKindHome => "Ana Sayfa",
        Key::BrowseKindArtist => "Sanatçı",
        Key::BrowseKindAlbum => "Albüm",
        Key::BrowseKindPlaylist => "Çalma Listesi",
        Key::BrowseKindOther => "Göz At",
        Key::SettingsAppModeUnset => "Henüz seçilmedi (tüm kaynaklar açık)",
        Key::SettingsUiScale => "Arayüz boyutu",
        Key::SettingsUiScaleHint => {
            "Ctrl +/- ile de değişir; Ctrl 0 sıfırlar. config.toml'a kaydedilir."
        }
        Key::SettingsRadioHeading => "Radyo",
        Key::SettingsAllowLanStreams => "Yerel ağ radyo yayınlarına izin ver",
        Key::SettingsAllowLanWarning => {
            "Varsayılan olarak kapalı. Açıkken bir istasyon adresi ev veya ofis ağındaki cihazları (10.x, 172.16-31.x, 192.168.x, fd00::/8, *.local) gösterebilir; kötü niyetli bir liste Dalga'nın bu cihazlara bağlanmasını sağlayabilir. Loopback, link-local ve bulut metadata adresleri her durumda engelli kalır. Yalnızca kendi çalıştırdığın istasyonlar için aç."
        }
        Key::DlTorrentHint => {
            "Magnet bağlantıları ve .torrent dosyaları aria2c ile indirilir (isteğe bağlı araç)."
        }
        Key::DlTorrentNeedsAria2 => {
            "aria2c kurulu değil. Magnet bağlantılarını ve .torrent dosyalarını indirmek için Sistem Kontrolü'ndeki komutla kurun (isteğe bağlı araç)."
        }
        Key::DlTorrentInvalid => {
            "Yalnızca geçerli bilgi özeti içeren magnet: bağlantıları ve var olan .torrent dosyaları (tam yol) desteklenir."
        }
        Key::DlTorrentBadFolder => "İndirme klasörü yok. Var olan bir klasör seçin.",
        Key::AuthBrowserTitle => "Tarayıcıdan içeri aktar",
        Key::AuthBrowserNote => {
            "Yerel bir tarayıcıda kayıtlı YouTube Music oturumunu kullanır. En iyi Firefox çalışır; Chrome, Edge ve Brave reddedebilir. Olmazsa aşağıdaki elle adımları kullan."
        }
        Key::AuthManualTitle => "Elle aktar (her tarayıcıda çalışır)",
        Key::AuthHowStep1 => {
            "1. music.youtube.com'da oturum aç, F12'ye bas, Network sekmesini aç ve F5'e bas."
        }
        Key::AuthHowStep2 => {
            "2. Adı 'browse' ile başlayan bir isteğe sağ tıkla -> Copy -> Copy as cURL (veya Copy request headers)."
        }
        Key::AuthHowStep3 => "3. Aşağıya yapıştır (Ctrl+V) ve Doğrula ve Kaydet'e bas.",
        Key::AuthHowFile => {
            "Ya da oturum açıkken bir tarayıcı eklentisiyle cookies.txt dışa aktar, sonra Dosyadan İçeri Aktar...'a basıp seç."
        }
        Key::AuthPasteHint => "Kopyaladığını veya bir dosya yolunu buraya yapıştır",
        Key::AuthFileHover => {
            "cookies.txt, başlıklar veya browser.json için dosya seçici açar. Kutuya yazılan dosya yolu doğrudan kullanılır."
        }
        Key::AuthErrorHeading => "Aktarma başarısız (kopyalamak için metni seç):",
        Key::AuthCopyError => "Hatayı kopyala",
        Key::AuthDismissError => "Kapat",
        Key::LyricsTitle => "Sözler",
        Key::LyricsReload => "Yenile",
        Key::LyricsPlayToFetch => "Sözleri görmek için bir parça çal.",
        Key::LyricsLoading => "Sözler yükleniyor...",
        Key::LyricsUnavailable => "Bu parça için söz bulunamadı.",
        Key::LyricsInstrumental => "Enstrümantal",
        Key::LyricsResumeScroll => "Otomatik kaydırmayı sürdür",
        Key::LyricsTiming => "Zamanlama",
        Key::LyricsTimingReset => "Sıfırla",
        Key::LyricsTimingHint => "Bu parça için sözleri öne (-) veya geriye (+) kaydır.",
        Key::LyricsSeekHint => "Bu satıra atlamak için tıkla",
        Key::LyricsSourceYtm => "YouTube Music",
        Key::LyricsSourceLrclib => "LRCLIB",
        Key::LyricsSourceCaptions => "YouTube altyazıları",
        Key::LyricsSourceLocal => "Yerel dosya",
        Key::LyricsSourceCycleHint => "Bu parça için söz kaynağını değiştir",
        Key::PlayerConnecting => "Bağlanıyor…",
        Key::PlayerBuffering => "Arabelleğe alınıyor…",
        Key::AuthUnreachable => "YouTube'a ulaşılamıyor. Bağlantını kontrol edip yeniden dene.",
        Key::AuthCheckFailed => "YouTube oturumun denetlenemedi.",
        Key::AuthTryAgain => "Yeniden dene",
        Key::AuthChecking => "Oturumun denetleniyor…",
        Key::AccountConnect => "Bağlan",
        Key::AccountReconnect => "Yeniden bağlan",
        Key::AccountCancel => "Vazgeç",
        Key::AccountConnected => "Bağlı",
        Key::AccountNotConnected => "Bağlı değil",
        Key::AccountExpired => "Oturum sona erdi",
        Key::AccountUnreachable => "YouTube'a ulaşılamıyor",
        Key::AccountConnecting => "Bağlanıyor…",
        Key::AccountOpeningBrowser => "Tarayıcın açılıyor…",
        Key::AccountWaitingBrowser => {
            "Tarayıcı bekleniyor… Orada Dalga'ya izin ver ve istenirse YouTube Music'e giriş yap."
        }
        Key::AccountVerifying => "Doğrulanıyor…",
        Key::AccountOtherWays => "Diğer giriş yolları",
        Key::AccountNoAnswer => "Eklenti yanıt vermedi",
        Key::AccountNoExtension => "Tarayıcı eklentisi yanıt vermedi — kurulu ve etkin mi?",
        Key::AccountConfirmBrowser => {
            "Tarayıcında devam et: Dalga'nın oturumunu kullanmasına izin ver."
        }
        Key::AccountSignInBrowser => "Tarayıcında YouTube Music'e giriş yap. Dalga kendisi alacak.",
        Key::StatusTitle => "Sistem durumu",
        Key::StatusOpenHint => "Sistem durumu ve son mesajlar için tıkla",
        Key::StatusAccount => "Hesap",
        Key::StatusYouTube => "YouTube",
        Key::StatusLibrary => "Kitaplık",
        Key::StatusMusic => "Oynatma",
        Key::StatusRadioList => "Radyo listesi",
        Key::StatusLocal => "Yerel dosyalar",
        Key::StatusDownloads => "İndirmeler",
        Key::StatusCache => "Kayıtlı kopyalar",
        Key::StatusTasks => "Arka plan işleri",
        Key::StatusUnchecked => "Henüz denetlenmedi",
        Key::StatusNothing => "Çalışan bir şey yok",
        Key::StatusAnswering => "Yanıt veriyor",
        Key::StatusFailing => "İstekler başarısız; kayıtlı kopyalar gösteriliyor",
        Key::StatusPlaying => "Çalıyor",
        Key::StatusPaused => "Duraklatıldı",
        Key::StatusStopped => "Durdu",
        Key::StatusScanning => "Klasörler taranıyor...",
        Key::StatusSavedPage => "Ekrandaki sayfa kayıtlı bir kopya",
        Key::StatusSearchMsFmt => "son arama {} ms",
        Key::StatusStagedFmt => "{} değişiklik onay bekliyor",
        Key::StatusDownloadsFmt => "{} çalışıyor, {} bekliyor, {} başarısız",
        Key::StatusStationsFmt => "{} istasyon",
        Key::StatusPlaylistsFmt => "{} çalma listesi",
        Key::SidebarNoLists => "Kitaplığında çalma listesi yok.",
        Key::SidebarNoMatch => "Filtreyle eşleşen liste yok.",
        Key::PlaylistPartialFmt => "Şimdilik {} parça; liste tamamlanınca düzenleme açılır.",
        _ => "",
    }
}

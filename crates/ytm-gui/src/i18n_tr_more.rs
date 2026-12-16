use super::Key;

/// Second TR catalog file (the first one reached the 400-line cap); new keys go here.
/// Older entries are ASCII-only; new ones use proper Turkish characters.
pub(super) const fn lookup(key: Key) -> &'static str {
    match key {
        Key::BrowseHome => "Ana Sayfa",
        Key::BrowseExplore => "Kesfet",
        Key::BrowseHistory => "Gecmis",
        Key::BrowseLibraryAlbums => "Kutuphane Albumleri",
        Key::BrowseSearchTab => "Ara",
        Key::BrowseQueueTab => "Sira ve Sozler",
        Key::BrowseRefresh => "Yenile",
        Key::BrowsePlayAll => "Tumunu Cal",
        Key::BrowseQueueAll => "+ Hepsini Siraya Ekle",
        Key::BrowseStageAll => "+ Hepsini Hazirla",
        Key::BrowseStagedFmt => "{} sarki hazirlandi -> '{}'",
        Key::BrowseSeeAll => "Tumunu gor ->",
        Key::BrowseLoadMore => "Daha Fazla Yukle",
        Key::BrowseRetry => "Tekrar Dene",
        Key::BrowseIntro => {
            "YouTube Music ana sayfa onerilerine, sanatci profillerine veya album sayfalarina goz at."
        }
        Key::BrowseLoadHome => "Ana Sayfa Onerilerini Yukle",
        Key::BrowseLoading => "Yukleniyor...",
        Key::BrowseKindHome => "Ana Sayfa",
        Key::BrowseKindArtist => "Sanatci",
        Key::BrowseKindAlbum => "Album",
        Key::BrowseKindPlaylist => "Calma Listesi",
        Key::BrowseKindOther => "Goz At",
        Key::SettingsAppModeUnset => "Henuz secilmedi (tum kaynaklar acik)",
        Key::SettingsUiScale => "Arayuz boyutu",
        Key::SettingsUiScaleHint => {
            "Ctrl +/- ile de degisir; Ctrl 0 sifirlar. config.toml'a kaydedilir."
        }
        Key::SettingsRadioHeading => "Radyo",
        Key::SettingsAllowLanStreams => "Yerel ag radyo yayinlarina izin ver",
        Key::SettingsAllowLanWarning => {
            "Varsayilan olarak kapali. Acikken bir istasyon adresi ev veya ofis agindaki cihazlari (10.x, 172.16-31.x, 192.168.x, fd00::/8, *.local) gosterebilir; kotu niyetli bir liste Dalga'nin bu cihazlara baglanmasini saglayabilir. Loopback, link-local ve bulut metadata adresleri her durumda engelli kalir. Yalnizca kendi calistirdigin istasyonlar icin ac."
        }
        Key::DlTorrentHint => {
            "Magnet baglantilari ve .torrent dosyalari aria2c ile indirilir (istege bagli arac)."
        }
        Key::DlTorrentNeedsAria2 => {
            "aria2c kurulu degil. Magnet baglantilarini ve .torrent dosyalarini indirmek icin Sistem Kontrolu'ndeki komutla kurun (istege bagli arac)."
        }
        Key::DlTorrentInvalid => {
            "Yalnizca gecerli bilgi ozeti iceren magnet: baglantilari ve var olan .torrent dosyalari (tam yol) desteklenir."
        }
        Key::DlTorrentBadFolder => "Indirme klasoru yok. Var olan bir klasor secin.",
        Key::AuthBrowserTitle => "Tarayicidan iceri aktar",
        Key::AuthBrowserNote => {
            "Yerel bir profildeki oturum acik YouTube cerezlerini okur. En iyi Firefox calisir; Chrome, Edge ve Brave reddedebilir (uygulamaya bagli sifreleme). Olmazsa asagidaki elle aktarmayi kullan."
        }
        Key::AuthManualTitle => "Elle aktar (her tarayicida calisir)",
        Key::AuthHowStep1 => {
            "1. music.youtube.com'da oturum ac, F12'ye bas, Network sekmesini ac ve F5'e bas."
        }
        Key::AuthHowStep2 => {
            "2. Bir 'youtubei/v1' istegine tikla, sag tik -> Copy -> Copy as cURL (veya Copy request headers)."
        }
        Key::AuthHowStep3 => "3. Asagiya yapistir (Ctrl+V) ve Dogrula ve Kaydet'e bas.",
        Key::AuthHowFile => {
            "Ya da oturum acikken bir tarayici eklentisiyle cookies.txt disa aktar, sonra Dosyadan Iceri Aktar...'a basip sec."
        }
        Key::AuthPasteHint => {
            "Istek basliklarini, bir cURL komutunu, Cookie metnini veya dosya yolunu buraya yapistir"
        }
        Key::AuthFileHover => {
            "cookies.txt, basliklar veya browser.json icin dosya secici acar. Kutuya yazilan dosya yolu dogrudan kullanilir."
        }
        Key::AuthErrorHeading => "Aktarma basarisiz (kopyalamak icin metni sec):",
        Key::AuthCopyError => "Hatayi kopyala",
        Key::AuthDismissError => "Kapat",
        Key::LyricsTitle => "Sozler",
        Key::LyricsReload => "Yenile",
        Key::LyricsPlayToFetch => "Sozleri gormek icin bir parca cal.",
        Key::LyricsLoading => "Sozler yukleniyor...",
        Key::LyricsUnavailable => "Bu parca icin soz bulunamadi.",
        Key::LyricsInstrumental => "Enstrumantal",
        Key::LyricsResumeScroll => "Otomatik kaydirmayi surdur",
        Key::LyricsTiming => "Zamanlama",
        Key::LyricsTimingReset => "Sifirla",
        Key::LyricsTimingHint => "Bu parca icin sozleri one (-) veya geriye (+) kaydir.",
        Key::LyricsSeekHint => "Bu satira atlamak icin tikla",
        Key::LyricsSourceYtm => "YouTube Music",
        Key::LyricsSourceLrclib => "LRCLIB",
        Key::LyricsSourceCaptions => "YouTube altyazilari",
        Key::LyricsSourceLocal => "Yerel dosya",
        Key::LyricsSourceCycleHint => "Bu parca icin soz kaynagini degistir",
        Key::PlayerConnecting => "Bağlanıyor…",
        Key::PlayerBuffering => "Arabelleğe alınıyor…",
        _ => "",
    }
}

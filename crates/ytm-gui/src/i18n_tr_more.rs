use super::Key;

/// Second TR catalog file (the first one reached the 400-line cap); new keys go here.
/// ASCII-only like the rest of the catalog.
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
        _ => "",
    }
}

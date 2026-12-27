use super::*;

#[test]
fn gui_app_config_defaults_missing_governance_fields() {
    let cfg: GuiAppConfig = toml::from_str("").expect("deserialize empty config");
    assert_eq!(cfg.mutation_policy, MutationPolicy::StrictLock);
    assert!(!cfg.auto_refresh_browser_cookies);
    assert_eq!(cfg.theme_mode, ThemeMode::System);
    assert_eq!(cfg.accent_palette, AccentPalette::Emerald);
    assert!(cfg.dynamic_accent);
    assert_eq!(cfg.ui_lang, UiLang::System);
    assert!(cfg.greetings_enabled);
    assert!((cfg.ticker_speed - 48.0).abs() < f32::EPSILON);
    assert!(!cfg.reduced_motion);
    assert!(cfg.preferred_external_browser.is_none());
    assert!(cfg.recent_searches.is_empty());
    assert!(cfg.tray_enabled);
    assert_eq!(cfg.close_action, WindowCloseAction::HideToTray);
    assert!(!cfg.mini_player_opacity_on_idle);
    assert!(cfg.mini_player_layouts.is_empty());
    assert!(cfg.app_mode.is_none());
    assert!(!cfg.nav_collapsed);
}

#[test]
fn v0_1_1_config_toml_fixture_loads_with_dalga_defaults() {
    let legacy_toml = include_str!("../../../config/config.example.toml");
    let cfg: GuiAppConfig = toml::from_str(legacy_toml).expect("deserialize v0.1.1 fixture");
    assert_eq!(cfg.innertube.hl, "en");
    assert_eq!(cfg.innertube.gl, "US");
    assert_eq!(cfg.innertube.mutation_chunk_size, 50);
    assert_eq!(cfg.theme_mode, ThemeMode::System);
    assert_eq!(cfg.accent_palette, AccentPalette::Emerald);
    assert!(cfg.dynamic_accent);
    assert_eq!(cfg.ui_lang, UiLang::System);
    assert!(cfg.greetings_enabled);
    assert!((cfg.ticker_speed - 48.0).abs() < f32::EPSILON);
    assert!(!cfg.reduced_motion);
}

#[test]
fn draft_revision_bumps_monotonically() {
    let mut rev = DraftRevision::default();
    assert_eq!(rev, DraftRevision(0));
    assert_eq!(rev.bump(), DraftRevision(1));
    assert_eq!(rev.bump(), DraftRevision(2));
}

#[test]
fn config_without_app_mode_loads_as_none() {
    // A config file written before the mode picker existed has no `app_mode` key.
    let mut json = serde_json::to_value(GuiAppConfig::default()).expect("default config json");
    json.as_object_mut()
        .expect("config object")
        .remove("app_mode");
    let cfg: GuiAppConfig = serde_json::from_value(json).expect("legacy config without app_mode");
    assert!(cfg.app_mode.is_none());
    assert!(!cfg.nav_collapsed);
}

#[test]
fn app_mode_round_trips_and_maps_to_tabs() {
    let cfg = GuiAppConfig {
        app_mode: Some(AppMode::LocalMusic),
        ..GuiAppConfig::default()
    };
    let json = serde_json::to_string(&cfg).expect("serialize config");
    let back: GuiAppConfig = serde_json::from_str(&json).expect("deserialize config");
    assert_eq!(back.app_mode, Some(AppMode::LocalMusic));
    assert_eq!(AppMode::Radio.tab(), GuiTab::Radio);
    assert_eq!(AppMode::LocalMusic.tab(), GuiTab::LocalLibrary);
    assert_eq!(AppMode::YouTubeMusic.tab(), GuiTab::Browse);
    assert!(!AppMode::Radio.yt_enabled());
    assert!(!AppMode::LocalMusic.yt_enabled());
    assert!(AppMode::YouTubeMusic.yt_enabled());
}

#[test]
fn search_tab_does_not_require_account_or_open_youtube_in_non_yt_modes() {
    assert!(!GuiTab::Search.requires_account());

    for mode in [AppMode::Radio, AppMode::LocalMusic, AppMode::WatchDownload] {
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
        let (_evt_tx, evt_rx) = std::sync::mpsc::channel();
        let mut app = crate::app::YtmGuiApp::init_with_channels(
            cmd_tx,
            evt_rx,
            "./backups".to_string(),
            None,
        );
        app.gui_config.app_mode = Some(mode);
        app.session = AsyncState::Idle;
        app.library = AsyncState::Idle;
        app.no_account = false;
        app.active_tab = GuiTab::Search;

        app.open_youtube_if_shown();
        assert!(
            cmd_rx.try_recv().is_err(),
            "mode {mode:?} must not send OpenYouTube when opening Search"
        );
    }
}

#[test]
fn search_tab_renders_local_results_without_account_in_all_modes() {
    use ytm_core::RadioStation;
    use ytm_store::LocalTrack;

    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
    let (_evt_tx, evt_rx) = std::sync::mpsc::channel();
    let mut app =
        crate::app::YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    app.local_lib.tracks = vec![LocalTrack {
        path: "/m/wave.flac".into(),
        mtime: 1,
        title: "Wave Local".into(),
        artist: "Nora".into(),
        album: "Tide".into(),
        duration_sec: Some(180),
        track_number: Some(1),
        cover_path: None,
    }]
    .into();
    app.radio.favorites.push(RadioStation {
        stationuuid: "r-wave".into(),
        name: "Wave FM".into(),
        url: "https://example.com/stream.mp3".into(),
        url_resolved: String::new(),
        homepage: String::new(),
        favicon: String::new(),
        countrycode: "TR".into(),
        country: "Turkey".into(),
        tags: "ambient".into(),
        codec: "MP3".into(),
        bitrate: 128,
        votes: 1,
        clickcount: 1,
        hls: false,
    });
    app.search_controller.query = "wave".into();
    app.catalog_query = "wave".into();
    app.active_tab = GuiTab::Search;
    app.no_account = true;

    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    ctx.enable_accesskit();

    let render = |app: &mut crate::app::YtmGuiApp| -> Vec<String> {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 800.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    crate::tab_router::show_central_panel(ui, app);
                });
            },
        );
        out.platform_output
            .accesskit_update
            .as_ref()
            .map(|u| {
                u.nodes
                    .iter()
                    .filter_map(|(_, n)| n.label().or_else(|| n.value()).map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };

    // Local-only without account: shows local & radio results, never the connect card.
    app.gui_config.app_mode = Some(AppMode::LocalMusic);
    let local_labels = render(&mut app);
    assert!(local_labels.iter().any(|l| l == "Wave Local"));
    assert!(local_labels.iter().any(|l| l == "Wave FM"));
    assert!(!local_labels.iter().any(|l| l == "Connect Account"));

    // Radio-only without account: shows radio station on initial filter without OpenYouTube.
    app.gui_config.app_mode = Some(AppMode::Radio);
    app.local_lib.tracks = Vec::new().into();
    let radio_labels = render(&mut app);
    assert!(radio_labels.iter().any(|l| l == "Wave FM"));
    assert!(!radio_labels.iter().any(|l| l == "Connect Account"));
    assert!(cmd_rx.try_recv().is_err());

    // YouTube mode without account: still shows local/radio AND offers Connect in YT section.
    app.gui_config.app_mode = Some(AppMode::YouTubeMusic);
    let yt_labels = render(&mut app);
    assert!(yt_labels.iter().any(|l| l == "Wave FM"));
    assert!(yt_labels.iter().any(|l| l == "Connect Account"));
}

#[test]
fn initial_catalog_filter_is_top() {
    let (cmd_tx, _cmd_rx) = std::sync::mpsc::channel();
    let (_evt_tx, evt_rx) = std::sync::mpsc::channel();
    let app =
        crate::app::YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    assert_eq!(app.catalog_filter, ytm_core::SearchFilter::Top);
}

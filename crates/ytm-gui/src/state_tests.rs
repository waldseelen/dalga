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
fn draft_revision_bump_and_session_state_default() {
    let mut rev = DraftRevision::default();
    assert_eq!(rev, DraftRevision(0));
    assert_eq!(rev.bump(), DraftRevision(1));
    assert_eq!(rev.bump(), DraftRevision(2));
    assert_eq!(SessionState::default(), SessionState::Unauthenticated);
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

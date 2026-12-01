use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ytm_core::ClientConfig;
use ytm_enrich::EnrichmentConfig;

use crate::auth_store::AudioQuality;
use crate::contracts::{AccentPalette, MiniPlayerGeometry, ThemeMode, UiLang, WindowCloseAction};
use crate::state::{AppMode, MutationPolicy};
use crate::worker_auth::BrowserKind;

fn default_true() -> bool {
    true
}

fn default_ticker_speed() -> f32 {
    48.0
}

fn default_radio_country() -> String {
    "TR".to_string()
}

/// Persisted TOML application settings loaded from `config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiAppConfig {
    pub innertube: ClientConfig,
    pub enrichment: EnrichmentConfig,
    pub preferred_browser: Option<BrowserKind>,
    pub audio_quality: AudioQuality,
    #[serde(default)]
    pub mutation_policy: MutationPolicy,
    #[serde(default)]
    pub auto_refresh_browser_cookies: bool,
    #[serde(default)]
    pub theme_mode: ThemeMode,
    #[serde(default)]
    pub accent_palette: AccentPalette,
    #[serde(default = "default_true")]
    pub dynamic_accent: bool,
    #[serde(default)]
    pub ui_lang: UiLang,
    #[serde(default = "default_true")]
    pub greetings_enabled: bool,
    #[serde(default = "default_ticker_speed")]
    pub ticker_speed: f32,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default)]
    pub preferred_external_browser: Option<String>,
    #[serde(default)]
    pub recent_searches: Vec<String>,
    #[serde(default = "default_true")]
    pub tray_enabled: bool,
    #[serde(default)]
    pub close_action: WindowCloseAction,
    #[serde(default)]
    pub favourite_playlist_id: Option<String>,
    #[serde(default)]
    pub notifications_enabled: bool,
    #[serde(default)]
    pub font_scale: f32,
    #[serde(default)]
    pub high_contrast: bool,
    #[serde(default)]
    pub mini_player_opacity_on_idle: bool,
    #[serde(default)]
    pub mini_player_layouts: HashMap<String, MiniPlayerGeometry>,
    #[serde(default = "default_radio_country")]
    pub radio_country: String,
    #[serde(default)]
    pub watched_folders: Vec<String>,
    #[serde(default)]
    pub system_check_done: bool,
    #[serde(default)]
    pub app_mode: Option<AppMode>,
    #[serde(default)]
    pub nav_collapsed: bool,
    #[serde(default)]
    pub custom_log_dir: Option<String>,
    #[serde(default)]
    pub inspect_columns: Box<crate::views::inspect_columns::ColumnPreferences>,
}

impl Default for GuiAppConfig {
    fn default() -> Self {
        Self {
            innertube: ClientConfig::default(),
            enrichment: EnrichmentConfig::default(),
            preferred_browser: None,
            audio_quality: AudioQuality::default(),
            mutation_policy: MutationPolicy::default(),
            auto_refresh_browser_cookies: false,
            theme_mode: ThemeMode::default(),
            accent_palette: AccentPalette::default(),
            dynamic_accent: true,
            ui_lang: UiLang::default(),
            greetings_enabled: true,
            ticker_speed: default_ticker_speed(),
            reduced_motion: false,
            preferred_external_browser: None,
            recent_searches: Vec::new(),
            tray_enabled: true,
            close_action: WindowCloseAction::default(),
            favourite_playlist_id: None,
            notifications_enabled: false,
            font_scale: 1.0,
            high_contrast: false,
            mini_player_opacity_on_idle: false,
            mini_player_layouts: HashMap::new(),
            radio_country: default_radio_country(),
            watched_folders: Vec::new(),
            system_check_done: false,
            app_mode: None,
            nav_collapsed: false,
            custom_log_dir: None,
            inspect_columns: Box::default(),
        }
    }
}

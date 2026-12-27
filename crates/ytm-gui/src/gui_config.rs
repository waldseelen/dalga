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

/// Smallest / largest persisted interface scale (same range as the keyboard zoom).
pub const UI_SCALE_MIN: f32 = 0.8;
pub const UI_SCALE_MAX: f32 = 2.0;
/// Sizes offered in Settings; every one is checked for overflow at 900x600.
pub const UI_SCALE_CHOICES: [f32; 4] = [0.9, 1.0, 1.1, 1.25];

fn default_ui_scale() -> f32 {
    1.0
}

/// Clamp a stored scale into the supported range; non-finite values fall back to `1.0`.
#[must_use]
pub fn sanitize_ui_scale(raw: f32) -> f32 {
    if raw.is_finite() {
        raw.clamp(UI_SCALE_MIN, UI_SCALE_MAX)
    } else {
        1.0
    }
}

fn default_radio_country() -> String {
    "TR".to_string()
}

/// Reading size of the synced and plain lyrics view (persisted in `config.toml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsTextSize {
    Small,
    #[default]
    Normal,
    Large,
}

impl LyricsTextSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Normal, Self::Large];

    /// Regular-weight synced lyric line font size (pt, before accessibility font scale).
    #[must_use]
    pub const fn line_pt(self) -> f32 {
        match self {
            Self::Small => 17.0,
            Self::Normal => 21.0,
            Self::Large => 25.0,
        }
    }

    /// Regular-weight plain lyric line font size (pt, before accessibility font scale).
    #[must_use]
    pub const fn plain_pt(self) -> f32 {
        match self {
            Self::Small => 14.0,
            Self::Normal => 16.0,
            Self::Large => 19.0,
        }
    }

    /// Vertical space between synced lyric lines (pt).
    #[must_use]
    pub const fn line_gap(self) -> f32 {
        match self {
            Self::Small => 12.0,
            Self::Normal => 16.0,
            Self::Large => 20.0,
        }
    }

    #[must_use]
    pub const fn label(self, lang: crate::i18n::ResolvedLang) -> &'static str {
        match self {
            Self::Small => crate::i18n::txt(lang, "Küçük", "Small"),
            Self::Normal => crate::i18n::txt(lang, "Normal", "Normal"),
            Self::Large => crate::i18n::txt(lang, "Büyük", "Large"),
        }
    }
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
    /// Interface zoom (1.0 = 100%); older configs without the key load as 1.0.
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    #[serde(default)]
    pub high_contrast: bool,
    #[serde(default)]
    pub mini_player_opacity_on_idle: bool,
    /// Show the current and next synced lyric lines in the Mini Player (default on).
    #[serde(default = "default_true")]
    pub mini_player_lyrics_strip: bool,
    /// Reading text size in the lyrics panel (default normal).
    #[serde(default)]
    pub lyrics_text_size: LyricsTextSize,
    #[serde(default)]
    pub mini_player_layouts: HashMap<String, MiniPlayerGeometry>,
    #[serde(default = "default_radio_country")]
    pub radio_country: String,
    /// Opt-in: allow radio streams on private-LAN addresses (never loopback/link-local/metadata).
    #[serde(default)]
    pub allow_lan_streams: bool,
    #[serde(default)]
    pub watched_folders: Vec<String>,
    #[serde(default)]
    pub system_check_done: bool,
    #[serde(default)]
    pub app_mode: Option<AppMode>,
    /// The view open last (tab, sub-view, playlist); unknown values are ignored on load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_view: Option<String>,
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
            ui_scale: default_ui_scale(),
            high_contrast: false,
            mini_player_opacity_on_idle: false,
            mini_player_lyrics_strip: true,
            lyrics_text_size: LyricsTextSize::default(),
            mini_player_layouts: HashMap::new(),
            radio_country: default_radio_country(),
            allow_lan_streams: false,
            watched_folders: Vec::new(),
            system_check_done: false,
            app_mode: None,
            last_view: None,
            nav_collapsed: false,
            custom_log_dir: None,
            inspect_columns: Box::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_without_ui_scale_loads_at_100_percent() {
        let cfg: GuiAppConfig = toml::from_str("reduced_motion = true\n").expect("old config");
        assert!((cfg.ui_scale - 1.0).abs() < f32::EPSILON);
        assert!(cfg.reduced_motion);
        assert!(cfg.mini_player_lyrics_strip);
        assert_eq!(cfg.lyrics_text_size, LyricsTextSize::Normal);
    }

    #[test]
    fn lyrics_prefs_round_trip_through_toml() {
        let cfg = GuiAppConfig {
            mini_player_lyrics_strip: false,
            lyrics_text_size: LyricsTextSize::Large,
            ..GuiAppConfig::default()
        };
        let text = toml::to_string(&cfg).expect("serialise");
        let back: GuiAppConfig = toml::from_str(&text).expect("parse");
        assert!(!back.mini_player_lyrics_strip);
        assert_eq!(back.lyrics_text_size, LyricsTextSize::Large);
    }

    #[test]
    fn ui_scale_round_trips_through_toml() {
        let cfg = GuiAppConfig {
            ui_scale: 1.25,
            ..GuiAppConfig::default()
        };
        let text = toml::to_string(&cfg).expect("serialise");
        let back: GuiAppConfig = toml::from_str(&text).expect("parse");
        assert!((back.ui_scale - 1.25).abs() < 1e-6);
    }

    #[test]
    fn out_of_range_and_non_finite_scales_are_sanitised() {
        assert!((sanitize_ui_scale(0.1) - UI_SCALE_MIN).abs() < f32::EPSILON);
        assert!((sanitize_ui_scale(9.0) - UI_SCALE_MAX).abs() < f32::EPSILON);
        assert!((sanitize_ui_scale(f32::NAN) - 1.0).abs() < f32::EPSILON);
        assert!((sanitize_ui_scale(f32::INFINITY) - 1.0).abs() < f32::EPSILON);
        for c in UI_SCALE_CHOICES {
            assert!((sanitize_ui_scale(c) - c).abs() < f32::EPSILON, "{c}");
        }
    }
}

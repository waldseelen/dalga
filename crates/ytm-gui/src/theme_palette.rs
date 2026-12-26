//! V2 surface, text, neutral selection, primary button, and playing-accent palette definitions.

use eframe::egui::Color32;

use crate::contracts::{AccentPalette, ThemeMode};
use crate::theme_accent::tune_accent_for_mode;

/// Complete surface + semantic + neutral control + playing-accent palette for Dalga's themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub dark_mode: bool,
    pub bg_canvas: Color32,
    pub bg_panel: Color32,
    pub bg_elevated: Color32,
    pub bg_faint: Color32,
    pub bg_extreme: Color32,
    pub bg_hover: Color32,
    /// Floating surface tone one step above the canvas (floating player, overlays, V12).
    pub bg_floating: Color32,
    pub border_subtle: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    /// Third text tier for durations, indices, and captions (V3: `#52525B` light, `#8E8E99` dark).
    pub text_subtle: Color32,
    /// Neutral selection fill for selected rows and active navigation items (V1).
    pub selection_bg: Color32,
    /// Neutral outline for focused or selected controls (V1, >= 3:1 contrast on all surfaces).
    pub selection_border: Color32,
    /// Monochrome primary button fill (`#FFFFFF` dark, `#09090B` light, V1 / V6).
    pub primary_btn_bg: Color32,
    /// Monochrome primary button ink (`#09090B` dark, `#FFFFFF` light, V1 / V6).
    pub primary_btn_fg: Color32,
    /// Album/radio accent reserved strictly for active playback signals (V1).
    pub playing_accent: Color32,
    /// Subtle surface tint derived from the playing accent.
    pub playing_accent_bg: Color32,
    /// High-contrast ink drawn over `playing_accent`.
    pub playing_accent_fg: Color32,
    /// Legacy alias for `playing_accent` kept while views migrate in Waves 2–3.
    pub accent_primary: Color32,
    /// Legacy alias now carrying neutral `selection_bg` (V1).
    pub accent_selection: Color32,
    /// Legacy alias for `playing_accent_fg` kept while views migrate in Waves 2–3.
    pub accent_text: Color32,
    pub status_ok: Color32,
    pub status_warn: Color32,
    pub status_err: Color32,
}

impl Palette {
    /// Static V2 Ultra-Dark surface palette paired with the given playing accent preset.
    #[must_use]
    pub fn ultra_dark(accent: AccentPalette) -> Self {
        let (playing_accent, playing_accent_bg, playing_accent_fg) = dark_playing_colors(accent);
        let selection_bg = Color32::from_rgb(35, 35, 41);
        Self {
            dark_mode: true,
            bg_canvas: Color32::from_rgb(10, 10, 13),
            bg_panel: Color32::from_rgb(10, 10, 13),
            bg_elevated: Color32::from_rgb(17, 17, 22),
            bg_faint: Color32::from_rgb(17, 17, 22),
            bg_extreme: Color32::from_rgb(10, 10, 13),
            bg_hover: Color32::from_rgb(25, 25, 32),
            bg_floating: Color32::from_rgb(25, 25, 32),
            border_subtle: Color32::from_rgb(35, 35, 41),
            text_primary: Color32::from_rgb(255, 255, 255),
            text_muted: Color32::from_rgb(180, 180, 190),
            text_subtle: Color32::from_rgb(142, 142, 153),
            selection_bg,
            selection_border: Color32::from_rgb(110, 110, 122),
            primary_btn_bg: Color32::from_rgb(255, 255, 255),
            primary_btn_fg: Color32::from_rgb(9, 9, 11),
            playing_accent,
            playing_accent_bg,
            playing_accent_fg,
            accent_primary: playing_accent,
            accent_selection: selection_bg,
            accent_text: playing_accent_fg,
            status_ok: Color32::from_rgb(52, 211, 153),
            status_warn: Color32::from_rgb(251, 191, 36),
            status_err: Color32::from_rgb(251, 113, 133),
        }
    }

    /// Static V2 Light surface palette paired with the given playing accent preset.
    #[must_use]
    pub fn light(accent: AccentPalette) -> Self {
        let (playing_accent, playing_accent_bg, playing_accent_fg) = light_playing_colors(accent);
        let selection_bg = Color32::from_rgb(226, 226, 232);
        Self {
            dark_mode: false,
            bg_canvas: Color32::from_rgb(255, 255, 255),
            bg_panel: Color32::from_rgb(255, 255, 255),
            bg_elevated: Color32::from_rgb(244, 244, 247),
            bg_faint: Color32::from_rgb(244, 244, 247),
            bg_extreme: Color32::from_rgb(255, 255, 255),
            bg_hover: Color32::from_rgb(234, 234, 240),
            bg_floating: Color32::from_rgb(244, 244, 247),
            border_subtle: Color32::from_rgb(226, 226, 232),
            text_primary: Color32::from_rgb(9, 9, 11),
            text_muted: Color32::from_rgb(63, 63, 70),
            text_subtle: Color32::from_rgb(82, 82, 91),
            selection_bg,
            selection_border: Color32::from_rgb(113, 113, 122),
            primary_btn_bg: Color32::from_rgb(9, 9, 11),
            primary_btn_fg: Color32::from_rgb(255, 255, 255),
            playing_accent,
            playing_accent_bg,
            playing_accent_fg,
            accent_primary: playing_accent,
            accent_selection: selection_bg,
            accent_text: playing_accent_fg,
            status_ok: Color32::from_rgb(4, 120, 87),
            status_warn: Color32::from_rgb(154, 66, 8),
            status_err: Color32::from_rgb(190, 18, 60),
        }
    }

    /// Resolve a `Palette` from `ThemeMode`, OS dark state, preset accent, and optional album color.
    #[must_use]
    pub fn resolve(
        mode: ThemeMode,
        os_dark: bool,
        accent: AccentPalette,
        dynamic_color: Option<Color32>,
    ) -> Self {
        let dark = match mode {
            ThemeMode::System => os_dark,
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
        };
        let mut pal = if dark {
            Self::ultra_dark(accent)
        } else {
            Self::light(accent)
        };
        if let Some(raw) = dynamic_color {
            let (primary, bg, fg) = tune_accent_for_mode(raw, dark);
            pal.playing_accent = primary;
            pal.playing_accent_bg = bg;
            pal.playing_accent_fg = fg;
            pal.accent_primary = primary;
            pal.accent_text = fg;
        }
        pal
    }

    /// Neutral high-contrast ring color for keyboard focus outlines.
    #[must_use]
    pub const fn focus_ring(&self) -> Color32 {
        self.selection_border
    }
}

fn dark_playing_colors(accent: AccentPalette) -> (Color32, Color32, Color32) {
    match accent {
        AccentPalette::Emerald => (
            Color32::from_rgb(76, 175, 128),
            Color32::from_rgb(36, 74, 58),
            Color32::from_rgb(12, 16, 14),
        ),
        AccentPalette::Gold => (
            Color32::from_rgb(224, 178, 66),
            Color32::from_rgb(78, 60, 24),
            Color32::from_rgb(18, 14, 6),
        ),
        AccentPalette::YtmPink => (
            Color32::from_rgb(255, 118, 152),
            Color32::from_rgb(88, 32, 50),
            Color32::from_rgb(18, 10, 14),
        ),
    }
}

fn light_playing_colors(accent: AccentPalette) -> (Color32, Color32, Color32) {
    match accent {
        AccentPalette::Emerald => (
            Color32::from_rgb(14, 106, 62),
            Color32::from_rgb(208, 238, 222),
            Color32::from_rgb(255, 255, 255),
        ),
        AccentPalette::Gold => (
            Color32::from_rgb(138, 88, 4),
            Color32::from_rgb(248, 234, 198),
            Color32::from_rgb(255, 255, 255),
        ),
        AccentPalette::YtmPink => (
            Color32::from_rgb(190, 24, 68),
            Color32::from_rgb(252, 220, 230),
            Color32::from_rgb(255, 255, 255),
        ),
    }
}

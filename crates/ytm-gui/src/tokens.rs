//! `flat-dense` layout tokens: one home for spacing, radii, row heights, icon sizes and panel
//! widths so views stop carrying their own magic numbers. Colours live in `theme.rs`.

/// Spacing scale (logical points).
pub(crate) const SPACE_XS: f32 = 4.0;
pub(crate) const SPACE_SM: f32 = 6.0;
pub(crate) const SPACE_MD: f32 = 8.0;
pub(crate) const SPACE_LG: f32 = 12.0;

/// Base text sizes (pt, before the accessibility font scale). Button text shares the body size.
pub(crate) const FONT_BODY: f32 = 14.0;
pub(crate) const FONT_SMALL: f32 = 12.0;

/// Corner radii: controls (buttons, inputs, rows) and cards/windows.
pub(crate) const RADIUS_CONTROL: u8 = 6;
pub(crate) const RADIUS_CARD: u8 = 8;

/// Card inner margin (horizontal, vertical).
pub(crate) const CARD_MARGIN_X: i8 = 14;
pub(crate) const CARD_MARGIN_Y: i8 = 12;

/// Icon sizes: inline with text, page-header glyph.
pub(crate) const ICON_INLINE: f32 = 14.0;
pub(crate) const ICON_HEADER: f32 = 16.0;

/// Widest content column by page kind: reading/forms (Auth, Watch), settings, two-column tools.
pub(crate) const CONTENT_MAX_NARROW: f32 = 880.0;
pub(crate) const CONTENT_MAX_FORM: f32 = 960.0;
pub(crate) const CONTENT_MAX_WIDE: f32 = 1180.0;

/// Left playlist sidebar: collapsed rail and the expanded width range.
pub(crate) const SIDEBAR_RAIL: f32 = 48.0;

/// Width (pt) below which the primary nav shows icon-only items except the active one.
pub(crate) const NAV_COMPACT_BELOW: f32 = 870.0;
const SIDEBAR_MIN: f32 = 188.0;
const SIDEBAR_MAX: f32 = 250.0;
/// Share of the window the expanded sidebar may take before the workspace gets cramped.
const SIDEBAR_SHARE: f32 = 0.22;

/// `(default, min, max)` width of the playlist sidebar for a window `screen_w` points wide.
/// 900 pt gives 198 pt (was 250 + margins, a third of the window); 1280 pt keeps 250.
#[must_use]
pub(crate) fn sidebar_widths(screen_w: f32, collapsed: bool) -> (f32, f32, f32) {
    if collapsed {
        return (SIDEBAR_RAIL, SIDEBAR_RAIL, SIDEBAR_RAIL);
    }
    let w = (screen_w * SIDEBAR_SHARE).clamp(SIDEBAR_MIN, SIDEBAR_MAX);
    (w, SIDEBAR_MIN.min(w), SIDEBAR_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_is_narrower_on_small_windows_and_capped_on_large_ones() {
        let (w900, min900, _) = sidebar_widths(900.0, false);
        let (w1280, _, max) = sidebar_widths(1280.0, false);
        assert!(w900 < 210.0 && w900 >= min900, "900 pt sidebar was {w900}");
        assert!((w1280 - 250.0).abs() < f32::EPSILON);
        assert!(sidebar_widths(4000.0, false).0 <= max);
        assert!(sidebar_widths(300.0, false).0 >= SIDEBAR_MIN);
        assert_eq!(sidebar_widths(900.0, true), (48.0, 48.0, 48.0));
    }

    #[test]
    fn sidebar_leaves_most_of_a_900_wide_window_to_content() {
        let (w, ..) = sidebar_widths(900.0, false);
        assert!(w / 900.0 < 0.25);
    }
}

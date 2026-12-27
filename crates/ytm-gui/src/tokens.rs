//! V2 layout tokens: one home for spacing, control heights, radii, type sizes, content widths,
//! player metrics, and track-row geometry. Colours live in `theme.rs`.

/// Spacing scale (logical points, V2).
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 6.0;
pub const SPACE_MD: f32 = 8.0;
pub const SPACE_LG: f32 = 12.0;
pub const SPACE_XL: f32 = 16.0;
pub const SPACE_2XL: f32 = 20.0;
pub const SPACE_3XL: f32 = 24.0;

/// Spacing between related buttons and separate control groups (V2).
pub const GAP_BUTTONS: f32 = 8.0;
pub const GAP_GROUPS: f32 = 16.0;

/// Control heights and hit targets (logical points, V2).
pub const CONTROL_H: f32 = 32.0;
pub const PRIMARY_BTN_H: f32 = 36.0;
pub const ICON_TARGET: f32 = 32.0;
pub const PLAY_BTN_SIZE: f32 = 40.0;

/// Base text sizes (pt, before the accessibility font scale, V3).
pub const FONT_PAGE_TITLE: f32 = 24.0;
pub const FONT_SECTION: f32 = 18.0;
pub const FONT_BODY: f32 = 14.0;
pub const FONT_SMALL: f32 = 12.0;
pub const FONT_CAPTION: f32 = 11.0;

/// Corner radii (logical points, V2 / V12).
pub const RADIUS_CONTROL: u8 = 6;
pub const RADIUS_CARD: u8 = 8;
pub const RADIUS_ART: u8 = 8;
pub const RADIUS_OVERLAY: u8 = 12;
pub const RADIUS_PLAYER: u8 = 16;

/// Card inner margin (horizontal, vertical).
pub const CARD_MARGIN_X: i8 = 14;
pub const CARD_MARGIN_Y: i8 = 12;

/// Icon sizes (logical points, V2): small inline, standard/header, large.
pub const ICON_INLINE: f32 = 14.0;
pub const ICON_HEADER: f32 = 16.0;
pub const ICON_SM: f32 = 14.0;
pub const ICON_MD: f32 = 16.0;
pub const ICON_LG: f32 = 20.0;

/// Widest content column by page kind: reading/pages (V12), forms, two-column tools.
pub const CONTENT_MAX_NARROW: f32 = 880.0;
pub const CONTENT_MAX_PAGE: f32 = 880.0;
pub const CONTENT_MAX_FORM: f32 = 960.0;
pub const CONTENT_MAX_WIDE: f32 = 1180.0;

/// Floating player bar metrics (logical points, V2 / V12).
pub const PLAYER_HEIGHT: f32 = 80.0;
pub const PLAYER_HEIGHT_NARROW: f32 = 88.0;
pub const PLAYER_MAX_WIDTH: f32 = 760.0;
pub const PLAYER_BOTTOM_OFFSET: f32 = 16.0;
/// Bottom scroll padding so the last row clears the floating player bar.
pub const PLAYER_CLEARANCE: f32 = PLAYER_HEIGHT_NARROW + PLAYER_BOTTOM_OFFSET + SPACE_MD;

/// Track row metrics (logical points, V2 / V4).
pub const ROW_HEIGHT: f32 = 44.0;
pub const ROW_HEIGHT_COMPACT: f32 = 32.0;
pub const ROW_ART_SIZE: f32 = 36.0;
pub const ROW_ART_SIZE_COMPACT: f32 = 24.0;
pub const ROW_NUMBER_WIDTH: f32 = 32.0;
pub const ROW_DURATION_WIDTH: f32 = 44.0;
pub const ROW_MENU_WIDTH: f32 = 32.0;
pub const ROW_COLUMN_GAP: f32 = 12.0;
pub const ROW_PAD_X: f32 = 4.0;
/// Row width (pt) below which the album moves beside the artist instead of its own column.
pub const ROW_NARROW_BELOW: f32 = 640.0;

/// Top bar height and V2 sidebar width.
pub const TOP_BAR_HEIGHT: f32 = 48.0;
pub const SIDEBAR_V2_WIDTH: f32 = 176.0;

/// Left playlist sidebar: collapsed rail and the expanded width range.
pub const SIDEBAR_RAIL: f32 = 48.0;

/// Width (pt) below which the primary nav shows icon-only items except the active one.
pub const NAV_COMPACT_BELOW: f32 = 870.0;
const SIDEBAR_MIN: f32 = 188.0;
const SIDEBAR_MAX: f32 = 250.0;
/// Share of the window the expanded sidebar may take before the workspace gets cramped.
const SIDEBAR_SHARE: f32 = 0.22;

/// `(default, min, max)` width of the playlist sidebar for a window `screen_w` points wide.
/// 900 pt gives 198 pt (was 250 + margins, a third of the window); 1280 pt keeps 250.
#[must_use]
pub fn sidebar_widths(screen_w: f32, collapsed: bool) -> (f32, f32, f32) {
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
    fn v2_scales_and_metrics_match_spec() {
        assert_eq!(
            [SPACE_XS, SPACE_MD, SPACE_LG, SPACE_XL, SPACE_2XL, SPACE_3XL],
            [4.0, 8.0, 12.0, 16.0, 20.0, 24.0]
        );
        assert_eq!((GAP_BUTTONS, GAP_GROUPS), (8.0, 16.0));
        assert_eq!(
            (CONTROL_H, PRIMARY_BTN_H, ICON_TARGET, PLAY_BTN_SIZE),
            (32.0, 36.0, 32.0, 40.0)
        );
        assert_eq!((ICON_SM, ICON_MD, ICON_LG), (14.0, 16.0, 20.0));
        assert_eq!(
            (RADIUS_CONTROL, RADIUS_ART, RADIUS_OVERLAY, RADIUS_PLAYER),
            (6, 8, 12, 16)
        );
        assert_eq!(
            (
                FONT_PAGE_TITLE,
                FONT_SECTION,
                FONT_BODY,
                FONT_SMALL,
                FONT_CAPTION
            ),
            (24.0, 18.0, 14.0, 12.0, 11.0)
        );
        assert_eq!((ROW_HEIGHT, ROW_HEIGHT_COMPACT), (44.0, 32.0));
        assert_eq!(
            (
                PLAYER_HEIGHT,
                PLAYER_HEIGHT_NARROW,
                PLAYER_MAX_WIDTH,
                PLAYER_BOTTOM_OFFSET
            ),
            (80.0, 88.0, 760.0, 16.0)
        );
        const {
            assert!(PLAYER_CLEARANCE >= PLAYER_HEIGHT_NARROW + PLAYER_BOTTOM_OFFSET);
        }
        assert_eq!(
            (CONTENT_MAX_PAGE, TOP_BAR_HEIGHT, SIDEBAR_V2_WIDTH),
            (880.0, 48.0, 176.0)
        );
    }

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

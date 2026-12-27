//! Responsive geometry solver for the floating V2 player bar.
//!
//! All shedding decisions are measured strictly on the player bar's own width
//! (scaled by `font_scale`), never on the outer window width.

use eframe::egui::{self, Color32, Rect, Vec2};

use crate::tokens;

/// Minimum horizontal gap between the floating player bar and the edges of `available_rect`.
pub const PLAYER_SIDE_MARGIN: f32 = 12.0;

/// Progressive shedding tiers measured strictly on the player bar's own width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerBarTier {
    /// Full 3-zone single row: cover, title, artists, album, like, full transport, queue, lyrics,
    /// mini player, mute, volume rail, and `…`.
    Full,
    /// Like and album drop first (like moves into `…`).
    NoLikeAlbum,
    /// Volume rail drops next (mute button stays and keeps scroll-wheel volume).
    NoVolRail,
    /// Shuffle and repeat move into `…` on a single row.
    SingleRowMinimal,
    /// Two-row compact layout (`PLAYER_HEIGHT_NARROW`): previous, play, next, title, and `…`
    /// always stay; secondary controls move into `…` when too tight.
    CompactTwoRow,
}

/// Resolved layout geometry for one frame of the floating player bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloatingPlayerLayout {
    pub tier: PlayerBarTier,
    pub bar_height: f32,
    pub compact_two_row: bool,
    pub show_album: bool,
    pub show_like: bool,
    pub show_volume_rail: bool,
    pub volume_width: f32,
    pub show_shuffle_repeat_inline: bool,
    /// Whether Queue, Lyrics, Mini Player, and Mute remain inline in compact two-row mode.
    pub show_right_extras_inline: bool,
    pub cover_size: f32,
    pub pad_left: f32,
    pub pad_right: f32,
    pub left_width: f32,
    pub center_width: f32,
    pub right_width: f32,
}

/// Effective logical width adjusted by the accessibility font scale.
#[must_use]
pub fn effective_width(bar_width: f32, font_scale: f32) -> f32 {
    bar_width.max(0.0) / font_scale.clamp(0.8, 2.0)
}

/// Compute the floating player bar's outer rectangle centred inside `avail`.
#[must_use]
pub fn compute_bar_rect(avail: Rect, bar_height: f32) -> Rect {
    let max_w = (avail.width() - PLAYER_SIDE_MARGIN * 2.0).max(0.0);
    let width = max_w.min(tokens::PLAYER_MAX_WIDTH);
    let left = avail.left() + ((avail.width() - width) * 0.5).max(0.0);
    let bottom = (avail.bottom() - tokens::PLAYER_BOTTOM_OFFSET).max(avail.top() + bar_height);
    let top = bottom - bar_height;
    Rect::from_min_size(egui::pos2(left, top), Vec2::new(width, bar_height))
}

/// Compute the floating player bar's shedding tier and zone widths from its own `bar_width`.
#[must_use]
pub fn compute_layout(bar_width: f32, font_scale: f32) -> FloatingPlayerLayout {
    let eff = effective_width(bar_width, font_scale);
    let scale = font_scale.clamp(0.8, 2.0);
    let pad_left = tokens::SPACE_LG;
    let pad_right = tokens::SPACE_XL;
    let inner_w = (bar_width - pad_left - pad_right).max(160.0);

    let tier = if eff >= 700.0 {
        PlayerBarTier::Full
    } else if eff >= 640.0 {
        PlayerBarTier::NoLikeAlbum
    } else if eff >= 580.0 {
        PlayerBarTier::NoVolRail
    } else if eff >= 510.0 {
        PlayerBarTier::SingleRowMinimal
    } else {
        PlayerBarTier::CompactTwoRow
    };

    if tier == PlayerBarTier::CompactTwoRow {
        let show_right_extras_inline = eff >= 380.0;
        let icon_count = if show_right_extras_inline { 5.0 } else { 1.0 };
        let right_width = icon_count * tokens::ICON_TARGET;
        let gap = tokens::SPACE_MD;
        let left_width = (inner_w - right_width - gap).max(96.0);
        return FloatingPlayerLayout {
            tier,
            bar_height: tokens::PLAYER_HEIGHT_NARROW * scale.clamp(1.0, 1.2),
            compact_two_row: true,
            show_album: false,
            show_like: false,
            show_volume_rail: false,
            volume_width: 0.0,
            show_shuffle_repeat_inline: false,
            show_right_extras_inline,
            cover_size: 36.0,
            pad_left: tokens::SPACE_LG,
            pad_right: tokens::SPACE_LG,
            left_width,
            center_width: inner_w,
            right_width,
        };
    }

    let show_album = tier == PlayerBarTier::Full;
    let show_like = tier == PlayerBarTier::Full;
    let show_volume_rail = matches!(tier, PlayerBarTier::Full | PlayerBarTier::NoLikeAlbum);
    let volume_width = if show_volume_rail {
        if eff >= 720.0 { 52.0 } else { 44.0 }
    } else {
        0.0
    };
    let show_shuffle_repeat_inline = !matches!(tier, PlayerBarTier::SingleRowMinimal);

    let zone_gap = tokens::SPACE_LG;
    let usable = (inner_w - zone_gap * 2.0).max(120.0);
    // Keep right controls tight to what is actually visible so the title gets maximum room.
    let vol_extra = if show_volume_rail {
        volume_width + tokens::SPACE_XS
    } else {
        0.0
    };
    // Queue + Lyrics + Mini + Mute + More = 5 * 32 pt.
    let right_width = (5.0 * tokens::ICON_TARGET + vol_extra).min(usable * 0.38);
    let center_min = if show_shuffle_repeat_inline {
        212.0
    } else {
        164.0
    };
    let center_max = if show_shuffle_repeat_inline {
        280.0
    } else {
        208.0
    };
    let center_width = (usable * 0.385).clamp(center_min, center_max);
    let left_width = (usable - center_width - right_width).max(140.0);
    // Rebalance center if left hit its floor.
    let center_width = (usable - left_width - right_width).max(140.0);

    FloatingPlayerLayout {
        tier,
        bar_height: tokens::PLAYER_HEIGHT,
        compact_two_row: false,
        show_album,
        show_like,
        show_volume_rail,
        volume_width,
        show_shuffle_repeat_inline,
        show_right_extras_inline: true,
        cover_size: 48.0,
        pad_left,
        pad_right,
        left_width,
        center_width,
        right_width,
    }
}

/// Soft elevation shadow matching the approved V2 floating player draft (`0 8px 24px #0004`).
#[must_use]
pub const fn floating_shadow(dark_mode: bool) -> egui::Shadow {
    egui::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_rgba_premultiplied(0, 0, 0, if dark_mode { 68 } else { 28 }),
    }
}

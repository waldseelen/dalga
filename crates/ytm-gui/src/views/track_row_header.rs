//! Shared column geometry and header strip for [`super::track_row`].

use eframe::egui::{self, Align2, Pos2, Rect, Stroke, Vec2};

use super::TrackRowFields;
use crate::i18n::{ResolvedLang, txt};
use crate::theme::Palette;
use crate::tokens;

/// Fixed column rectangles shared by track rows and their column header.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowGeometry {
    pub row: Rect,
    pub number: Option<Rect>,
    pub cover: Option<Rect>,
    pub main: Rect,
    pub album: Option<Rect>,
    pub duration: Option<Rect>,
    pub menu: Rect,
    /// `true` when `row.width() < 640.0` so the album moves inline beside the artist.
    pub narrow: bool,
}

/// Compute column rectangles solely from `row`, `fields`, and `has_number`.
/// Hover and keyboard focus never affect this geometry.
#[must_use]
pub fn compute_row_geometry(row: Rect, fields: TrackRowFields, has_number: bool) -> RowGeometry {
    let narrow = row.width() < tokens::ROW_NARROW_BELOW;
    let gap = if fields.compact {
        tokens::SPACE_MD
    } else {
        tokens::ROW_COLUMN_GAP
    };
    let left_pad = row.left() + tokens::ROW_PAD_X;
    let right_pad = row.right() - tokens::ROW_PAD_X;
    let mut x = left_pad;

    let number = if has_number {
        let r = Rect::from_min_max(
            Pos2::new(x, row.top()),
            Pos2::new(x + tokens::ROW_NUMBER_WIDTH, row.bottom()),
        );
        x = r.right() + gap;
        Some(r)
    } else {
        None
    };

    let cover = if fields.cover {
        let size = if fields.compact {
            tokens::ROW_ART_SIZE_COMPACT
        } else {
            tokens::ROW_ART_SIZE
        };
        let r =
            Rect::from_center_size(Pos2::new(x + size * 0.5, row.center().y), Vec2::splat(size));
        x = r.right() + gap;
        Some(r)
    } else {
        None
    };

    let menu = Rect::from_min_max(
        Pos2::new((right_pad - tokens::ROW_MENU_WIDTH).max(x), row.top()),
        Pos2::new(right_pad, row.bottom()),
    );
    let mut right = (menu.left() - gap).max(x);

    let duration = if fields.duration {
        let d_left = (right - tokens::ROW_DURATION_WIDTH).max(x);
        let r = Rect::from_min_max(Pos2::new(d_left, row.top()), Pos2::new(right, row.bottom()));
        right = (r.left() - gap).max(x);
        Some(r)
    } else {
        None
    };

    let mid_w = (right - x).max(0.0);
    let (main, album) = if fields.album && !narrow && mid_w > 120.0 {
        let avail = (mid_w - gap).max(0.0);
        let main_w = avail * (1.3 / 2.3);
        let m = Rect::from_min_max(Pos2::new(x, row.top()), Pos2::new(x + main_w, row.bottom()));
        let a = Rect::from_min_max(
            Pos2::new(m.right() + gap, row.top()),
            Pos2::new(right, row.bottom()),
        );
        (m, Some(a))
    } else {
        (
            Rect::from_min_max(Pos2::new(x, row.top()), Pos2::new(right, row.bottom())),
            None,
        )
    };

    RowGeometry {
        row,
        number,
        cover,
        main,
        album,
        duration,
        menu,
        narrow,
    }
}

/// Render a subtle column header aligned exactly to [`compute_row_geometry`].
pub fn track_row_header(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    fields: TrackRowFields,
    has_number: bool,
) {
    let height = 24.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let geom = compute_row_geometry(rect, fields, has_number);
    let font = egui::FontId::proportional(tokens::FONT_CAPTION);
    let color = pal.text_subtle;

    if let Some(num) = geom.number {
        ui.painter().text(
            num.center(),
            Align2::CENTER_CENTER,
            "#",
            font.clone(),
            color,
        );
    }
    let title_label = if fields.artist {
        txt(lang, "Başlık / Sanatçı", "Title / Artist")
    } else {
        txt(lang, "Başlık", "Title")
    };
    ui.painter().text(
        Pos2::new(geom.main.left(), geom.main.center().y),
        Align2::LEFT_CENTER,
        title_label,
        font.clone(),
        color,
    );
    if let Some(album) = geom.album {
        ui.painter().text(
            Pos2::new(album.left(), album.center().y),
            Align2::LEFT_CENTER,
            txt(lang, "Albüm", "Album"),
            font.clone(),
            color,
        );
    }
    if let Some(dur) = geom.duration {
        ui.painter().text(
            Pos2::new(dur.right(), dur.center().y),
            Align2::RIGHT_CENTER,
            txt(lang, "Süre", "Time"),
            font,
            color,
        );
    }
    let y = rect.bottom() - 0.5;
    ui.painter().line_segment(
        [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
        Stroke::new(1.0_f32, pal.border_subtle),
    );
}

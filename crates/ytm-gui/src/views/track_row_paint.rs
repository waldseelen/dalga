//! Painting and inline-metadata helpers for [`super::track_row`].

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, Vec2, text::LayoutJob,
};

use super::{RowPlayState, TrackRowAction, TrackRowInput};
use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::theme::Palette;
use crate::tokens;
use crate::views::metadata_links::{LinkStyle, artist_links_at, artists_width, metadata_link_at};

pub(super) fn paint_main_column(
    ui: &mut egui::Ui,
    main: Rect,
    narrow: bool,
    pal: &Palette,
    lang: ResolvedLang,
    input: &TrackRowInput<'_>,
) -> TrackRowAction {
    let title_color = if input.unavailable {
        pal.text_subtle
    } else if input.play_state != RowPlayState::Idle {
        pal.playing_accent
    } else {
        pal.text_primary
    };
    let body_size = (ui.text_style_height(&egui::TextStyle::Body) * 0.85).max(tokens::FONT_BODY);
    let title_font = FontId::proportional(body_size);
    let mut link_style = LinkStyle::secondary(ui, pal);
    if input.unavailable {
        link_style.color = pal.text_subtle;
    }

    let show_inline_album =
        narrow && input.fields.album && input.album.is_some_and(|a| !a.is_empty());
    let warn_w = if input.unavailable {
        tokens::ICON_SM + tokens::SPACE_XS
    } else {
        0.0
    };

    if input.fields.compact {
        let title_w = if input.fields.artist && !input.artists.is_empty() {
            (main.width() - warn_w) * 0.52
        } else {
            (main.width() - warn_w).max(0.0)
        };
        let mut x = main.left();
        if input.unavailable {
            paint_unavail_mark(
                ui,
                Pos2::new(x + tokens::ICON_SM * 0.5, main.center().y),
                pal,
                lang,
            );
            x += warn_w;
        }
        let title_g = layout_one_line(ui, input.title, title_w, &title_font, title_color);
        let tw = title_g.size().x;
        ui.painter().galley(
            Pos2::new(x, main.center().y - title_g.size().y * 0.5),
            title_g,
            title_color,
        );
        x += tw;
        let rest_rect = Rect::from_min_max(Pos2::new(x, main.top()), main.max);
        return paint_inline_meta(
            ui,
            rest_rect,
            pal,
            input,
            &MetaSlot {
                leading_sep: true,
                show_inline_album,
                lang,
                link_style: &link_style,
            },
        );
    }

    let split_y = main.center().y;
    let top_rect = Rect::from_min_max(main.min, Pos2::new(main.right(), split_y));
    let bot_rect = Rect::from_min_max(Pos2::new(main.left(), split_y), main.max);

    let mut tx = top_rect.left();
    if input.unavailable {
        paint_unavail_mark(
            ui,
            Pos2::new(tx + tokens::ICON_SM * 0.5, top_rect.center().y),
            pal,
            lang,
        );
        tx += warn_w;
    }
    let title_g = layout_one_line(
        ui,
        input.title,
        (top_rect.right() - tx).max(0.0),
        &title_font,
        title_color,
    );
    ui.painter().galley(
        Pos2::new(tx, top_rect.center().y - title_g.size().y * 0.5),
        title_g,
        title_color,
    );

    paint_inline_meta(
        ui,
        bot_rect,
        pal,
        input,
        &MetaSlot {
            leading_sep: false,
            show_inline_album,
            lang,
            link_style: &link_style,
        },
    )
}

struct MetaSlot<'a> {
    leading_sep: bool,
    show_inline_album: bool,
    lang: ResolvedLang,
    link_style: &'a LinkStyle,
}

fn paint_inline_meta(
    ui: &mut egui::Ui,
    rect: Rect,
    pal: &Palette,
    input: &TrackRowInput<'_>,
    slot: &MetaSlot<'_>,
) -> TrackRowAction {
    let MetaSlot {
        leading_sep,
        show_inline_album,
        lang,
        link_style,
    } = *slot;
    if rect.width() < 20.0 {
        return TrackRowAction::None;
    }
    let mut x = rect.left();
    let cy = rect.center().y;
    if input.fields.artist && !input.artists.is_empty() {
        if leading_sep {
            x += paint_sep(ui, Pos2::new(x, cy), &link_style.font_id, pal.text_subtle);
        }
        let has_opt_fields =
            input.fields.media_type || input.fields.availability || input.fields.track_id;
        let remain = (rect.right() - x).max(0.0);
        let opt_reserve = if has_opt_fields {
            (remain * 0.45).min(180.0)
        } else {
            0.0
        };
        let max_artist_w = if show_inline_album {
            artists_width(ui, input.artists, &link_style.font_id)
                .min(((remain - opt_reserve).max(0.0)) * 0.58)
        } else if has_opt_fields {
            artists_width(ui, input.artists, &link_style.font_id)
                .min((remain - opt_reserve).max(remain.min(60.0)))
        } else {
            remain
        };
        let a_rect = Rect::from_min_max(
            Pos2::new(x, rect.top()),
            Pos2::new(x + max_artist_w, rect.bottom()),
        );
        if let Some(idx) = artist_links_at(ui, a_rect, input.id, input.artists, link_style) {
            return TrackRowAction::ArtistClicked(idx);
        }
        x += max_artist_w;
    }
    if show_inline_album
        && let Some(album) = input.album
        && rect.right() - x > 32.0
    {
        let has_opt_fields =
            input.fields.media_type || input.fields.availability || input.fields.track_id;
        x += paint_sep(ui, Pos2::new(x, cy), &link_style.font_id, pal.text_subtle);
        let remain = (rect.right() - x).max(0.0);
        let album_max_w = if has_opt_fields {
            (remain * 0.55).max(40.0).min(remain)
        } else {
            remain
        };
        let al_rect = Rect::from_min_max(
            Pos2::new(x, rect.top()),
            Pos2::new(x + album_max_w, rect.bottom()),
        );
        if metadata_link_at(
            ui,
            al_rect,
            input.id.with("album_inline"),
            album,
            link_style,
        )
        .activated
        {
            return TrackRowAction::AlbumClicked;
        }
        if !has_opt_fields {
            return TrackRowAction::None;
        }
        x += album_max_w;
    }
    let avail_label = if input.unavailable {
        txt(lang, "Kullanılamıyor", "Unavailable")
    } else {
        txt(lang, "Uygun", "Available")
    };
    let opt_fields = [
        input
            .fields
            .media_type
            .then_some(input.media_type)
            .flatten(),
        input.fields.availability.then_some(avail_label),
        input.fields.track_id.then_some(input.track_id).flatten(),
    ];
    for label in opt_fields.into_iter().flatten() {
        if label.is_empty() || rect.right() - x <= 32.0 {
            break;
        }
        x += paint_sep(ui, Pos2::new(x, cy), &link_style.font_id, pal.text_subtle);
        let g = layout_one_line(
            ui,
            label,
            (rect.right() - x).max(0.0),
            &link_style.font_id,
            pal.text_subtle,
        );
        let w = g.size().x;
        ui.painter()
            .galley(Pos2::new(x, cy - g.size().y * 0.5), g, pal.text_subtle);
        x += w;
    }
    TrackRowAction::None
}

pub(super) fn paint_row_bg(
    ui: &egui::Ui,
    rect: Rect,
    selected: bool,
    hovered: bool,
    pal: &Palette,
) {
    let fill = if selected {
        pal.selection_bg
    } else if hovered {
        pal.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(tokens::RADIUS_CONTROL), fill);
    }
}

pub(super) fn paint_cover(
    ui: &mut egui::Ui,
    rect: Rect,
    artwork: Option<egui::TextureId>,
    unavailable: bool,
    pal: &Palette,
) {
    let radius = CornerRadius::same(tokens::RADIUS_CONTROL);
    let tint = if unavailable {
        Color32::from_white_alpha(120)
    } else {
        Color32::WHITE
    };
    ui.painter().rect_filled(rect, radius, pal.bg_elevated);
    if let Some(tex) = artwork {
        egui::Image::new(egui::load::SizedTexture::new(tex, rect.size()))
            .corner_radius(radius)
            .tint(tint)
            .paint_at(ui, rect);
    } else {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, pal.border_subtle),
            egui::StrokeKind::Inside,
        );
        let ic = Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_SM));
        Icon::Music
            .image(tokens::ICON_SM, pal.text_subtle)
            .paint_at(ui, ic);
    }
}

fn paint_unavail_mark(ui: &mut egui::Ui, center: Pos2, pal: &Palette, lang: ResolvedLang) {
    let r = Rect::from_center_size(center, Vec2::splat(tokens::ICON_SM));
    Icon::Warn
        .image(tokens::ICON_SM, pal.status_warn)
        .paint_at(ui, r);
    if ui.rect_contains_pointer(r) {
        egui::show_tooltip_at_pointer(
            ui.ctx(),
            ui.layer_id(),
            egui::Id::new("row_unavail_tip"),
            |ui| {
                ui.label(txt(lang, "Kullanılamıyor", "Unavailable"));
            },
        );
    }
}

fn paint_sep(ui: &egui::Ui, left_center: Pos2, font_id: &FontId, color: Color32) -> f32 {
    let g = ui.fonts(|f| f.layout_no_wrap(" · ".to_owned(), font_id.clone(), color));
    let w = g.size().x;
    ui.painter().galley(
        Pos2::new(left_center.x, left_center.y - g.size().y * 0.5),
        g,
        color,
    );
    w
}

fn layout_one_line(
    ui: &egui::Ui,
    text: &str,
    max_width: f32,
    font_id: &FontId,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: font_id.clone(),
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: max_width.max(0.0),
        max_rows: 1,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    ui.fonts(|f| f.layout_job(job))
}

/// Format `n` into a stack buffer with zero heap allocation.
pub(super) fn fmt_usize(mut n: usize, buf: &mut [u8; 20]) -> &str {
    if n == 0 {
        buf[0] = b'0';
        return std::str::from_utf8(&buf[..1]).unwrap_or("0");
    }
    let mut i = buf.len();
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    std::str::from_utf8(&buf[i..]).unwrap_or("")
}

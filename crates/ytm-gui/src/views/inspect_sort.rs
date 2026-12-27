use std::sync::{Arc, Weak};

use eframe::egui::{self, Align2, Pos2, Rect, Stroke, Vec2};
use ytm_core::{Playlist, Track};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::state::{InspectColumn, InspectSortState};
use crate::text_match::{cmp_ignore_ascii_case, contains_ignore_ascii_case};
use crate::theme::Palette;
use crate::tokens;
use crate::views::inspect_columns::{ColumnPreferences, render_columns_menu_items};
use crate::views::track_row::{TrackRowFields, compute_row_geometry};

const ALL_SORT_COLS: [InspectColumn; 7] = [
    InspectColumn::Position,
    InspectColumn::Title,
    InspectColumn::Artist,
    InspectColumn::Album,
    InspectColumn::Duration,
    InspectColumn::Type,
    InspectColumn::Status,
];

pub(crate) fn sort_column_label(col: InspectColumn) -> &'static str {
    match col {
        InspectColumn::Position => "#",
        InspectColumn::Title => "Title",
        InspectColumn::Artist => "Artist",
        InspectColumn::Album => "Album",
        InspectColumn::Duration => "Duration",
        InspectColumn::Type => "Media type",
        InspectColumn::Status => "Availability",
    }
}

pub(crate) fn sort_column_label_lang(col: InspectColumn, lang: ResolvedLang) -> &'static str {
    match col {
        InspectColumn::Position => "#",
        InspectColumn::Title => txt(lang, "Başlık", "Title"),
        InspectColumn::Artist => txt(lang, "Sanatçı", "Artist"),
        InspectColumn::Album => txt(lang, "Albüm", "Album"),
        InspectColumn::Duration => txt(lang, "Süre", "Time"),
        InspectColumn::Type => txt(lang, "Medya türü", "Media type"),
        InspectColumn::Status => txt(lang, "Erişilebilirlik", "Availability"),
    }
}

/// Toggle sort direction if `col` is already active, otherwise sort `col` ascending.
pub(crate) fn toggle_sort(sort_state: &mut InspectSortState, col: InspectColumn) {
    if sort_state.column == col {
        sort_state.asc = !sort_state.asc;
    } else {
        sort_state.column = col;
        sort_state.asc = true;
    }
}

/// Render the V4-aligned clickable column header strip.
/// Clicking `#`, `Title`, `Artist`, `Album`, or `Time` sorts directly; the trailing icon menu
/// exposes all 7 sort options (including hidden columns); right-clicking opens Columns.
pub(crate) fn render_sort_header(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    fields: TrackRowFields,
    has_number: bool,
    sort_state: &mut InspectSortState,
    columns: &mut ColumnPreferences,
) -> bool {
    let mut cols_changed = false;
    let height = 22.0;
    let (rect, bg_resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let geom = compute_row_geometry(rect, fields, has_number);
    let font = egui::FontId::proportional(tokens::FONT_CAPTION);

    if let Some(num) = geom.number
        && header_label(
            ui,
            num,
            ui.id().with("hdr_pos"),
            "#",
            InspectColumn::Position,
            sort_state,
            &font,
            pal,
            Align2::CENTER_CENTER,
        )
    {
        toggle_sort(sort_state, InspectColumn::Position);
    }

    // Main slot holds Title (and Artist when shown) as separate clickable sort targets.
    let title_text = txt(lang, "Başlık", "Title");
    let title_w = ui
        .fonts(|f| f.layout_no_wrap(format!("{title_text} ↓"), font.clone(), pal.text_subtle))
        .size()
        .x
        .min(geom.main.width());
    let title_rect = Rect::from_min_max(
        geom.main.min,
        Pos2::new(geom.main.left() + title_w, geom.main.bottom()),
    );
    if header_label(
        ui,
        title_rect,
        ui.id().with("hdr_title"),
        title_text,
        InspectColumn::Title,
        sort_state,
        &font,
        pal,
        Align2::LEFT_CENTER,
    ) {
        toggle_sort(sort_state, InspectColumn::Title);
    }
    if fields.artist && geom.main.right() - title_rect.right() > 48.0 {
        let sep_rect = Rect::from_min_max(
            Pos2::new(title_rect.right(), geom.main.top()),
            Pos2::new(title_rect.right() + 12.0, geom.main.bottom()),
        );
        ui.painter().text(
            sep_rect.center(),
            Align2::CENTER_CENTER,
            "/",
            font.clone(),
            pal.text_subtle,
        );
        let artist_rect =
            Rect::from_min_max(Pos2::new(sep_rect.right(), geom.main.top()), geom.main.max);
        if header_label(
            ui,
            artist_rect,
            ui.id().with("hdr_artist"),
            txt(lang, "Sanatçı", "Artist"),
            InspectColumn::Artist,
            sort_state,
            &font,
            pal,
            Align2::LEFT_CENTER,
        ) {
            toggle_sort(sort_state, InspectColumn::Artist);
        }
    }

    if let Some(album) = geom.album
        && header_label(
            ui,
            album,
            ui.id().with("hdr_album"),
            txt(lang, "Albüm", "Album"),
            InspectColumn::Album,
            sort_state,
            &font,
            pal,
            Align2::LEFT_CENTER,
        )
    {
        toggle_sort(sort_state, InspectColumn::Album);
    }

    if let Some(dur) = geom.duration
        && header_label(
            ui,
            dur,
            ui.id().with("hdr_dur"),
            txt(lang, "Süre", "Time"),
            InspectColumn::Duration,
            sort_state,
            &font,
            pal,
            Align2::RIGHT_CENTER,
        )
    {
        toggle_sort(sort_state, InspectColumn::Duration);
    }

    // Quiet trailing sort menu so every legacy sort option (Type, Status, etc.) stays reachable.
    let menu_id = ui.id().with("hdr_sort_menu");
    let menu_resp = ui.interact(geom.menu, menu_id, egui::Sense::click());
    let menu_tint = if menu_resp.hovered() {
        pal.text_primary
    } else {
        pal.text_subtle
    };
    let icon_rect = Rect::from_center_size(geom.menu.center(), Vec2::splat(tokens::ICON_SM));
    Icon::Filter
        .image(tokens::ICON_SM, menu_tint)
        .paint_at(ui, icon_rect);
    if menu_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let popup_id = menu_id.with("popup");
    let menu_resp = menu_resp.on_hover_text(txt(lang, "Sırala / Sütunlar", "Sort / Columns"));
    if menu_resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup_below_widget(
        ui,
        popup_id,
        &menu_resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(180.0);
            ui.label(
                egui::RichText::new(txt(lang, "Sırala", "Sort by"))
                    .font(egui::FontId::new(
                        tokens::FONT_SMALL,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_muted),
            );
            for col in ALL_SORT_COLS {
                let active = sort_state.column == col;
                let arrow = if active {
                    if sort_state.asc { " ↑" } else { " ↓" }
                } else {
                    ""
                };
                if ui
                    .selectable_label(
                        active,
                        format!("{}{arrow}", sort_column_label_lang(col, lang)),
                    )
                    .clicked()
                {
                    toggle_sort(sort_state, col);
                    ui.memory_mut(|m| m.close_popup());
                }
            }
            ui.separator();
            cols_changed |= render_columns_menu_items(ui, lang, columns);
        },
    );

    bg_resp.context_menu(|ui| {
        cols_changed |= render_columns_menu_items(ui, lang, columns);
    });
    if bg_resp.context_menu_opened() {
        crate::interaction::mark_context_menu_open(ui.ctx());
    }

    let y = rect.bottom() - 0.5;
    ui.painter().line_segment(
        [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
        Stroke::new(1.0_f32, pal.border_subtle),
    );
    cols_changed
}

#[allow(clippy::too_many_arguments)]
fn header_label(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    text: &str,
    col: InspectColumn,
    sort_state: &InspectSortState,
    font: &egui::FontId,
    pal: &Palette,
    align: Align2,
) -> bool {
    let active = sort_state.column == col;
    let label = if active {
        if sort_state.asc {
            format!("{text} ↑")
        } else {
            format!("{text} ↓")
        }
    } else {
        text.to_string()
    };
    let resp = ui.interact(rect, id, egui::Sense::click());
    let color = if active || resp.hovered() {
        pal.text_primary
    } else {
        pal.text_subtle
    };
    let pos = match align {
        Align2::LEFT_CENTER => Pos2::new(rect.left(), rect.center().y),
        Align2::RIGHT_CENTER => Pos2::new(rect.right(), rect.center().y),
        _ => rect.center(),
    };
    ui.painter().text(pos, align, label, font.clone(), color);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

pub fn sort_tracks_slice(tracks: &mut [&Track], sort: InspectSortState) {
    tracks.sort_by(|a, b| compare_tracks(a, b, sort));
}

fn compare_tracks(a: &Track, b: &Track, sort: InspectSortState) -> std::cmp::Ordering {
    let ord = match sort.column {
        InspectColumn::Position => a.position.cmp(&b.position),
        InspectColumn::Title => cmp_ignore_ascii_case(&a.title, &b.title),
        InspectColumn::Artist => cmp_ignore_ascii_case(
            a.primary_artist_name().unwrap_or(""),
            b.primary_artist_name().unwrap_or(""),
        ),
        InspectColumn::Album => cmp_ignore_ascii_case(album_name(a), album_name(b)),
        InspectColumn::Duration => a.duration_sec.cmp(&b.duration_sec),
        InspectColumn::Type => a
            .music_video_type
            .short_label()
            .cmp(b.music_video_type.short_label()),
        InspectColumn::Status => a
            .availability
            .is_available()
            .cmp(&b.availability.is_available()),
    };
    let ord = ord.then_with(|| a.position.cmp(&b.position));
    if sort.asc { ord } else { ord.reverse() }
}

fn album_name(t: &Track) -> &str {
    t.album.as_ref().map_or("", |x| x.name.as_str())
}

fn matches_filter(t: &Track, needle: &str) -> bool {
    needle.is_empty()
        || contains_ignore_ascii_case(&t.title, needle)
        || contains_ignore_ascii_case(t.primary_artist_name().unwrap_or_default(), needle)
        || contains_ignore_ascii_case(album_name(t), needle)
        || contains_ignore_ascii_case(&t.video_id, needle)
}

/// Rows of the last filter + sort; the weak pointer pins the draft it was built from.
#[derive(Clone)]
struct VisibleMemo {
    playlist: Weak<Playlist>,
    needle: String,
    sort: InspectSortState,
    rows: Arc<[usize]>,
}

/// Cached row count for `pid` when the visible-row memo matches; `None` if uncached.
#[must_use]
pub(crate) fn cached_visible_row_count(ctx: &egui::Context, pl_id: &str) -> Option<usize> {
    let memo_id = egui::Id::new("inspect_visible_rows");
    ctx.data(|d| {
        d.get_temp::<VisibleMemo>(memo_id)
            .and_then(|memo| memo.playlist.upgrade().map(|p| (p, memo.rows.len())))
            .filter(|(p, _)| p.id == pl_id)
            .map(|(_, len)| len)
    })
}

/// Indexes into `pl.tracks` after the filter and sort, recomputed only when one of them changes.
pub(crate) fn visible_rows(
    ctx: &egui::Context,
    pl: &Arc<Playlist>,
    needle: &str,
    sort: InspectSortState,
) -> Arc<[usize]> {
    let memo_id = egui::Id::new("inspect_visible_rows");
    if let Some(memo) = ctx.data(|d| d.get_temp::<VisibleMemo>(memo_id))
        && Weak::ptr_eq(&memo.playlist, &Arc::downgrade(pl))
        && memo.needle == needle
        && memo.sort == sort
    {
        return memo.rows;
    }
    let mut picked: Vec<(usize, &Track)> = pl
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| matches_filter(t, needle))
        .collect();
    picked.sort_by(|a, b| compare_tracks(a.1, b.1, sort));
    let rows: Arc<[usize]> = picked.into_iter().map(|(i, _)| i).collect();
    ctx.data_mut(|d| {
        d.insert_temp(
            memo_id,
            VisibleMemo {
                playlist: Arc::downgrade(pl),
                needle: needle.to_string(),
                sort,
                rows: Arc::clone(&rows),
            },
        );
    });
    rows
}

#[cfg(test)]
#[path = "inspect_sort_tests.rs"]
mod tests;

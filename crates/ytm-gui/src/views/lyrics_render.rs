//! Virtualized timed and plain lyric list renderers using cached egui galleys.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Vec2};

use crate::gui_config::LyricsTextSize;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::theme::Palette;
use crate::tokens;
use crate::views::lyrics_panel::layout::{
    OVERSCAN_PT, PlainLayoutCache, TimedLayoutCache, line_color, paint_edge_fade,
};
use crate::views::lyrics_panel_model::{
    LyricsUi, TimedView, active_line_target_offset, interlude_text_and_tick, ms_until_next_word,
    seek_target_sec,
};

const MAX_TEXT_COLUMN_W: f32 = 620.0;
const ROW_PAD_X: f32 = 10.0;
const ROW_PAD_Y: f32 = 5.0;

#[derive(Default)]
pub(super) struct ListOutcome {
    pub(super) seek_to_sec: Option<f64>,
    pub(super) user_scrolled: bool,
    pub(super) active: Option<usize>,
    pub(super) repaint_in_ms: Option<u64>,
    pub(super) anim_running: bool,
}

fn scaled_pt(ui: &egui::Ui, base_pt: f32) -> f32 {
    let body = egui::TextStyle::Body.resolve(ui.style()).size;
    let scale = (body / tokens::FONT_BODY).clamp(0.8, 1.5);
    base_pt * scale
}

pub(super) struct RenderEnv {
    pub(super) lang: ResolvedLang,
    pub(super) pal: Palette,
    pub(super) bg: Color32,
    pub(super) text_size: LyricsTextSize,
    pub(super) reduced_motion: bool,
    pub(super) playing: bool,
}

pub(super) fn plain_list(ui: &mut egui::Ui, env: &RenderEnv, payload_rev: u64, text: &str) {
    let pal = env.pal;
    let font_pt = scaled_pt(ui, env.text_size.plain_pt());
    let gap = tokens::SPACE_SM;
    let cache_id = ui.id().with("lyrics_plain_layout_cache");
    let avail_w = ui.available_width();
    let col_w = avail_w.clamp(120.0, MAX_TEXT_COLUMN_W);
    let pad_left = ((avail_w - col_w) * 0.5).max(tokens::SPACE_XS);
    let text_w = (col_w - pad_left.min(tokens::SPACE_MD) - tokens::SPACE_MD).max(100.0);
    let view_h = ui.available_height().max(80.0);
    let top_pad = tokens::SPACE_LG;
    let bottom_pad = tokens::PLAYER_CLEARANCE + tokens::SPACE_XL;

    let mut cache = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<PlainLayoutCache>(cache_id))
        .unwrap_or_default();
    cache.prepare(payload_rev, text, text_w, font_pt, gap);

    let scroll = egui::ScrollArea::vertical()
        .id_salt("lyrics_plain_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let total_h = top_pad + cache.total_height + bottom_pad;
            let (area_rect, _) = ui
                .allocate_exact_size(Vec2::new(avail_w.max(120.0), total_h), egui::Sense::hover());
            let y_offset = (ui.clip_rect().top() - area_rect.top() - top_pad).max(0.0);
            let y_min = y_offset - OVERSCAN_PT;
            let y_max = y_offset + view_h + OVERSCAN_PT;
            let start = cache.first_visible(y_min);
            for idx in start..cache.lines.len() {
                let y_top = cache.lines[idx].1.y_top;
                if y_top > y_max {
                    break;
                }
                if let Some(galley) = cache.ensure_galley(ui, idx, text_w, font_pt) {
                    let pos = Pos2::new(
                        area_rect.left() + pad_left,
                        area_rect.top() + top_pad + y_top,
                    );
                    ui.painter().galley(pos, galley, pal.text_primary);
                }
            }
        });

    let max_offset = (scroll.content_size.y - scroll.inner_rect.height()).max(0.0);
    paint_edge_fade(
        ui.painter(),
        scroll.inner_rect,
        env.bg,
        scroll.state.offset.y > 0.5,
        scroll.state.offset.y < max_offset - 0.5,
    );
    ui.ctx().data_mut(|d| d.insert_temp(cache_id, cache));
}

pub(super) fn timed_list(
    ui: &mut egui::Ui,
    lyrics_ui: &mut LyricsUi,
    env: &RenderEnv,
    view: TimedView<'_>,
    pos_ms: u64,
    now_t: f64,
) -> ListOutcome {
    let lang = env.lang;
    let pal = env.pal;
    let reduced_motion = env.reduced_motion;
    let offset_ms = lyrics_ui.offset_ms;
    let font_pt = scaled_pt(ui, env.text_size.line_pt());
    let gap = env.text_size.line_gap();
    let (active, until) = view.active_row(pos_ms);
    let mut out = ListOutcome {
        active,
        repaint_in_ms: until,
        ..ListOutcome::default()
    };

    let avail_w = ui.available_width();
    let view_h = ui.available_height().max(80.0);
    let col_w = avail_w.clamp(120.0, MAX_TEXT_COLUMN_W);
    let pad_left = ((avail_w - col_w) * 0.5).max(0.0);
    let text_w = (col_w - ROW_PAD_X * 2.0 - tokens::SPACE_MD).max(100.0);
    let top_pad = (view_h * 0.30).max(tokens::SPACE_XL);
    let bottom_pad = (view_h * 0.65).max(tokens::SPACE_3XL) + tokens::PLAYER_CLEARANCE;

    let cache_id = ui.id().with("lyrics_timed_layout_cache");
    let mut cache = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<TimedLayoutCache>(cache_id))
        .unwrap_or_default();
    let prev_total_h = cache.total_height;
    cache.prepare(lyrics_ui.payload_rev, view, text_w, font_pt, gap);

    if let Some(a_idx) = active
        && let Some(row) = view.get(a_idx)
        && !row.interlude
        && !row.text.trim().is_empty()
    {
        let _ = cache.ensure_galley(ui, a_idx, row.text, text_w, font_pt, gap);
    }

    let layout_key = (
        (view_h / 4.0).round() as i32,
        (text_w / 4.0).round() as i32,
        (font_pt * 10.0).round() as i32,
        (gap * 10.0).round() as i32,
    );
    let geometry_changed = lyrics_ui.scroll.last_layout_key != Some(layout_key)
        || (cache.total_height - prev_total_h).abs() > 1.0;
    lyrics_ui.scroll.last_layout_key = Some(layout_key);

    let max_offset_est = (top_pad + cache.total_height + bottom_pad - view_h).max(0.0);
    let snap_now = reduced_motion || !env.playing;
    let follow_line = lyrics_ui.should_follow(active);
    let follow_intro =
        !lyrics_ui.scroll_paused && active.is_none() && lyrics_ui.last_active.is_some();
    let follow_resize = !lyrics_ui.scroll_paused && active.is_some() && geometry_changed;
    let mut driven_offset: Option<f32> = None;

    if (follow_line || follow_resize)
        && let Some(a_idx) = active
        && let Some(center_y) = cache.row_center_y(a_idx)
    {
        let target_y = active_line_target_offset(top_pad + center_y, view_h, max_offset_est);
        driven_offset = Some(lyrics_ui.scroll.start_or_snap(
            target_y,
            now_t,
            snap_now || follow_resize,
        ));
    } else if follow_intro {
        driven_offset = Some(lyrics_ui.scroll.start_or_snap(0.0, now_t, snap_now));
    } else if !lyrics_ui.scroll_paused
        && let Some(y) = lyrics_ui.scroll.tick(now_t, snap_now)
    {
        driven_offset = Some(y.clamp(0.0, max_offset_est));
    }

    let prev_offset = lyrics_ui.scroll.offset_y;
    let mut area = egui::ScrollArea::vertical()
        .id_salt("lyrics_timed_scroll")
        .auto_shrink([false, false])
        .drag_to_scroll(true);
    if let Some(y) = driven_offset {
        area = area.vertical_scroll_offset(y);
    }

    let scroll = area.show(ui, |ui| {
        let total_h = top_pad + cache.total_height + bottom_pad;
        let (area_rect, _) =
            ui.allocate_exact_size(Vec2::new(avail_w.max(120.0), total_h), egui::Sense::hover());
        let clip_top = ui.clip_rect().top();
        let y_min = (clip_top - area_rect.top() - top_pad) - OVERSCAN_PT;
        let y_max = (clip_top - area_rect.top() - top_pad) + view_h + OVERSCAN_PT;
        let start = cache.first_visible(y_min);
        let hover_pad = Vec2::new(ROW_PAD_X, ROW_PAD_Y);

        for idx in start..view.len() {
            let y_top = cache.lines[idx].y_top;
            if y_top > y_max {
                break;
            }
            let Some(row) = view.get(idx) else { continue };
            let is_active = active == Some(idx);
            let is_interlude = row.interlude || row.text.trim().is_empty();
            let next_start = (idx + 1 < view.len()).then(|| view.start_ms(idx + 1));

            let (galley, sweep_used) = if is_interlude {
                let (label, tick) = interlude_text_and_tick(is_active, pos_ms, next_start, lang);
                if let Some(t) = tick {
                    out.repaint_in_ms = out.repaint_in_ms.into_iter().chain([t]).min();
                }
                let g = ui.fonts(|f| {
                    f.layout_no_wrap(
                        label,
                        egui::FontId::proportional(font_pt * 0.9),
                        Color32::PLACEHOLDER,
                    )
                });
                (g, false)
            } else if is_active && !row.words.is_empty() {
                out.repaint_in_ms = out
                    .repaint_in_ms
                    .into_iter()
                    .chain(ms_until_next_word(row.words, pos_ms))
                    .min();
                let g = cache
                    .active_sweep_galley(ui, idx, row.text, &row, pos_ms, text_w, font_pt, &pal);
                (g, true)
            } else if let Some(g) = cache.ensure_galley(ui, idx, row.text, text_w, font_pt, gap) {
                (g, false)
            } else {
                continue;
            };

            let row_pos = Pos2::new(
                area_rect.left() + pad_left + ROW_PAD_X,
                area_rect.top() + top_pad + y_top,
            );
            let row_rect = Rect::from_min_size(
                row_pos - hover_pad,
                Vec2::new(col_w.min(avail_w), galley.size().y + ROW_PAD_Y * 2.0),
            );
            let resp = ui
                .interact(
                    row_rect,
                    ui.id().with(("lyrics_row", idx)),
                    egui::Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(tr(lang, Key::LyricsSeekHint));
            if resp.hovered() {
                ui.painter().rect_filled(
                    row_rect,
                    CornerRadius::same(tokens::RADIUS_CONTROL),
                    pal.bg_hover,
                );
            }
            let color = line_color(idx, active, resp.hovered(), &pal);
            let fallback = if sweep_used { pal.text_primary } else { color };
            ui.painter().galley(row_pos, galley, fallback);
            if resp.clicked() {
                out.seek_to_sec = Some(seek_target_sec(row.start_ms, offset_ms));
            }
        }
    });

    let max_offset = (scroll.content_size.y - scroll.inner_rect.height()).max(0.0);
    let actual_y = scroll.state.offset.y;
    let pointer_in_area = ui.rect_contains_pointer(scroll.inner_rect);
    let wheel_input = pointer_in_area
        && ui.input(|i| i.raw_scroll_delta.y.abs() > 0.0 || i.smooth_scroll_delta.y.abs() > 0.0);
    let drag_input = pointer_in_area
        && ui.input(|i| i.pointer.is_decidedly_dragging() && i.pointer.delta().y.abs() > 0.5);
    let offset_moved = driven_offset.is_none()
        && prev_offset.is_some_and(|p| (actual_y - p.clamp(0.0, max_offset)).abs() > 1.5);
    out.user_scrolled = wheel_input || drag_input || offset_moved;

    lyrics_ui.scroll.offset_y = Some(actual_y);
    lyrics_ui.scroll.last_max_offset = max_offset;
    out.anim_running = lyrics_ui.scroll.anim_active && !out.user_scrolled;

    paint_edge_fade(
        ui.painter(),
        scroll.inner_rect,
        env.bg,
        actual_y > 0.5,
        actual_y < max_offset - 0.5,
    );
    ui.ctx().data_mut(|d| d.insert_temp(cache_id, cache));
    out
}

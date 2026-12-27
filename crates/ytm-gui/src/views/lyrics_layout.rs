//! Cached, virtualized text layout and soft edge fades for the V2 lyrics panel.
//!
//! Only visible rows are laid out and painted. Galleys use `Color32::PLACEHOLDER` so the same
//! cached `Arc<Galley>` renders in past, upcoming, active, or hovered colors with zero re-layout.
//! They are centre-aligned: paint them at the column's centre x.

use std::sync::Arc;

use eframe::egui::{self, Color32, FontId, Galley, Mesh, Pos2, Rect};

use crate::theme::Palette;
use crate::views::lyrics_panel_model::{Row, TimedView, sung_prefix_len};

/// Soft fade band height at the top and bottom of the scroll viewport (pt).
const EDGE_FADE_PT: f32 = 28.0;
/// Quantize width so tiny resize jitter does not thrash cached galleys.
const WIDTH_BUCKET: f32 = 4.0;
/// Extra vertical band kept warm above and below the viewport.
pub(super) const OVERSCAN_PT: f32 = 120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TimedKey {
    payload_rev: u64,
    identity: (u8, usize, usize, u64, u64),
    width_px: i32,
    font_pt_x10: i32,
    gap_x10: i32,
}

#[derive(Clone)]
pub(super) struct CachedLine {
    pub(super) y_top: f32,
    pub(super) height: f32,
    pub(super) galley: Option<Arc<Galley>>,
}

#[derive(Clone)]
struct SweepCache {
    row_idx: usize,
    split_bytes: usize,
    width_px: i32,
    font_pt_x10: i32,
    accent: Color32,
    primary: Color32,
    galley: Arc<Galley>,
}

/// Per-viewport cached layout for timed lyrics (stored in `ctx.data_mut`).
#[derive(Clone, Default)]
pub(super) struct TimedLayoutCache {
    key: Option<TimedKey>,
    pub(super) lines: Vec<CachedLine>,
    pub(super) total_height: f32,
    sweep: Option<SweepCache>,
}

impl TimedLayoutCache {
    /// Prepare row offsets for `view`; reuses existing galleys when the cache key matches.
    pub(super) fn prepare(
        &mut self,
        payload_rev: u64,
        view: TimedView<'_>,
        width: f32,
        font_pt: f32,
        gap: f32,
    ) {
        let width_px = quantize_width(width);
        let key = TimedKey {
            payload_rev,
            identity: view.identity(),
            width_px,
            font_pt_x10: (font_pt * 10.0).round() as i32,
            gap_x10: (gap * 10.0).round() as i32,
        };
        if self.key == Some(key) && self.lines.len() == view.len() {
            return;
        }
        self.key = Some(key);
        self.sweep = None;
        self.lines.clear();
        self.lines.reserve(view.len());

        let wrap_w = width_px as f32;
        let line_h = (font_pt * 1.32).round();
        let mut y = 0.0_f32;
        for idx in 0..view.len() {
            let text = view.get(idx).map_or("", |r| r.text);
            let h = estimate_height(text, wrap_w, font_pt, line_h);
            self.lines.push(CachedLine {
                y_top: y,
                height: h,
                galley: None,
            });
            y += h + gap;
        }
        self.total_height = if view.is_empty() { 0.0 } else { y - gap };
    }

    /// First row index whose bottom is at or below `y_min` (O(log N)).
    pub(super) fn first_visible(&self, y_min: f32) -> usize {
        self.lines.partition_point(|l| l.y_top + l.height < y_min)
    }

    /// Center Y coordinate of row `idx` relative to the start of the lyric column.
    pub(super) fn row_center_y(&self, idx: usize) -> Option<f32> {
        self.lines.get(idx).map(|l| l.y_top + l.height * 0.5)
    }

    /// Ensure row `idx` has a laid-out galley; shifts subsequent `y_top` values if height changed.
    pub(super) fn ensure_galley(
        &mut self,
        ui: &egui::Ui,
        idx: usize,
        text: &str,
        width: f32,
        font_pt: f32,
        gap: f32,
    ) -> Option<Arc<Galley>> {
        let existing = self.lines.get(idx)?.galley.clone();
        if existing.is_some() {
            return existing;
        }
        let wrap_w = quantize_width(width) as f32;
        let font = FontId::proportional(font_pt);
        let galley = ui.fonts(|f| {
            let mut job = egui::text::LayoutJob::single_section(
                text.to_owned(),
                egui::TextFormat {
                    font_id: font,
                    color: Color32::PLACEHOLDER,
                    ..egui::TextFormat::default()
                },
            );
            job.wrap.max_width = wrap_w;
            job.halign = egui::Align::Center;
            f.layout_job(job)
        });
        let measured_h = galley.size().y.max(font_pt * 1.15);
        let old_h = self.lines[idx].height;
        let delta = measured_h - old_h;
        self.lines[idx].height = measured_h;
        self.lines[idx].galley = Some(galley.clone());
        if delta.abs() > 0.5 {
            for line in &mut self.lines[idx + 1..] {
                line.y_top += delta;
            }
            self.total_height += delta;
        }
        let _ = gap;
        Some(galley)
    }

    /// Cached galley for a word-timed active line; re-laid out only when the sung word changes.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn active_sweep_galley(
        &mut self,
        ui: &egui::Ui,
        idx: usize,
        text: &str,
        row: &Row<'_>,
        pos_ms: u64,
        width: f32,
        font_pt: f32,
        pal: &Palette,
    ) -> Arc<Galley> {
        let split = sung_prefix_len(text, row.words, pos_ms);
        let width_px = quantize_width(width);
        let font_pt_x10 = (font_pt * 10.0).round() as i32;
        if let Some(cached) = &self.sweep
            && cached.row_idx == idx
            && cached.split_bytes == split
            && cached.width_px == width_px
            && cached.font_pt_x10 == font_pt_x10
            && cached.accent == pal.playing_accent
            && cached.primary == pal.text_primary
        {
            return cached.galley.clone();
        }
        let font = FontId::proportional(font_pt);
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width_px as f32;
        job.halign = egui::Align::Center;
        for (part, color) in [
            (&text[..split], pal.playing_accent),
            (&text[split..], pal.text_primary),
        ] {
            if !part.is_empty() {
                job.append(
                    part,
                    0.0,
                    egui::TextFormat {
                        font_id: font.clone(),
                        color,
                        ..egui::TextFormat::default()
                    },
                );
            }
        }
        let galley = ui.fonts(|f| f.layout_job(job));
        self.sweep = Some(SweepCache {
            row_idx: idx,
            split_bytes: split,
            width_px,
            font_pt_x10,
            accent: pal.playing_accent,
            primary: pal.text_primary,
            galley: galley.clone(),
        });
        galley
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PlainKey {
    payload_rev: u64,
    ptr: usize,
    byte_len: usize,
    width_px: i32,
    font_pt_x10: i32,
}

/// Per-viewport cached layout for untimed plain lyrics.
#[derive(Clone, Default)]
pub(super) struct PlainLayoutCache {
    key: Option<PlainKey>,
    pub(super) lines: Vec<(String, CachedLine)>,
    pub(super) total_height: f32,
}

impl PlainLayoutCache {
    pub(super) fn prepare(
        &mut self,
        payload_rev: u64,
        text: &str,
        width: f32,
        font_pt: f32,
        gap: f32,
    ) {
        let width_px = quantize_width(width);
        let key = PlainKey {
            payload_rev,
            ptr: text.as_ptr() as usize,
            byte_len: text.len(),
            width_px,
            font_pt_x10: (font_pt * 10.0).round() as i32,
        };
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        self.lines.clear();
        let wrap_w = width_px as f32;
        let line_h = (font_pt * 1.45).round();
        let mut y = 0.0_f32;
        for raw in text.lines() {
            let trimmed = raw.trim_end();
            let h = if trimmed.is_empty() {
                line_h * 0.75
            } else {
                estimate_height(trimmed, wrap_w, font_pt, line_h)
            };
            self.lines.push((
                trimmed.to_owned(),
                CachedLine {
                    y_top: y,
                    height: h,
                    galley: None,
                },
            ));
            y += h + gap;
        }
        self.total_height = y;
    }

    pub(super) fn first_visible(&self, y_min: f32) -> usize {
        self.lines
            .partition_point(|(_, l)| l.y_top + l.height < y_min)
    }

    pub(super) fn ensure_galley(
        &mut self,
        ui: &egui::Ui,
        idx: usize,
        width: f32,
        font_pt: f32,
    ) -> Option<Arc<Galley>> {
        let (text, line) = self.lines.get(idx)?;
        if text.is_empty() {
            return None;
        }
        if let Some(g) = &line.galley {
            return Some(g.clone());
        }
        let wrap_w = quantize_width(width) as f32;
        let font = FontId::proportional(font_pt);
        let galley = ui.fonts(|f| {
            let mut job = egui::text::LayoutJob::single_section(
                text.clone(),
                egui::TextFormat {
                    font_id: font,
                    color: Color32::PLACEHOLDER,
                    ..egui::TextFormat::default()
                },
            );
            job.wrap.max_width = wrap_w;
            job.halign = egui::Align::Center;
            f.layout_job(job)
        });
        let measured_h = galley.size().y.max(font_pt * 1.2);
        let delta = measured_h - self.lines[idx].1.height;
        self.lines[idx].1.height = measured_h;
        self.lines[idx].1.galley = Some(galley.clone());
        if delta.abs() > 0.5 {
            for (_, next) in &mut self.lines[idx + 1..] {
                next.y_top += delta;
            }
            self.total_height += delta;
        }
        Some(galley)
    }
}

/// Calm text color for a timed lyric line (regular weight, colour distinguishes state).
pub(super) fn line_color(
    idx: usize,
    active: Option<usize>,
    hovered: bool,
    pal: &Palette,
) -> Color32 {
    if active == Some(idx) || hovered {
        pal.text_primary
    } else if active.is_some_and(|a| idx < a) {
        pal.text_subtle.gamma_multiply(0.50)
    } else {
        pal.text_muted.gamma_multiply(0.68)
    }
}

/// Cheap 4-vertex alpha-gradient fade over the top and bottom edges of the lyrics viewport.
pub(super) fn paint_edge_fade(
    painter: &egui::Painter,
    rect: Rect,
    bg: Color32,
    top_fade: bool,
    bottom_fade: bool,
) {
    let h = EDGE_FADE_PT.min(rect.height() * 0.16);
    if h < 2.0 {
        return;
    }
    let transparent = Color32::TRANSPARENT;
    if top_fade {
        let band = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + h));
        painter.add(egui::Shape::mesh(vertical_fade_mesh(band, bg, transparent)));
    }
    if bottom_fade {
        let band = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - h), rect.max);
        painter.add(egui::Shape::mesh(vertical_fade_mesh(band, transparent, bg)));
    }
}

fn vertical_fade_mesh(rect: Rect, top: Color32, bottom: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let uv = Pos2::ZERO;
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    let _ = uv;
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh
}

fn quantize_width(width: f32) -> i32 {
    ((width.max(120.0) / WIDTH_BUCKET).floor() * WIDTH_BUCKET) as i32
}

fn estimate_height(text: &str, wrap_w: f32, font_pt: f32, line_h: f32) -> f32 {
    let avg_char_w = (font_pt * 0.52).max(4.0);
    let chars_per_line = (wrap_w / avg_char_w).max(8.0);
    let lines = (text.chars().count().max(1) as f32 / chars_per_line).ceil();
    lines.max(1.0) * line_h
}

use eframe::egui;

use crate::app::YtmGuiApp;
use crate::contracts::MiniPlayerGeometry;
use crate::mini_player::{
    MINI_EDGE_MARGIN, MINI_MIN_HEIGHT, MINI_MIN_WIDTH, MINI_SNAP_THRESHOLD, clamp_pos_to_monitor,
    default_anchor_pos, effective_idle_alpha, monitor_key, snap_to_monitor_edges,
};
use crate::state::WorkerCmd;

#[path = "mini_player_contents.rs"]
mod mini_player_contents;
use mini_player_contents::render_mini_contents;

/// Space between the window border and its contents.
const PADDING: f32 = 8.0;

/// Render the borderless, always-on-top Mini Player secondary viewport when open.
pub(crate) fn show_mini_player_viewport(ctx: &egui::Context, app: &mut YtmGuiApp) {
    if !app.mini_player.open {
        app.mini_player.topmost_applied = false;
        return;
    }
    #[cfg(feature = "screenshot-harness")]
    if std::env::var_os("DALGA_SCREENSHOT_OUT").is_some() {
        ctx.set_embed_viewports(true);
    }
    let vp_id = egui::ViewportId::from_hash_of("dalga_mini_player");
    let mkey = app
        .mini_player
        .last_monitor_key
        .clone()
        .unwrap_or_else(|| "default".to_string());
    let saved = app.gui_config.mini_player_layouts.get(&mkey).copied();
    let desired_size = app.mini_player.desired_size(saved.as_ref());

    let mut builder = egui::ViewportBuilder::default()
        .with_title("Dalga Mini")
        .with_app_id("dalga-mini")
        .with_visible(true)
        .with_decorations(false)
        .with_resizable(true)
        .with_always_on_top()
        .with_min_inner_size([MINI_MIN_WIDTH, MINI_MIN_HEIGHT]);
    // Only the new window gets a size from here: afterwards `fit_height` owns it, and a changed
    // builder value would undo the width the user chose.
    if !app.mini_player.topmost_applied {
        builder = builder.with_inner_size(desired_size);
    }
    if let Some(geom) = saved
        && let Some(pos) = crate::win_reveal::sanitize_window_pos(geom.x, geom.y)
    {
        builder = builder.with_position(pos);
    }
    if let Some(icon) = crate::brand::load_window_icon() {
        builder = builder.with_icon(std::sync::Arc::new(icon));
    }

    ctx.show_viewport_immediate(vp_id, builder, |mini_ctx, class| {
        if class == egui::ViewportClass::Embedded {
            let mut open = app.mini_player.open;
            let pal = app.theme_state.palette;
            let win_frame = egui::Frame::window(&mini_ctx.style())
                .fill(pal.bg_floating)
                .stroke(egui::Stroke::new(1.0_f32, pal.border_subtle))
                .corner_radius(egui::CornerRadius::same(crate::tokens::RADIUS_OVERLAY))
                .shadow(crate::views::player_bar::layout::floating_shadow(
                    pal.dark_mode,
                ))
                .inner_margin(PADDING);
            egui::Window::new("Dalga Mini")
                .open(&mut open)
                .title_bar(false)
                .frame(win_frame)
                .collapsible(false)
                .resizable(true)
                .anchor(egui::Align2::RIGHT_BOTTOM, [-18.0, -78.0])
                .default_size(desired_size)
                .show(mini_ctx, |ui| {
                    render_mini_contents(ui, mini_ctx, ctx, app, false);
                });
            app.mini_player.open = open;
            return;
        }

        if mini_ctx.input(|i| i.viewport().close_requested()) {
            app.mini_player.open = false;
            return;
        }

        let mon_size = mini_ctx.input(|i| i.viewport().monitor_size);
        let cur_key = monitor_key(mon_size);
        app.mini_player.last_monitor_key = Some(cur_key.clone());

        if app.mini_player.applied_geometry_for_key.as_deref() != Some(&cur_key) {
            app.mini_player.applied_geometry_for_key = Some(cur_key.clone());
            if let Some(geom) = app.gui_config.mini_player_layouts.get(&cur_key).copied() {
                let target = if let Some(msz) = mon_size {
                    snap_to_monitor_edges(
                        egui::pos2(geom.x, geom.y),
                        egui::vec2(geom.width, geom.height),
                        msz,
                        MINI_SNAP_THRESHOLD,
                        MINI_EDGE_MARGIN,
                    )
                } else {
                    egui::pos2(geom.x, geom.y)
                };
                mini_ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(target));
            } else if let Some(msz) = mon_size {
                let anchor = default_anchor_pos(desired_size, msz);
                mini_ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(anchor));
            }
        }

        if !app.mini_player.topmost_applied {
            app.mini_player.topmost_applied = true;
            mini_ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
            crate::win_reveal::enforce_mini_player_topmost(true);
            crate::win_hidden_pump::follow_child("Dalga Mini");
        }

        let (pointer_down, outer_rect) =
            mini_ctx.input(|i| (i.pointer.primary_down(), i.viewport().outer_rect));
        mini_panel(mini_ctx, ctx, app);

        #[cfg(feature = "screenshot-harness")]
        if crate::screenshot_seed::maybe_capture_screenshot(mini_ctx, ctx) {
            app.explicit_quit = true;
        }

        if app.mini_player.was_pointer_down
            && !pointer_down
            && let (Some(rect), Some(msz)) = (outer_rect, mon_size)
        {
            let snapped = snap_to_monitor_edges(
                rect.min,
                rect.size(),
                msz,
                MINI_SNAP_THRESHOLD,
                MINI_EDGE_MARGIN,
            );
            if (snapped - rect.min).length() > 0.5 {
                mini_ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(snapped));
            }
            persist_mini_layout(app, &cur_key, snapped, rect.size());
        }
        app.mini_player.was_pointer_down = pointer_down;
    });
    // Closed from inside: the window goes away with the next frame, which a hidden window
    // would not draw by itself.
    if !app.mini_player.open {
        crate::win_hidden_pump::wake(ctx);
    }
}

/// The borderless window's one panel.
fn mini_panel(mini_ctx: &egui::Context, main_ctx: &egui::Context, app: &mut YtmGuiApp) {
    let (hovered, focused) =
        mini_ctx.input(|i| (i.pointer.has_pointer(), i.viewport().focused == Some(true)));
    let alpha = effective_idle_alpha(app.gui_config.mini_player_opacity_on_idle, hovered, focused);
    let pal = app.theme_state.palette;
    let frame = egui::Frame::central_panel(&mini_ctx.style())
        .fill(pal.bg_floating.gamma_multiply(alpha))
        .stroke(egui::Stroke::new(1.0_f32, pal.border_subtle))
        .inner_margin(PADDING);

    let bottom = egui::CentralPanel::default()
        .frame(frame)
        .show(mini_ctx, |ui| {
            // The panel itself always fills the window; this group is as tall as its contents.
            ui.vertical(|ui| render_mini_contents(ui, mini_ctx, main_ctx, app, true))
                .response
                .rect
                .bottom()
        })
        .inner;
    fit_height(mini_ctx, app, bottom + PADDING + 1.0);
}

/// Resize the window to what was drawn, keeping it on the monitor.
fn fit_height(mini_ctx: &egui::Context, app: &mut YtmGuiApp, needed: f32) {
    let needed = needed.ceil().max(MINI_MIN_HEIGHT);
    app.mini_player.content_height = Some(needed);
    let size = mini_ctx.screen_rect().size();
    let (pointer_down, outer, monitor) = mini_ctx.input(|i| {
        let vp = i.viewport();
        (i.pointer.primary_down(), vp.outer_rect, vp.monitor_size)
    });
    // Not while the user drags a border: the two would fight.
    if pointer_down || (size.y - needed).abs() <= 1.0 {
        return;
    }
    let size = egui::vec2(size.x, needed);
    mini_ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    if let (Some(outer), Some(monitor)) = (outer, monitor) {
        let pos = clamp_pos_to_monitor(outer.min, size, monitor);
        if pos != outer.min {
            mini_ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        }
    }
}

fn persist_mini_layout(app: &mut YtmGuiApp, key: &str, pos: egui::Pos2, size: egui::Vec2) {
    let next = MiniPlayerGeometry {
        x: pos.x,
        y: pos.y,
        width: size.x.max(MINI_MIN_WIDTH),
        height: size.y.max(MINI_MIN_HEIGHT),
        mode: app.mini_player.mode,
    };
    let changed = app
        .gui_config
        .mini_player_layouts
        .get(key)
        .is_none_or(|prev| {
            (prev.x - next.x).abs() > 1.0
                || (prev.y - next.y).abs() > 1.0
                || (prev.width - next.width).abs() > 1.0
                || (prev.height - next.height).abs() > 1.0
                || prev.mode != next.mode
        });
    if changed {
        app.gui_config
            .mini_player_layouts
            .insert(key.to_string(), next);
        let _ = app
            .cmd_tx
            .send(WorkerCmd::UpdateGuiConfig(app.gui_config.clone()));
    }
}

#[cfg(test)]
#[path = "mini_player_layout_tests.rs"]
mod tests;

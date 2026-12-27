//! V2 top bar (48 pt high): sidebar toggle when needed, back/forward, centred search field,
//! conditional pending-changes pill, silent status icon, account, and always-visible Settings gear.

use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{SearchFilter, SessionStatus};

use crate::account_state::SessionError;
use crate::account_view::AccountView;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::interaction::search_box_with_clear;
use crate::navigation::{NavEntry, NavHistory};
use crate::search_controller::SearchController;
use crate::shell_icons::{ShellIcon, shell_icon_button};
use crate::sidebar_mode::SidebarMode;
use crate::state::{AsyncState, GuiAppConfig, GuiTab, WorkerCmd};
use crate::status_bus::StatusBus;
use crate::status_ribbon::{RibbonTiming, StatusRibbonCtx, show_status_ribbon};
use crate::sync_queue::SyncQueue;
use crate::system_status::SystemStatus;
use crate::theme::Palette;
use crate::tokens;
use crate::views::account_strip::{AccountClick, top_button};
use crate::views::buttons;

/// All state borrowed by the V2 top bar.
pub struct TopBarCtx<'a> {
    pub lang: ResolvedLang,
    pub palette: &'a Palette,
    pub sidebar_mode: SidebarMode,
    pub sidebar_drawer_open: &'a mut bool,
    pub uses_youtube: bool,
    /// YouTube may be asked: the source mode allows it and an account is connected.
    pub search_youtube: bool,
    pub(crate) account: AccountView,
    pub(crate) account_click: &'a mut Option<AccountClick>,
    pub session: &'a AsyncState<SessionStatus, SessionError>,
    pub active_tab: &'a mut GuiTab,
    pub selected_playlist_id: &'a mut Option<String>,
    pub nav_history: &'a mut NavHistory,
    pub pending_nav: &'a mut Option<NavEntry>,
    pub ui_scale: &'a mut f32,
    pub gui_config: &'a mut GuiAppConfig,
    pub search_controller: &'a mut SearchController,
    pub catalog_query: &'a mut String,
    pub catalog_filter: SearchFilter,
    pub focus_search_once: bool,
    pub status_bus: &'a mut StatusBus,
    pub sync_queue: &'a mut SyncQueue,
    pub sync_drawer_open: &'a mut bool,
    pub(crate) system: &'a SystemStatus,
    pub now_ms: u64,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

/// Output geometry and actions from rendering the top bar.
#[derive(Debug, Clone, Copy)]
pub struct TopBarMetrics {
    pub search_bar_rect: egui::Rect,
    pub settings_rect: egui::Rect,
}

/// Render the 48 pt V2 top bar. Guarantees the Settings gear stays visible even at 560×480 / 125%.
pub fn show_top_bar(ui: &mut egui::Ui, mut ctx: TopBarCtx<'_>) -> egui::Rect {
    show_top_bar_with_metrics(ui, &mut ctx).search_bar_rect
}

/// Render the top bar and return hit rects used by layout tests.
pub fn show_top_bar_with_metrics(ui: &mut egui::Ui, ctx: &mut TopBarCtx<'_>) -> TopBarMetrics {
    let avail_w = ui.available_width();
    let show_brand = avail_w >= 860.0;
    let show_nav_toggle = ctx.sidebar_mode == SidebarMode::Drawer || avail_w >= 900.0;
    let compact_right = avail_w < 760.0;
    let show_ribbon_text = avail_w >= 880.0;
    let has_pending = !ctx.sync_queue.is_empty();

    let left_est =
        if show_brand { 184.0 } else { 0.0 } + if show_nav_toggle { 36.0 } else { 0.0 } + 68.0; // back + forward
    let right_est = 36.0 // Settings gear (always reserved!)
        + 36.0 // Account icon
        + 36.0 // Status icon
        + if has_pending {
            if compact_right { 48.0 } else { 96.0 }
        } else {
            0.0
        };
    let max_search = (avail_w - left_est - right_est - 24.0).clamp(90.0, 320.0);
    let can_center = avail_w >= 820.0;

    let mut search_bar_rect = egui::Rect::NOTHING;
    let mut settings_rect = egui::Rect::NOTHING;

    ui.set_min_height(tokens::CONTROL_H);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
        if can_center {
            let side_w = ((avail_w - max_search - 16.0) * 0.5).max(160.0);
            ui.allocate_ui_with_layout(
                egui::vec2(side_w, tokens::CONTROL_H),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    render_left_controls(ui, ctx, show_nav_toggle, show_brand);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(max_search, tokens::CONTROL_H),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    search_bar_rect = render_search_slot(ui, ctx, max_search);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(
                    (ui.available_width()).max(side_w.min(120.0)),
                    tokens::CONTROL_H,
                ),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    settings_rect = render_right_controls(ui, ctx, show_ribbon_text, compact_right);
                },
            );
        } else {
            // On narrow windows (< 820 pt), reserve the right controls first so the Settings gear
            // can never be pushed off-screen by the search input.
            let right_w = right_est.min(avail_w * 0.52);
            let bar_rect = ui.available_rect_before_wrap();
            let right_rect = egui::Rect::from_min_max(
                egui::pos2(bar_rect.right() - right_w, bar_rect.top()),
                egui::pos2(bar_rect.right(), bar_rect.top() + tokens::CONTROL_H),
            );
            let left_rect = egui::Rect::from_min_max(
                bar_rect.min,
                egui::pos2(
                    (right_rect.left() - tokens::SPACE_XS).max(bar_rect.left()),
                    bar_rect.top() + tokens::CONTROL_H,
                ),
            );
            ui.allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(left_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    render_left_controls(ui, ctx, show_nav_toggle, false);
                    let search_w = (ui.available_width() - 28.0).clamp(48.0, 260.0);
                    search_bar_rect = render_search_slot(ui, ctx, search_w);
                },
            );
            ui.allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(right_rect)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    settings_rect = render_right_controls(ui, ctx, false, true);
                },
            );
        }
    });

    TopBarMetrics {
        search_bar_rect,
        settings_rect,
    }
}

fn render_left_controls(
    ui: &mut egui::Ui,
    ctx: &mut TopBarCtx<'_>,
    show_nav_toggle: bool,
    show_brand: bool,
) {
    let pal = ctx.palette;
    let lang = ctx.lang;
    if show_nav_toggle {
        let is_open = if ctx.sidebar_mode == SidebarMode::Drawer {
            *ctx.sidebar_drawer_open
        } else {
            !ctx.gui_config.nav_collapsed
        };
        let tip = if is_open {
            tr(lang, Key::NavCollapse)
        } else {
            tr(lang, Key::NavExpand)
        };
        if shell_icon_button(ui, ShellIcon::PanelLeft, pal, tip, is_open).clicked() {
            if ctx.sidebar_mode == SidebarMode::Drawer {
                *ctx.sidebar_drawer_open = !*ctx.sidebar_drawer_open;
            } else {
                ctx.gui_config.nav_collapsed = !ctx.gui_config.nav_collapsed;
                let _ = ctx
                    .cmd_tx
                    .send(WorkerCmd::UpdateGuiConfig(ctx.gui_config.clone()));
            }
        }
    }
    if show_brand {
        if let Some(tex) = crate::brand::logo_texture_for_mode(ui.ctx(), pal.dark_mode) {
            ui.add(egui::Image::new((tex.id(), egui::vec2(20.0, 20.0))).corner_radius(4.0));
        }
        ui.label(
            crate::fonts::semibold(crate::brand::APP_NAME)
                .size(tokens::FONT_BODY)
                .color(pal.text_primary),
        );
        ui.add_space(tokens::SPACE_SM);
    }
    if buttons::icon_button(
        ui,
        pal,
        Icon::ArrowLeft,
        tr(lang, Key::Back),
        false,
        ctx.nav_history.can_back(),
    )
    .clicked()
        && let Some(entry) = ctx.nav_history.go_back()
    {
        *ctx.active_tab = entry.tab;
        *ctx.selected_playlist_id = entry.playlist_id.clone();
        *ctx.pending_nav = Some(entry);
    }
    if buttons::icon_button(
        ui,
        pal,
        Icon::ArrowRight,
        tr(lang, Key::Forward),
        false,
        ctx.nav_history.can_forward(),
    )
    .clicked()
        && let Some(entry) = ctx.nav_history.go_forward()
    {
        *ctx.active_tab = entry.tab;
        *ctx.selected_playlist_id = entry.playlist_id.clone();
        *ctx.pending_nav = Some(entry);
    }
}

fn render_search_slot(ui: &mut egui::Ui, ctx: &mut TopBarCtx<'_>, search_width: f32) -> egui::Rect {
    let field_id = egui::Id::new("dalga_global_search_input");
    let had_focus = ui.ctx().memory(|m| m.has_focus(field_id));
    let mut query_buf = ctx.search_controller.query.clone();
    let input_w = (search_width - 24.0).max(40.0);
    let mut out = crate::interaction::SearchBoxOutput::default();
    let search_resp = ui.scope(|ui| {
        out = search_box_with_clear(
            ui,
            "dalga_global_search_input",
            &mut query_buf,
            tr(ctx.lang, Key::SearchPlaceholder),
            input_w,
            ctx.focus_search_once,
        );
    });
    if out.cleared || (query_buf != ctx.search_controller.query && query_buf.trim().is_empty()) {
        ctx.search_controller.clear_query();
        ctx.catalog_query.clear();
    } else if query_buf != ctx.search_controller.query {
        ctx.search_controller
            .on_query_change(&query_buf, ctx.now_ms);
        if !ctx.search_youtube {
            ctx.search_controller.live_loading = false;
        }
    }
    let gained = !had_focus && ui.ctx().memory(|m| m.has_focus(field_id));
    if ctx.focus_search_once || search_resp.response.clicked() || gained {
        ctx.search_controller.dropdown_open = true;
    }
    if out.submitted
        && !query_buf.trim().is_empty()
        && ctx.search_controller.highlighted_idx.is_none()
    {
        let q = query_buf.trim().to_string();
        ctx.gui_config.recent_searches = ctx.search_controller.record_recent(&q);
        ctx.search_controller.dropdown_open = false;
        *ctx.catalog_query = q.clone();
        *ctx.active_tab = GuiTab::Search;
        if ctx.search_youtube {
            ctx.search_controller.start_catalog(&q, ctx.catalog_filter);
        }
    }
    ctx.search_controller
        .send_due(ctx.search_youtube, ctx.now_ms, ctx.cmd_tx);
    search_resp.response.rect
}

fn render_right_controls(
    ui: &mut egui::Ui,
    ctx: &mut TopBarCtx<'_>,
    show_ribbon_text: bool,
    compact_right: bool,
) -> egui::Rect {
    let pal = ctx.palette;
    let lang = ctx.lang;

    // 1. Settings gear is ALWAYS rightmost and ALWAYS visible (even at 560×480 / 125%).
    let settings_active = *ctx.active_tab == GuiTab::Settings;
    let tip = format!("{} (Ctrl+,)", tr(lang, Key::SidebarSettings));
    let gear_resp = buttons::icon_button(ui, pal, Icon::Settings, &tip, false, true);
    if settings_active {
        let icon_rect = egui::Rect::from_center_size(
            gear_resp.rect.center(),
            egui::vec2(tokens::ICON_MD, tokens::ICON_MD),
        );
        ui.painter().rect_filled(
            gear_resp.rect,
            egui::CornerRadius::same(tokens::RADIUS_CONTROL),
            pal.selection_bg,
        );
        Icon::Settings
            .image(tokens::ICON_MD, pal.text_primary)
            .paint_at(ui, icon_rect);
    }
    if gear_resp.clicked() {
        *ctx.active_tab = GuiTab::Settings;
    }
    let settings_rect = gear_resp.rect;

    // 2. Account icon (silent when healthy or when not using YouTube).
    let tooltip = match ctx.session {
        AsyncState::Ready(s) if ctx.account == AccountView::Connected => format!(
            "{} ({})",
            s.account_name
                .as_deref()
                .unwrap_or(tr(lang, Key::AccountConnected)),
            s.channel_handle.as_deref().unwrap_or("-"),
        ),
        _ => tr(lang, ctx.account.message()).to_string(),
    };
    *ctx.account_click = top_button(
        ui,
        pal,
        lang,
        ctx.account,
        &tooltip,
        ctx.uses_youtube,
        compact_right,
    );

    // 3. Status control: silent icon when healthy, text only for errors/running/confirmations.
    if ui.available_width() >= 32.0 {
        show_status_ribbon(
            ui,
            StatusRibbonCtx {
                bus: ctx.status_bus,
                palette: pal,
                lang,
                timing: RibbonTiming {
                    now_ms: ctx.now_ms,
                    ticker_speed: ctx.gui_config.ticker_speed,
                    reduced_motion: ctx.gui_config.reduced_motion,
                },
                system: ctx.system,
                compact: !show_ribbon_text || ui.available_width() < 120.0,
                sync_queue: ctx.sync_queue,
                sync_drawer_open: ctx.sync_drawer_open,
            },
        );
    }

    // 4. Pending-changes pill ONLY when `sync_queue` is non-empty (opens review drawer).
    if ui.available_width() >= 36.0 {
        crate::views::staged_bar::show_pill(
            ui,
            lang,
            pal,
            ctx.sync_queue,
            ctx.sync_drawer_open,
            compact_right,
        );
    }

    // 5. Zoom reset badge only when zoomed and there is room.
    if !compact_right
        && (*ctx.ui_scale - 1.0).abs() > 0.01
        && ui.available_width() >= 48.0
        && buttons::quiet(
            ui,
            pal,
            None,
            &format!("{}%", (*ctx.ui_scale * 100.0).round()),
            true,
        )
        .on_hover_text(txt(
            lang,
            "Yakınlaştırmayı sıfırla (Ctrl+0)",
            "Reset UI zoom (Ctrl+0)",
        ))
        .clicked()
    {
        *ctx.ui_scale = 1.0;
    }

    settings_rect
}

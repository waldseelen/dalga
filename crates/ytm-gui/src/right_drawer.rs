//! Persistent right Queue / Lyrics drawer.
//!
//! At wide content widths it docks as a `SidePanel`. At narrow widths it floats as an overlay
//! `egui::Area` so it never squeezes the page, closes with `Escape`, and ends above the
//! floating player bar (`tokens::PLAYER_CLEARANCE`).

use eframe::egui::{self, Margin, Rect, Stroke, Vec2};

use crate::app::YtmGuiApp;
use crate::command_palette::FocusPane;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::playback_ops::dispatch_play_actions;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::lyrics_panel::show_lyrics_section_with_bg;
use crate::views::player_bar::layout::floating_shadow;
use crate::views::player_bar::widgets::neutral_icon_button;
use crate::views::queue_lyrics::show_queue_section;

/// Content widths below this threshold open the drawer as an overlay instead of docking beside it.
pub const DRAWER_OVERLAY_BELOW: f32 = 960.0;
const DRAWER_DEFAULT_WIDTH: f32 = 360.0;
const DRAWER_MIN_WIDTH: f32 = 280.0;
const DRAWER_MAX_WIDTH: f32 = 520.0;

/// Explicit state machine for the persistent right Playback Drawer (`Closed | Queue | Lyrics`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RightDrawerTab {
    #[default]
    Closed,
    Queue,
    Lyrics,
}

impl RightDrawerTab {
    /// Toggle the Queue tab (opens Queue or closes if already on Queue).
    pub fn toggle_queue(&mut self) {
        *self = match *self {
            Self::Queue => Self::Closed,
            Self::Closed | Self::Lyrics => Self::Queue,
        };
    }

    /// Toggle the Lyrics tab (opens Lyrics directly without requiring Queue, or closes if already on Lyrics).
    pub fn toggle_lyrics(&mut self) {
        *self = match *self {
            Self::Lyrics => Self::Closed,
            Self::Closed | Self::Queue => Self::Lyrics,
        };
    }

    #[must_use]
    pub const fn is_open(self) -> bool {
        !matches!(self, Self::Closed)
    }
}

/// Pure helper deciding whether the right drawer should overlay for `available_width`.
#[must_use]
pub fn should_overlay(available_width: f32) -> bool {
    available_width < DRAWER_OVERLAY_BELOW
}

/// Render the right-hand Queue / Lyrics drawer when open.
pub fn show_right_drawer(ctx: &egui::Context, app: &mut YtmGuiApp, lang: ResolvedLang) {
    if !app.right_drawer.is_open() {
        return;
    }
    if app.focus_pane != FocusPane::Modal
        && !crate::interaction::escape_reserved_for_menu(ctx)
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        app.right_drawer = RightDrawerTab::Closed;
        return;
    }

    let avail = ctx.available_rect();
    let pal = app.theme_state.palette;
    let mut actions = Vec::new();

    if should_overlay(avail.width()) {
        let width = DRAWER_DEFAULT_WIDTH.min((avail.width() - tokens::SPACE_XL).max(240.0));
        let height = (avail.height() - tokens::PLAYER_CLEARANCE).max(160.0);
        let pos = egui::pos2((avail.right() - width).max(avail.left()), avail.top());
        let area_id = egui::Id::new("playback_right_drawer_overlay");
        let frame = egui::Frame::NONE
            .fill(pal.bg_floating)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .shadow(floating_shadow(pal.dark_mode))
            .inner_margin(Margin::symmetric(12, 10));
        egui::Area::new(area_id)
            .order(egui::Order::Middle)
            .fixed_pos(pos)
            .movable(false)
            .interactable(true)
            .constrain(false)
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    let inner_size =
                        Vec2::new((width - 24.0).max(200.0), (height - 20.0).max(120.0));
                    ui.set_min_size(inner_size);
                    ui.set_max_size(inner_size);
                    let shield = Rect::from_min_size(ui.min_rect().min, inner_size);
                    let _ = ui.interact(
                        shield,
                        area_id.with("bg_shield"),
                        egui::Sense::click_and_drag(),
                    );
                    render_drawer_body(ui, app, &pal, lang, pal.bg_floating, &mut actions);
                });
            });
    } else {
        // The player floats beside a docked drawer, never over it: use the full height.
        let frame = egui::Frame::side_top_panel(&ctx.style())
            .fill(pal.bg_panel)
            .inner_margin(Margin {
                left: 12,
                right: 12,
                top: 10,
                bottom: 0,
            });
        egui::SidePanel::right("playback_right_drawer")
            .frame(frame)
            .default_width(DRAWER_DEFAULT_WIDTH)
            .min_width(DRAWER_MIN_WIDTH)
            .max_width(DRAWER_MAX_WIDTH)
            .show(ctx, |ui| {
                render_drawer_body(ui, app, &pal, lang, pal.bg_panel, &mut actions);
            });
    }

    if !actions.is_empty() {
        dispatch_play_actions(actions, app);
    }
}

fn render_drawer_body(
    ui: &mut egui::Ui,
    app: &mut YtmGuiApp,
    pal: &Palette,
    lang: ResolvedLang,
    lyrics_bg: egui::Color32,
    actions: &mut Vec<crate::playback_ops::PlayAction>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
        let q_active = app.right_drawer == RightDrawerTab::Queue;
        let q_resp = if q_active {
            buttons::secondary(
                ui,
                pal,
                Some(Icon::ListMusic),
                tr(lang, Key::PlayerQueue),
                true,
            )
        } else {
            buttons::quiet(
                ui,
                pal,
                Some(Icon::ListMusic),
                tr(lang, Key::PlayerQueue),
                true,
            )
        };
        if q_resp.clicked() {
            app.right_drawer = RightDrawerTab::Queue;
        }

        let l_active = app.right_drawer == RightDrawerTab::Lyrics;
        let l_resp = if l_active {
            buttons::secondary(ui, pal, Some(Icon::Mic), tr(lang, Key::PlayerLyrics), true)
        } else {
            buttons::quiet(ui, pal, Some(Icon::Mic), tr(lang, Key::PlayerLyrics), true)
        };
        if l_resp.clicked() {
            app.right_drawer = RightDrawerTab::Lyrics;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if neutral_icon_button(
                ui,
                pal,
                Icon::Close,
                tr(lang, Key::DrawerClose),
                false,
                true,
            )
            .clicked()
            {
                app.right_drawer = RightDrawerTab::Closed;
            }
        });
    });
    ui.add_space(tokens::SPACE_XS);
    ui.separator();
    ui.add_space(tokens::SPACE_SM);

    match app.right_drawer {
        RightDrawerTab::Closed => {}
        RightDrawerTab::Queue => {
            *actions = show_queue_section(ui, app);
        }
        RightDrawerTab::Lyrics => {
            show_lyrics_section_with_bg(ui, app, lyrics_bg);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    fn test_app(tab: RightDrawerTab) -> YtmGuiApp {
        let (cmd_tx, _) = mpsc::channel();
        let (_, evt_rx) = mpsc::channel();
        let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None);
        app.right_drawer = tab;
        app
    }

    #[test]
    fn right_drawer_state_machine_switches_and_closes_independently() {
        let mut tab = RightDrawerTab::default();
        assert_eq!(tab, RightDrawerTab::Closed);
        assert!(!tab.is_open());

        tab.toggle_lyrics();
        assert_eq!(tab, RightDrawerTab::Lyrics);
        assert!(tab.is_open());

        tab.toggle_queue();
        assert_eq!(tab, RightDrawerTab::Queue);

        tab.toggle_queue();
        assert_eq!(tab, RightDrawerTab::Closed);
    }

    #[test]
    fn escape_closes_drawer_unless_modal_is_open() {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        crate::fonts::install(&ctx);
        crate::theme::apply_theme(&ctx, false, 1.0);

        let mut app = test_app(RightDrawerTab::Queue);
        app.focus_pane = FocusPane::Modal;
        let esc_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(800.0, 600.0),
            )),
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let _ = ctx.run(esc_input.clone(), |ctx| {
            show_right_drawer(ctx, &mut app, ResolvedLang::En);
        });
        assert_eq!(
            app.right_drawer,
            RightDrawerTab::Queue,
            "modal keeps Escape"
        );

        app.focus_pane = FocusPane::Drawer;
        let _ = ctx.run(esc_input, |ctx| {
            show_right_drawer(ctx, &mut app, ResolvedLang::En);
        });
        assert_eq!(app.right_drawer, RightDrawerTab::Closed);
    }

    #[test]
    fn narrow_width_opens_overlay_above_floating_player() {
        assert!(should_overlay(800.0));
        assert!(!should_overlay(1200.0));

        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        crate::fonts::install(&ctx);
        crate::theme::apply_theme(&ctx, false, 1.0);

        let mut app = test_app(RightDrawerTab::Queue);
        let screen = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(720.0, 600.0));
        let mut avail_after = Rect::NOTHING;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                show_right_drawer(ctx, &mut app, ResolvedLang::En);
                avail_after = ctx.available_rect();
            },
        );
        // Overlay must NOT shrink available_rect width (never squeezes the page).
        assert!((avail_after.width() - screen.width()).abs() < 0.5);
    }
}

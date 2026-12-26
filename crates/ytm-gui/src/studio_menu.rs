//! Top horizontal workspace navigation bar and contextual playlist sidebar predicate.

use eframe::egui;

use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::state::GuiTab;
use crate::tab_bar::{Workspace, workspace_of};
use crate::theme::Palette;

/// Returns `true` only for workspaces that own YouTube playlists and need the contextual left sidebar.
#[must_use]
pub const fn workspace_uses_playlist_sidebar(tab: GuiTab) -> bool {
    matches!(
        workspace_of(tab),
        Workspace::HomeExplore
            | Workspace::LibraryPlaylist
            | Workspace::StudioTools
            | Workspace::SafetyHistory
    )
}

/// Tab to show after a playlist is picked in the sidebar. Home & Explore pages (Browse, Search,
/// Queue) never display the selected playlist, so a pick there opens it; playlist tools keep
/// their own tab and simply retarget.
#[must_use]
pub const fn tab_after_playlist_pick(tab: GuiTab) -> GuiTab {
    if matches!(workspace_of(tab), Workspace::HomeExplore) {
        GuiTab::Inspector
    } else {
        tab
    }
}

/// Top horizontal primary navigation bar replacing the always-on left navigation rail.
pub fn show_top_workspace_nav(
    ctx: &egui::Context,
    pal: &Palette,
    lang: ResolvedLang,
    active_tab: &mut GuiTab,
    sync_len: usize,
) {
    let active_ws = workspace_of(*active_tab);
    let safety_label = if sync_len > 0 {
        format!("{} ({sync_len})", Workspace::SafetyHistory.label(lang))
    } else {
        Workspace::SafetyHistory.label(lang).to_string()
    };
    let items = [
        (
            Workspace::Radio,
            Icon::Radio,
            tr(lang, Key::RadioTitle).to_string(),
        ),
        (
            Workspace::LocalLibrary,
            Icon::Music,
            Workspace::LocalLibrary.label(lang).to_string(),
        ),
        (
            Workspace::HomeExplore,
            Icon::Globe,
            Workspace::HomeExplore.label(lang).to_string(),
        ),
        (
            Workspace::Watch,
            Icon::Monitor,
            tr(lang, Key::WatchTitle).to_string(),
        ),
        (
            Workspace::Download,
            Icon::Download,
            tr(lang, Key::DlTitle).to_string(),
        ),
        (
            Workspace::StudioTools,
            Icon::Sparkles,
            Workspace::StudioTools.label(lang).to_string(),
        ),
        (Workspace::SafetyHistory, Icon::Shield, safety_label),
    ];

    let frame = egui::Frame::NONE
        .fill(pal.bg_panel)
        .stroke(egui::Stroke::new(1.0_f32, pal.border_subtle))
        .inner_margin(egui::Margin::symmetric(14, 5));

    egui::TopBottomPanel::top("primary_workspace_nav")
        .frame(frame)
        .show(ctx, |ui| {
            let avail_w = ui.available_width();
            let est_w = 860.0_f32;
            // Below this width the full labels no longer fit on one row (and wrap into a second
            // row that steals vertical space); inactive items shrink to icon-only with a tooltip.
            let compact = avail_w < crate::tokens::NAV_COMPACT_BELOW;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if avail_w > est_w + 24.0 {
                    ui.add_space(((avail_w - est_w) * 0.5).max(0.0));
                }
                for (idx, (ws, icon, label)) in items.iter().enumerate() {
                    if idx == 5 {
                        ui.separator();
                    }
                    let selected = active_ws == *ws
                        || (*ws == Workspace::HomeExplore
                            && active_ws == Workspace::LibraryPlaylist);
                    let icon_col = if selected {
                        pal.accent_primary
                    } else {
                        pal.text_muted
                    };
                    let text_col = if selected {
                        pal.text_primary
                    } else {
                        pal.text_muted
                    };
                    let icon_only = compact && !selected;
                    let btn = if icon_only {
                        egui::Button::image(icon.image(crate::tokens::ICON_INLINE, icon_col))
                    } else {
                        egui::Button::image_and_text(
                            icon.image(crate::tokens::ICON_INLINE, icon_col),
                            egui::RichText::new(label).color(text_col).strong(),
                        )
                    }
                    .corner_radius(6.0)
                    .fill(if selected {
                        pal.accent_selection
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .stroke(egui::Stroke::NONE);
                    let mut resp = ui.add(btn);
                    if icon_only {
                        resp = resp.on_hover_text(label);
                        resp.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
                        });
                    }
                    if selected {
                        let r = resp.rect;
                        ui.painter().line_segment(
                            [
                                egui::pos2(r.left() + 6.0, r.bottom() - 1.0),
                                egui::pos2(r.right() - 6.0, r.bottom() - 1.0),
                            ],
                            egui::Stroke::new(2.0_f32, pal.accent_primary),
                        );
                    }
                    if resp.clicked() {
                        *active_tab = ws.default_tab();
                    }
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The full-label nav must not wrap just above its compact breakpoint.
    #[test]
    fn top_nav_stays_on_one_row_in_both_languages() {
        for lang in [ResolvedLang::En, ResolvedLang::Tr] {
            for width in [900.0_f32, 910.0] {
                let ctx = egui::Context::default();
                crate::fonts::install(&ctx);
                egui_extras::install_image_loaders(&ctx);
                crate::theme::apply_theme(&ctx, false, 1.0);
                let pal = Palette::ultra_dark(crate::contracts::AccentPalette::Emerald);
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 600.0),
                    )),
                    ..Default::default()
                };
                let mut height = 0.0;
                for _ in 0..3 {
                    let _ = ctx.run(input.clone(), |ctx| {
                        let mut tab = GuiTab::Radio;
                        show_top_workspace_nav(ctx, &pal, lang, &mut tab, 999);
                        height = ctx.available_rect().top();
                    });
                }
                assert!(
                    height < 50.0,
                    "{lang:?} nav at {width} pt is {height} pt tall"
                );
            }
        }
    }

    #[test]
    fn contextual_sidebar_hidden_on_non_youtube_workspaces() {
        assert!(!workspace_uses_playlist_sidebar(GuiTab::Radio));
        assert!(!workspace_uses_playlist_sidebar(GuiTab::LocalLibrary));
        assert!(!workspace_uses_playlist_sidebar(GuiTab::Watch));
        assert!(!workspace_uses_playlist_sidebar(GuiTab::Download));
        assert!(!workspace_uses_playlist_sidebar(GuiTab::Settings));
        assert!(workspace_uses_playlist_sidebar(GuiTab::Browse));
        assert!(workspace_uses_playlist_sidebar(GuiTab::Inspector));
        assert!(workspace_uses_playlist_sidebar(GuiTab::Dedupe));
    }

    #[test]
    fn picking_a_playlist_opens_it_from_pages_that_cannot_show_it() {
        for tab in [GuiTab::Browse, GuiTab::Search, GuiTab::QueueLyrics] {
            assert_eq!(tab_after_playlist_pick(tab), GuiTab::Inspector);
        }
        for tab in [
            GuiTab::Inspector,
            GuiTab::Dedupe,
            GuiTab::Sort,
            GuiTab::Sync,
        ] {
            assert_eq!(tab_after_playlist_pick(tab), tab);
        }
    }
}

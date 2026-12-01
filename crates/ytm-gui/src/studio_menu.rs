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
        format!("{} ({sync_len})", Workspace::SafetyHistory.label())
    } else {
        Workspace::SafetyHistory.label().to_string()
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
            Workspace::LocalLibrary.label().to_string(),
        ),
        (
            Workspace::HomeExplore,
            Icon::Globe,
            Workspace::HomeExplore.label().to_string(),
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
            Workspace::StudioTools.label().to_string(),
        ),
        (Workspace::SafetyHistory, Icon::Shield, safety_label),
        (
            Workspace::SettingsAuth,
            Icon::Settings,
            tr(lang, Key::SidebarSettings).to_string(),
        ),
    ];

    let frame = egui::Frame::NONE
        .fill(pal.bg_panel)
        .stroke(egui::Stroke::new(1.0_f32, pal.border_subtle))
        .inner_margin(egui::Margin::symmetric(14, 5));

    egui::TopBottomPanel::top("primary_workspace_nav")
        .frame(frame)
        .show(ctx, |ui| {
            let avail_w = ui.available_width();
            let est_w = 820.0_f32;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if avail_w > est_w + 24.0 {
                    ui.add_space(((avail_w - est_w) * 0.5).max(0.0));
                }
                for (idx, (ws, icon, label)) in items.iter().enumerate() {
                    if idx == 5 || idx == 7 {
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
                    let btn = egui::Button::image_and_text(
                        icon.image(14.0, icon_col),
                        egui::RichText::new(label).color(text_col).strong(),
                    )
                    .corner_radius(6.0)
                    .fill(if selected {
                        pal.accent_selection
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .stroke(egui::Stroke::NONE);
                    let resp = ui.add(btn);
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
}

//! Studio workspace tab row (with overflow menu instead of wrapping) and playlist-sidebar predicates.

use eframe::egui::{self, Color32, CornerRadius, Vec2};

use crate::i18n::{ResolvedLang, txt};
use crate::state::GuiTab;
use crate::tab_bar::{Workspace, tab_tooltip, workspace_of};
use crate::theme::Palette;
use crate::tokens;
use crate::views::layout_helpers::paint_focus_ring;

/// Returns `true` only for workspaces that own YouTube playlists and need the playlist section.
#[must_use]
pub const fn workspace_uses_playlist_sidebar(tab: GuiTab) -> bool {
    matches!(
        workspace_of(tab),
        Workspace::HomeExplore | Workspace::LibraryPlaylist | Workspace::Studio
    )
}

/// Whether `tab` works on the selected playlist: the playlist page itself or a tool that acts on it.
#[must_use]
pub const fn uses_selected_playlist(tab: GuiTab) -> bool {
    matches!(
        tab,
        GuiTab::Inspector
            | GuiTab::Dedupe
            | GuiTab::SmartRoute
            | GuiTab::Sort
            | GuiTab::SetOps
            | GuiTab::Health
            | GuiTab::GenreSplit
    )
}

/// Tab to show after a playlist is picked in the sidebar. Playlist tools keep their own tab and
/// retarget; every other page cannot show the playlist, so a pick there opens it.
#[must_use]
pub const fn tab_after_playlist_pick(tab: GuiTab) -> GuiTab {
    if uses_selected_playlist(tab) {
        tab
    } else {
        GuiTab::Inspector
    }
}

/// Short localized label for each Studio workspace item (6 tools + Changes + Backups).
#[must_use]
pub fn studio_item_label(tab: GuiTab, lang: ResolvedLang, sync_len: usize) -> String {
    match tab {
        GuiTab::Sync if sync_len > 0 => {
            format!("{} ({sync_len})", txt(lang, "Değişiklikler", "Changes"))
        }
        GuiTab::Sync => txt(lang, "Değişiklikler", "Changes").to_string(),
        GuiTab::Snapshots => txt(lang, "Yedekler", "Backups").to_string(),
        other => other.label(lang).to_string(),
    }
}

/// Single neutral V2 sub-tab button (32 pt high, 6 pt radius, neutral active fill).
pub(crate) fn neutral_tab_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    selected: bool,
    tooltip: &str,
) -> egui::Response {
    let font_id = if selected {
        egui::FontId::new(tokens::FONT_BODY, crate::fonts::semibold_family())
    } else {
        egui::FontId::proportional(tokens::FONT_BODY)
    };
    let fg = if selected {
        pal.text_primary
    } else {
        pal.text_muted
    };
    let galley = ui.fonts(|f| f.layout_no_wrap(label.to_owned(), font_id, fg));
    let size = Vec2::new(galley.size().x + tokens::SPACE_LG * 2.0, tokens::CONTROL_H);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = resp.hovered();
    let bg = if selected {
        pal.selection_bg
    } else if hovered {
        pal.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(tokens::RADIUS_CONTROL), bg);
    }
    let text_fg = if selected || hovered {
        pal.text_primary
    } else {
        pal.text_muted
    };
    let text_pos = rect.center() - galley.size() * 0.5;
    ui.painter().galley(text_pos, galley, text_fg);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &resp, pal.focus_ring());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, label)
    });
    resp.on_hover_text(tooltip)
}

/// Measure how many leading items fit inside `avail_w` without wrapping,
/// reserving space for the overflow menu button when at least one item overflows.
#[must_use]
pub fn count_fitting_items(widths: &[f32], avail_w: f32, gap: f32, overflow_btn_w: f32) -> usize {
    let total: f32 = widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32;
    if total <= avail_w {
        return widths.len();
    }
    let budget = (avail_w - overflow_btn_w - gap).max(0.0);
    let mut used = 0.0_f32;
    let mut count = 0;
    for &w in widths {
        let next = if count == 0 { w } else { used + gap + w };
        if next > budget {
            break;
        }
        used = next;
        count += 1;
    }
    count
}

/// Renders the Studio workspace row listing the 6 maintenance tools, Changes, and Backups.
/// Stays strictly on one horizontal line; overflowing items collapse into a "More" menu.
pub fn show_studio_bar(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    active_tab: &mut GuiTab,
    sync_len: usize,
) -> f32 {
    let subs = Workspace::Studio.sub_tabs();
    let organizer_label = txt(lang, "Düzenleyici", "Organizer").to_string();
    let organizer_tip = txt(
        lang,
        "İki panelli liste düzenleyiciyi aç (arama, sürükle-bırak ve toplu işlemler).",
        "Open the two-pane playlist Organizer (search, drag-drop, and batch actions).",
    );
    let mut labels: Vec<String> = subs
        .iter()
        .map(|&t| studio_item_label(t, lang, sync_len))
        .collect();
    labels.push(organizer_label);
    let widths: Vec<f32> = labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let selected = subs.get(i).is_some_and(|&t| *active_tab == t);
            let font_id = if selected {
                egui::FontId::new(tokens::FONT_BODY, crate::fonts::semibold_family())
            } else {
                egui::FontId::proportional(tokens::FONT_BODY)
            };
            let tw = ui.fonts(|f| {
                f.layout_no_wrap(lbl.clone(), font_id, pal.text_primary)
                    .size()
                    .x
            });
            tw + tokens::SPACE_LG * 2.0
        })
        .collect();

    let more_label = txt(lang, "Diğer", "More");
    let more_w = ui.fonts(|f| {
        f.layout_no_wrap(
            more_label.to_owned(),
            egui::FontId::proportional(tokens::FONT_BODY),
            pal.text_muted,
        )
        .size()
        .x
    }) + tokens::SPACE_XL * 2.0;
    let gap = tokens::SPACE_XS;
    let avail_w = ui.available_width();
    let fit = count_fitting_items(&widths, avail_w, gap, more_w);
    let total_items = labels.len();

    let row_h = ui
        .horizontal(|ui| {
            ui.set_min_height(tokens::CONTROL_H);
            ui.spacing_mut().item_spacing.x = gap;
            for (idx, lbl) in labels.iter().enumerate().take(fit) {
                if let Some(&tab) = subs.get(idx) {
                    if neutral_tab_button(ui, pal, lbl, *active_tab == tab, tab_tooltip(tab, lang))
                        .clicked()
                    {
                        *active_tab = tab;
                    }
                } else if neutral_tab_button(ui, pal, lbl, false, organizer_tip).clicked() {
                    crate::views::repertoire_tree::request_open(ui.ctx());
                    *active_tab = GuiTab::Inspector;
                }
            }
            if fit < total_items {
                let overflow_active = fit < subs.len() && subs[fit..].contains(active_tab);
                let menu_text = if overflow_active {
                    egui::RichText::new(format!(
                        "{more_label} ({})",
                        studio_item_label(*active_tab, lang, sync_len)
                    ))
                    .color(pal.text_primary)
                } else {
                    egui::RichText::new(more_label).color(pal.text_muted)
                };
                ui.menu_button(menu_text, |ui| {
                    for (idx, lbl) in labels.iter().enumerate().take(total_items).skip(fit) {
                        if let Some(&tab) = subs.get(idx) {
                            if ui
                                .selectable_label(*active_tab == tab, lbl)
                                .on_hover_text(tab_tooltip(tab, lang))
                                .clicked()
                            {
                                *active_tab = tab;
                                ui.close_menu();
                            }
                        } else if ui
                            .selectable_label(false, lbl)
                            .on_hover_text(organizer_tip)
                            .clicked()
                        {
                            crate::views::repertoire_tree::request_open(ui.ctx());
                            *active_tab = GuiTab::Inspector;
                            ui.close_menu();
                        }
                    }
                });
            }
        })
        .response
        .rect
        .height();
    ui.add_space(tokens::SPACE_XS);
    ui.separator();
    row_h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_bar_never_wraps_and_overflows_cleanly() {
        let widths = [90.0, 110.0, 60.0, 95.0, 80.0, 90.0, 85.0, 75.0];
        assert_eq!(count_fitting_items(&widths, 1000.0, 4.0, 64.0), 8);
        let narrow = count_fitting_items(&widths, 420.0, 4.0, 64.0);
        assert!(
            narrow > 0 && narrow < 8,
            "expected partial fit, got {narrow}"
        );
        assert_eq!(count_fitting_items(&widths, 40.0, 4.0, 64.0), 0);
    }

    #[test]
    fn studio_bar_stays_single_row_at_all_widths_and_languages() {
        for lang in [ResolvedLang::En, ResolvedLang::Tr] {
            for width in [360.0_f32, 640.0, 900.0, 1280.0] {
                let ctx = egui::Context::default();
                crate::fonts::install(&ctx);
                egui_extras::install_image_loaders(&ctx);
                let pal = Palette::ultra_dark(crate::contracts::AccentPalette::Emerald);
                crate::theme::apply_palette(&ctx, &pal, false, 1.0);
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 400.0),
                    )),
                    ..Default::default()
                };
                let mut row_h = 0.0;
                for _ in 0..2 {
                    let _ = ctx.run(input.clone(), |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let mut tab = GuiTab::Dedupe;
                            row_h = show_studio_bar(ui, &pal, lang, &mut tab, 3);
                        });
                    });
                }
                assert!(
                    row_h <= 40.0,
                    "{lang:?} studio bar at {width} pt wrapped to {row_h} pt"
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
        assert!(workspace_uses_playlist_sidebar(GuiTab::Sync));
        assert!(workspace_uses_playlist_sidebar(GuiTab::Snapshots));
    }

    #[test]
    fn picking_a_playlist_opens_it_from_pages_that_cannot_show_it() {
        for tab in [
            GuiTab::Browse,
            GuiTab::Search,
            GuiTab::QueueLyrics,
            GuiTab::Radio,
            GuiTab::LocalLibrary,
            GuiTab::Watch,
            GuiTab::Download,
            GuiTab::Settings,
            GuiTab::Sync,
        ] {
            assert!(!uses_selected_playlist(tab));
            assert_eq!(tab_after_playlist_pick(tab), GuiTab::Inspector);
        }
        for tab in [GuiTab::Inspector, GuiTab::Dedupe, GuiTab::Sort] {
            assert_eq!(tab_after_playlist_pick(tab), tab);
        }
    }
}

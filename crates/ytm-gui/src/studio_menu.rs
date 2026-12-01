use std::sync::mpsc::Sender;

use eframe::egui;

use crate::gui_config::GuiAppConfig;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::state::{GuiTab, WorkerCmd};
use crate::tab_bar::{Workspace, workspace_of};

/// One navigation row: target workspace, icon, and label (already localized).
struct NavItem {
    ws: Workspace,
    icon: Icon,
    label: String,
}

/// Primary sidebar destinations, grouped Library → Studio → System.
///
/// Collapsed mode renders icons only in a 48 px rail with hover labels; the chevron at the
/// top toggles the mode and persists `gui_config.nav_collapsed`.
pub fn show_primary_sidebar_nav(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    active_tab: &mut GuiTab,
    sync_len: usize,
    collapsed: &mut bool,
    cfg: &GuiAppConfig,
    cmd_tx: &Sender<WorkerCmd>,
) {
    let active_ws = workspace_of(*active_tab);
    let library = vec![
        NavItem {
            ws: Workspace::Radio,
            icon: Icon::Radio,
            label: tr(lang, Key::RadioTitle).to_string(),
        },
        NavItem {
            ws: Workspace::LocalLibrary,
            icon: Icon::Music,
            label: Workspace::LocalLibrary.label().to_string(),
        },
        NavItem {
            ws: Workspace::HomeExplore,
            icon: Icon::Globe,
            label: Workspace::HomeExplore.label().to_string(),
        },
        NavItem {
            ws: Workspace::Watch,
            icon: Icon::Monitor,
            label: tr(lang, Key::WatchTitle).to_string(),
        },
        NavItem {
            ws: Workspace::Download,
            icon: Icon::Download,
            label: tr(lang, Key::DlTitle).to_string(),
        },
    ];
    let studio = vec![
        NavItem {
            ws: Workspace::StudioTools,
            icon: Icon::Sparkles,
            label: Workspace::StudioTools.label().to_string(),
        },
        NavItem {
            ws: Workspace::SafetyHistory,
            icon: Icon::Shield,
            label: if sync_len > 0 {
                format!("{} ({sync_len})", Workspace::SafetyHistory.label())
            } else {
                Workspace::SafetyHistory.label().to_string()
            },
        },
    ];
    let system = vec![NavItem {
        ws: Workspace::SettingsAuth,
        icon: Icon::Settings,
        label: tr(lang, Key::SidebarSettings).to_string(),
    }];
    let groups = [
        (Key::NavLibrary, library),
        (Key::NavStudio, studio),
        (Key::NavSystem, system),
    ];

    // Collapse toggle (chevron) sits above the groups in both modes.
    let toggle_label = if *collapsed {
        tr(lang, Key::NavExpand)
    } else {
        tr(lang, Key::NavCollapse)
    };
    let toggle_icon = if *collapsed {
        Icon::ChevronRight
    } else {
        Icon::ChevronDown
    };
    ui.horizontal(|ui| {
        let resp = ui
            .allocate_response(egui::vec2(22.0, 20.0), egui::Sense::click())
            .on_hover_text(toggle_label);
        ui.scope_builder(egui::UiBuilder::new().max_rect(resp.rect), |ui| {
            ui.centered_and_justified(|ui| {
                paint_icon(ui, toggle_icon, 12.0, ui.visuals().weak_text_color());
            });
        });
        if resp.clicked() {
            *collapsed = !*collapsed;
            let mut next = cfg.clone();
            next.nav_collapsed = *collapsed;
            let _ = cmd_tx.send(WorkerCmd::UpdateGuiConfig(next));
        }
        if !*collapsed {
            ui.label(toggle_label);
        }
    });

    for (group_key, items) in groups {
        if !*collapsed {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(tr(lang, group_key))
                    .small()
                    .strong()
                    .color(ui.visuals().weak_text_color()),
            );
        }
        for item in &items {
            nav_row(ui, item, active_ws == item.ws, *collapsed, active_tab);
        }
    }
    ui.add_space(4.0);
}

fn nav_row(
    ui: &mut egui::Ui,
    item: &NavItem,
    selected: bool,
    collapsed: bool,
    active_tab: &mut GuiTab,
) {
    let tint = if selected {
        ui.visuals().selection.stroke.color
    } else {
        ui.visuals().text_color()
    };
    if collapsed {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 30.0), egui::Sense::click());
        if selected {
            ui.painter()
                .rect_filled(rect, 6.0, ui.visuals().widgets.hovered.bg_fill);
        }
        item.icon.image(14.0, tint).paint_at(
            ui,
            egui::Rect::from_center_size(rect.center(), egui::vec2(14.0, 14.0)),
        );
        if resp.clicked() {
            *active_tab = item.ws.default_tab();
        }
        resp.on_hover_text(&item.label);
        return;
    }

    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::click());
    if selected {
        ui.painter()
            .rect_filled(rect, 6.0, ui.visuals().widgets.hovered.bg_fill);
    }
    item.icon.image(14.0, tint).paint_at(
        ui,
        egui::Rect::from_min_size(
            rect.left_top() + egui::vec2(6.0, 5.0),
            egui::vec2(14.0, 14.0),
        ),
    );
    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &item.label,
        egui::FontId::proportional(13.0),
        tint,
    );
    if resp.clicked() {
        *active_tab = item.ws.default_tab();
    }
    resp.on_hover_text(&item.label);
}

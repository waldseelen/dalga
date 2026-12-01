use eframe::egui::{self, Color32, RichText};

use crate::app::YtmGuiApp;
use crate::dep_check::{DepKind, DepStatus, detect_all_dependencies, managed_bin_dir};
use crate::icons::{Icon, paint_icon};
use crate::state::WorkerCmd;

/// Render the System Check modal window with managed `<data_dir>/bin` auto-installer (Task 30.2).
pub fn show_modal(ctx: &egui::Context, app: &mut YtmGuiApp) {
    if !app.system_check_open {
        return;
    }
    if app.dep_statuses.is_empty() {
        app.dep_statuses = detect_all_dependencies();
    }

    let mut close_now = false;
    let mut recheck = false;
    let mut copy_cmd: Option<String> = None;
    let mut install_req: Option<DepKind> = None;
    let mut install_all = false;
    let busy = app.dep_installing;
    let has_missing_installable = app
        .dep_statuses
        .iter()
        .any(|d| !d.found && supports_in_app_install(d.kind));

    egui::Window::new("System Check — Runtime Dependencies")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .min_width(560.0)
        .show(ctx, |ui| {
            ui.label(
                "Dalga resolves mpv, yt-dlp, and ffmpeg from PATH or its isolated managed folder (zero system PATH edits).",
            );
            if let Some(dir) = managed_bin_dir() {
                ui.small(format!("Managed tools folder: {}", dir.display()));
            }
            ui.add_space(8.0);

            for dep in &app.dep_statuses {
                render_dep_row(ui, dep, busy, &mut copy_cmd, &mut install_req);
                ui.add_space(6.0);
            }

            if let Some(kind) = busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!(
                        "Downloading & verifying {} from official GitHub release...",
                        kind.binary_name()
                    ));
                });
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Recheck").clicked() {
                    recheck = true;
                }
                if has_missing_installable
                    && ui
                        .add_enabled(busy.is_none(), egui::Button::new("Install All Missing"))
                        .clicked()
                {
                    install_all = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Continue").clicked() {
                        close_now = true;
                    }
                });
            });
        });

    if install_all {
        let mut missing: Vec<DepKind> = app
            .dep_statuses
            .iter()
            .filter(|d| !d.found && supports_in_app_install(d.kind))
            .map(|d| d.kind)
            .rev()
            .collect();
        if let Some(first) = missing.pop() {
            app.dep_install_queue = missing;
            app.dep_installing = Some(first);
            let _ = app.cmd_tx.send(WorkerCmd::InstallDependency(first));
        }
    } else if let Some(kind) = install_req {
        app.dep_installing = Some(kind);
        let _ = app.cmd_tx.send(WorkerCmd::InstallDependency(kind));
    }
    if let Some(cmd) = copy_cmd {
        ctx.copy_text(cmd);
        let now = app.now_ms();
        app.status_bus
            .push_info(true, "Install command copied to clipboard.", now);
    }
    if recheck {
        app.dep_statuses = detect_all_dependencies();
    }
    if close_now {
        app.system_check_open = false;
        if !app.gui_config.system_check_done {
            app.gui_config.system_check_done = true;
            let _ = app
                .cmd_tx
                .send(WorkerCmd::UpdateGuiConfig(app.gui_config.clone()));
        }
    }
}

fn supports_in_app_install(kind: DepKind) -> bool {
    cfg!(windows) || kind == DepKind::YtDlp
}

fn render_dep_row(
    ui: &mut egui::Ui,
    dep: &DepStatus,
    busy: Option<DepKind>,
    copy_cmd: &mut Option<String>,
    install_req: &mut Option<DepKind>,
) {
    egui::Frame::NONE
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon, badge, color) = if dep.found {
                    (Icon::Check, "FOUND", Color32::from_rgb(34, 197, 94))
                } else if dep.kind.required() {
                    (Icon::Warn, "MISSING", Color32::from_rgb(239, 68, 68))
                } else {
                    (Icon::Warn, "OPTIONAL", Color32::from_rgb(245, 158, 11))
                };
                paint_icon(ui, icon, 14.0, color);
                ui.strong(dep.kind.display_name());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if supports_in_app_install(dep.kind) {
                        let btn_lbl = if dep.found { "Update" } else { "Auto Install" };
                        if ui
                            .add_enabled(busy.is_none(), egui::Button::new(btn_lbl).small())
                            .clicked()
                        {
                            *install_req = Some(dep.kind);
                        }
                    }
                    ui.label(RichText::new(badge).small().strong().color(color));
                });
            });
            if dep.found {
                let ver = dep.version.as_deref().unwrap_or("unknown");
                let path = dep.path.as_deref().unwrap_or("-");
                ui.small(format!("Version: {ver}  |  Path: {path}"));
            } else {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(dep.install_cmd).small().monospace());
                    if ui.small_button("Copy").clicked() {
                        *copy_cmd = Some(dep.install_cmd.to_string());
                    }
                });
            }
        });
}

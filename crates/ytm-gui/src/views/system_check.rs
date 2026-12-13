use eframe::egui::{self, RichText};

use crate::app::YtmGuiApp;
use crate::dep_check::{DepKind, DepStatus, managed_bin_dir};
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::state::WorkerCmd;
use crate::theme::Palette;

/// Render the System Check modal window with managed `<data_dir>/bin` auto-installer (Task 30.2).
pub fn show_modal(ctx: &egui::Context, app: &mut YtmGuiApp) {
    if !app.system_check_open {
        return;
    }
    if app.dep_statuses.is_empty() && crate::dep_probe::request_probe_once() {
        let _ = app.cmd_tx.send(WorkerCmd::DetectDeps);
    }

    let lang = app.lang();
    let pal = app.theme_state.palette;
    let mut close_now = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let mut recheck = false;
    let mut copy_cmd: Option<String> = None;
    let mut install_req: Option<DepKind> = None;
    let mut install_all = false;
    let busy = app.dep_installing;
    let has_missing_installable = app
        .dep_statuses
        .iter()
        .any(|d| !d.found && supports_in_app_install(d.kind));

    egui::Window::new(tr(lang, Key::SysTitle))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .min_width(560.0)
        .show(ctx, |ui| {
            ui.label(tr(lang, Key::SysIntro));
            if let Some(dir) = managed_bin_dir() {
                ui.small(format!(
                    "{} {}",
                    tr(lang, Key::SysManagedFolder),
                    dir.display()
                ));
            }
            ui.add_space(8.0);

            if app.dep_statuses.is_empty() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr(lang, Key::SysChecking));
                });
            }
            for dep in &app.dep_statuses {
                render_dep_row(ui, dep, (lang, &pal), busy, &mut copy_cmd, &mut install_req);
                ui.add_space(crate::tokens::SPACE_SM);
            }

            if let Some(kind) = busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr(lang, Key::SysDownloading).replace("{}", kind.binary_name()));
                });
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr(lang, Key::SysRecheck)).clicked() {
                    recheck = true;
                }
                if has_missing_installable
                    && ui
                        .add_enabled(
                            busy.is_none(),
                            egui::Button::new(tr(lang, Key::SysInstallAll)),
                        )
                        .clicked()
                {
                    install_all = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr(lang, Key::SysContinue)).clicked() {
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
            .push_info(true, tr(lang, Key::SysCopied), now);
    }
    if recheck {
        let _ = app.cmd_tx.send(WorkerCmd::DetectDeps);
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
    kind != DepKind::Aria2c && (cfg!(windows) || kind == DepKind::YtDlp)
}

fn render_dep_row(
    ui: &mut egui::Ui,
    dep: &DepStatus,
    (lang, pal): (ResolvedLang, &Palette),
    busy: Option<DepKind>,
    copy_cmd: &mut Option<String>,
    install_req: &mut Option<DepKind>,
) {
    egui::Frame::NONE
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(egui::CornerRadius::same(crate::tokens::RADIUS_CONTROL))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon, badge, color) = if dep.found {
                    (Icon::Check, tr(lang, Key::SysFound), pal.status_ok)
                } else if dep.kind.required() {
                    (Icon::Warn, tr(lang, Key::SysMissing), pal.status_err)
                } else {
                    (Icon::Warn, tr(lang, Key::SysOptional), pal.status_warn)
                };
                paint_icon(ui, icon, crate::tokens::ICON_INLINE, color);
                ui.strong(dep.kind.display_name());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if supports_in_app_install(dep.kind) {
                        let btn_lbl = tr(
                            lang,
                            if dep.found {
                                Key::SysUpdate
                            } else {
                                Key::SysAutoInstall
                            },
                        );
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
                let ver = dep.version.as_deref().unwrap_or(tr(lang, Key::SysUnknown));
                let path = dep.path.as_deref().unwrap_or("-");
                ui.small(format!(
                    "{} {ver}  |  {} {path}",
                    tr(lang, Key::SysVersion),
                    tr(lang, Key::SysPath)
                ));
            } else {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(dep.install_cmd).small().monospace());
                    if ui.small_button(tr(lang, Key::SysCopy)).clicked() {
                        *copy_cmd = Some(dep.install_cmd.to_string());
                    }
                });
            }
        });
}

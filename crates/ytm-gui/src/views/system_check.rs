//! Calm System Check modal with managed `<data_dir>/bin` auto-installer (clamped for 560×480).

use eframe::egui::{self, CornerRadius, RichText, Stroke};

use crate::app::YtmGuiApp;
use crate::dep_check::{DepKind, DepStatus, DepUpdate};
use crate::dep_paths::managed_bin_dir;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::{Icon, paint_icon};
use crate::state::WorkerCmd;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_frame::{loading_state, title_font};

/// Render the System Check modal window.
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
    let max_w = (ctx.screen_rect().width() - 32.0).clamp(260.0, 560.0);

    egui::Window::new(tr(lang, Key::SysTitle))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(pal.bg_floating)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .corner_radius(CornerRadius::same(tokens::RADIUS_OVERLAY))
                .inner_margin(egui::Margin::symmetric(
                    tokens::SPACE_XL as i8,
                    tokens::SPACE_XL as i8,
                )),
        )
        .show(ctx, |ui| {
            ui.set_width(max_w);
            ui.spacing_mut().item_spacing.y = tokens::SPACE_MD;
            ui.add(
                egui::Label::new(
                    RichText::new(tr(lang, Key::SysTitle))
                        .font(title_font(tokens::FONT_SECTION, ui))
                        .color(pal.text_primary),
                )
                .wrap(),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(tr(lang, Key::SysIntro))
                        .small()
                        .color(pal.text_muted),
                )
                .wrap(),
            );
            if let Some(dir) = managed_bin_dir() {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "{} {}",
                            tr(lang, Key::SysManagedFolder),
                            dir.display()
                        ))
                        .small()
                        .color(pal.text_subtle),
                    )
                    .wrap(),
                );
            }

            if app.dep_statuses.is_empty() {
                loading_state(ui, &pal, tr(lang, Key::SysChecking));
            }
            egui::ScrollArea::vertical()
                .id_salt("sys_check_deps_scroll")
                .max_height((ctx.screen_rect().height() - 210.0).max(120.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = tokens::SPACE_SM;
                    for dep in &app.dep_statuses {
                        render_dep_row(
                            ui,
                            dep,
                            (lang, &pal),
                            busy,
                            &mut copy_cmd,
                            &mut install_req,
                        );
                    }
                });

            if let Some(kind) = busy {
                loading_state(
                    ui,
                    &pal,
                    &tr(lang, Key::SysDownloading).replace("{}", kind.binary_name()),
                );
            }

            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                if buttons::secondary(ui, &pal, None, tr(lang, Key::SysRecheck), true).clicked() {
                    recheck = true;
                }
                if has_missing_installable
                    && buttons::secondary(
                        ui,
                        &pal,
                        None,
                        tr(lang, Key::SysInstallAll),
                        busy.is_none(),
                    )
                    .clicked()
                {
                    install_all = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if buttons::primary(ui, &pal, None, tr(lang, Key::SysContinue), true).clicked()
                    {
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
        .fill(pal.bg_elevated)
        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
        .corner_radius(CornerRadius::same(tokens::RADIUS_CONTROL))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let (icon, badge, color) = if dep.found {
                    (Icon::Check, tr(lang, Key::SysFound), pal.status_ok)
                } else if dep.kind.required() {
                    (Icon::Warn, tr(lang, Key::SysMissing), pal.status_err)
                } else {
                    (Icon::Warn, tr(lang, Key::SysOptional), pal.status_warn)
                };
                paint_icon(ui, icon, tokens::ICON_INLINE, color);
                ui.label(RichText::new(dep.kind.display_name(lang)).color(pal.text_primary));
                ui.label(RichText::new(badge).small().color(color));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if supports_in_app_install(dep.kind) && !dep.from_system {
                        let btn_lbl = tr(
                            lang,
                            if dep.found {
                                Key::SysUpdate
                            } else {
                                Key::SysAutoInstall
                            },
                        );
                        if buttons::quiet(ui, pal, None, btn_lbl, busy.is_none()).clicked() {
                            *install_req = Some(dep.kind);
                        }
                    }
                });
            });
            if dep.found {
                let (update, update_color) = match &dep.update {
                    DepUpdate::Checking => (txt(lang, "Güncelleme aranıyor…", "Checking for updates…").to_owned(), pal.text_muted),
                    DepUpdate::Unavailable => (txt(lang, "Güncelleme durumu bilinmiyor", "Update status unavailable").to_owned(), pal.text_muted),
                    DepUpdate::Current => (txt(lang, "Güncel", "Up to date").to_owned(), pal.status_ok),
                    DepUpdate::Available(version) => (format!("{} {version}", txt(lang, "Yeni kararlı sürüm", "New stable version")), pal.status_warn),
                };
                ui.label(RichText::new(update).small().color(update_color));
                let ver = dep.version.as_deref().unwrap_or(tr(lang, Key::SysUnknown));
                let path = dep.path.as_deref().unwrap_or("-");
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "{} {ver}  |  {} {path}",
                            tr(lang, Key::SysVersion),
                            tr(lang, Key::SysPath)
                        ))
                        .small()
                        .color(pal.text_subtle),
                    )
                    .wrap(),
                );
                if dep.from_system {
                    ui.add(
                        egui::Label::new(
                            RichText::new(txt(
                                lang,
                                "Sistemdeki kopya kullanılıyor. Nereden kurduysan oradan güncelle.",
                                "Using the copy on your system PATH. Update it where you installed it.",
                            ))
                            .small()
                            .color(pal.text_subtle),
                        )
                        .wrap(),
                    );
                }
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::Label::new(RichText::new(dep.install_cmd).small().monospace()).wrap(),
                    );
                    if buttons::quiet(ui, pal, None, tr(lang, Key::SysCopy), true).clicked() {
                        *copy_cmd = Some(dep.install_cmd.to_string());
                    }
                });
            }
        });
}

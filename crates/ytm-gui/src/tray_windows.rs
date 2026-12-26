use std::sync::{Mutex, Once, mpsc};

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::tray::{TrayBackend, TrayCommand, TraySnapshot, build_tray_rgba, menu_labels};

struct TrayDispatchTarget {
    generation: u64,
    cmd_tx: mpsc::Sender<TrayCommand>,
    egui_ctx: egui::Context,
}

/// Indirection layer for `tray-icon` and `muda`'s process-global `OnceCell` handlers.
///
/// Both crates ignore subsequent calls to `set_event_handler`, so re-enabling the tray in
/// Settings swaps the target inside this router instead of registering a second handler.
struct TrayEventRouter {
    next_gen: Mutex<u64>,
    active: Mutex<Option<TrayDispatchTarget>>,
    installed: Once,
}

impl TrayEventRouter {
    const fn new() -> Self {
        Self {
            next_gen: Mutex::new(0),
            active: Mutex::new(None),
            installed: Once::new(),
        }
    }

    fn bind(&self, cmd_tx: mpsc::Sender<TrayCommand>, egui_ctx: egui::Context) -> u64 {
        let mut next = self.next_gen.lock().unwrap_or_else(|e| e.into_inner());
        *next = next.saturating_add(1);
        let generation = *next;
        drop(next);
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        *active = Some(TrayDispatchTarget {
            generation,
            cmd_tx,
            egui_ctx,
        });
        generation
    }

    fn unbind(&self, generation: u64) {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if active.as_ref().is_some_and(|t| t.generation == generation) {
            *active = None;
        }
    }

    fn send(&self, cmd: TrayCommand) -> Option<egui::Context> {
        let active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        let target = active.as_ref()?;
        let _ = target.cmd_tx.send(cmd);
        Some(target.egui_ctx.clone())
    }

    fn install_once(&'static self) {
        self.installed.call_once(|| {
            TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
                let activated = matches!(
                    ev,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    }
                );
                if activated && let Some(ctx) = self.send(TrayCommand::ToggleWindow) {
                    if !crate::win_reveal::is_main_window_visible() {
                        crate::win_reveal::force_show_and_focus_main_window("tray_click");
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    }
                    ctx.request_repaint();
                }
            }));

            MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
                let Some(cmd) = map_menu_id(&ev.id) else {
                    return;
                };
                let Some(ctx) = self.send(cmd) else {
                    return;
                };
                match cmd {
                    TrayCommand::ToggleWindow => {
                        if !crate::win_reveal::is_main_window_visible() {
                            crate::win_reveal::force_show_and_focus_main_window("tray_show");
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        }
                        ctx.request_repaint();
                    }
                    TrayCommand::Quit => {
                        tracing::info!("Quit Dalga triggered from system tray");
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        ctx.request_repaint();
                        // Watchdog guarantees clean termination even if winit is dormant while hidden.
                        // mpv.exe is bound to WinJobObject (JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE).
                        let _ = std::thread::Builder::new()
                            .name("dalga-tray-quit-watchdog".into())
                            .spawn(|| {
                                std::thread::sleep(std::time::Duration::from_millis(350));
                                std::process::exit(0);
                            });
                    }
                    _ => {
                        crate::win_hidden_pump::wake(&ctx);
                    }
                }
            }));
        });
    }
}

static ROUTER: TrayEventRouter = TrayEventRouter::new();

/// Windows native Win32 system tray implementation via `tray-icon` + `muda`.
pub struct WindowsTray {
    tray_icon: TrayIcon,
    cmd_rx: mpsc::Receiver<TrayCommand>,
    router_gen: u64,
    show_hide_item: MenuItem,
    play_pause_item: MenuItem,
    prev_item: MenuItem,
    next_item: MenuItem,
    mini_item: MenuItem,
    quit_item: MenuItem,
    last_dark: Option<bool>,
    last_tooltip: Option<String>,
}

impl WindowsTray {
    pub fn spawn(egui_ctx: egui::Context) -> Option<Self> {
        let labels = menu_labels(&TraySnapshot::default());
        let show_hide_item =
            MenuItem::with_id("dalga_tray_show_hide", labels.show_hide, true, None);
        let play_pause_item =
            MenuItem::with_id("dalga_tray_play_pause", labels.play_pause, true, None);
        let prev_item = MenuItem::with_id("dalga_tray_prev", labels.prev, true, None);
        let next_item = MenuItem::with_id("dalga_tray_next", labels.next, true, None);
        let mini_item = MenuItem::with_id("dalga_tray_mini", labels.mini_player, true, None);
        let quit_item = MenuItem::with_id("dalga_tray_quit", labels.quit, true, None);

        let menu = Menu::new();
        let sep1 = PredefinedMenuItem::separator();
        let sep2 = PredefinedMenuItem::separator();
        let _ = menu.append_items(&[
            &show_hide_item,
            &sep1,
            &play_pause_item,
            &prev_item,
            &next_item,
            &mini_item,
            &sep2,
            &quit_item,
        ]);

        let icon = build_win_icon(true)?;
        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(crate::brand::TRAY_TITLE)
            .with_icon(icon)
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        let (cmd_tx, cmd_rx) = mpsc::channel::<TrayCommand>();
        let router_gen = ROUTER.bind(cmd_tx, egui_ctx);
        ROUTER.install_once();

        Some(Self {
            tray_icon,
            cmd_rx,
            router_gen,
            show_hide_item,
            play_pause_item,
            prev_item,
            next_item,
            mini_item,
            quit_item,
            last_dark: Some(true),
            last_tooltip: None,
        })
    }
}

impl Drop for WindowsTray {
    fn drop(&mut self) {
        ROUTER.unbind(self.router_gen);
    }
}

fn map_menu_id(id: &MenuId) -> Option<TrayCommand> {
    match id.0.as_str() {
        "dalga_tray_show_hide" => Some(TrayCommand::ToggleWindow),
        "dalga_tray_play_pause" => Some(TrayCommand::PlayPause),
        "dalga_tray_prev" => Some(TrayCommand::Previous),
        "dalga_tray_next" => Some(TrayCommand::Next),
        "dalga_tray_mini" => Some(TrayCommand::ToggleMiniPlayer),
        "dalga_tray_quit" => Some(TrayCommand::Quit),
        _ => None,
    }
}

fn build_win_icon(dark_theme: bool) -> Option<Icon> {
    let (rgba, w, h) = build_tray_rgba(dark_theme);
    Icon::from_rgba(rgba, w, h).ok()
}

impl TrayBackend for WindowsTray {
    fn is_active(&self) -> bool {
        true
    }

    fn poll_events(&self) -> Vec<TrayCommand> {
        let mut out = Vec::new();
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            out.push(cmd);
        }
        out
    }

    fn sync_state(&mut self, snap: &TraySnapshot) {
        let labels = menu_labels(snap);
        self.show_hide_item.set_text(labels.show_hide);
        self.play_pause_item.set_text(labels.play_pause);
        self.prev_item.set_text(labels.prev);
        self.next_item.set_text(labels.next);
        self.mini_item.set_text(labels.mini_player);
        self.quit_item.set_text(labels.quit);

        if self.last_dark != Some(snap.dark_theme) {
            self.last_dark = Some(snap.dark_theme);
            if let Some(icon) = build_win_icon(snap.dark_theme) {
                let _ = self.tray_icon.set_icon(Some(icon));
            }
        }
        let tip = snap
            .track_label
            .clone()
            .unwrap_or_else(|| crate::brand::TRAY_TITLE.to_string());
        if self.last_tooltip.as_deref() != Some(&tip) {
            self.last_tooltip = Some(tip.clone());
            let _ = self.tray_icon.set_tooltip(Some(tip));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebinding_router_delivers_events_to_new_tray_and_old_unbind_does_not_clear_it() {
        let router = TrayEventRouter::new();
        let (tx1, rx1) = mpsc::channel();
        let (tx2, rx2) = mpsc::channel();
        let ctx = egui::Context::default();

        let g1 = router.bind(tx1, ctx.clone());
        assert!(router.send(TrayCommand::PlayPause).is_some());
        assert_eq!(rx1.try_recv().ok(), Some(TrayCommand::PlayPause));

        // Simulate re-enabling tray while old backend is replaced then dropped.
        let g2 = router.bind(tx2, ctx);
        router.unbind(g1);
        assert!(router.send(TrayCommand::Next).is_some());
        assert_eq!(rx1.try_recv().ok(), None);
        assert_eq!(rx2.try_recv().ok(), Some(TrayCommand::Next));

        // Disabling active tray clears target.
        router.unbind(g2);
        assert!(router.send(TrayCommand::Quit).is_none());
    }
}

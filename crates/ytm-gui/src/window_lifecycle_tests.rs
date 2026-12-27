use super::*;

#[test]
fn close_request_reducer_respects_window_close_action() {
    use WindowCloseAction::*;
    // Quit always quits
    assert_eq!(
        resolve_close_request(true, true, Quit, false),
        CloseAction::Quit
    );
    assert_eq!(
        resolve_close_request(true, false, Quit, false),
        CloseAction::Quit
    );

    // HideToTray with active tray hides to tray
    assert_eq!(
        resolve_close_request(true, true, HideToTray, false),
        CloseAction::HideToTray
    );
    // HideToTray without a working tray falls back to minimize (never quits, never hides)
    assert_eq!(
        resolve_close_request(true, false, HideToTray, false),
        CloseAction::None
    );

    // Minimize never closes
    assert_eq!(
        resolve_close_request(true, true, Minimize, false),
        CloseAction::None
    );
    assert_eq!(
        resolve_close_request(true, false, Minimize, false),
        CloseAction::None
    );

    // HideWindow hides only while a tray can restore it; otherwise minimize
    assert_eq!(
        resolve_close_request(true, true, HideWindow, false),
        CloseAction::HideToTray
    );
    assert_eq!(
        resolve_close_request(true, false, HideWindow, false),
        CloseAction::None
    );

    // Explicit quit always quits
    assert_eq!(
        resolve_close_request(true, true, HideToTray, true),
        CloseAction::Quit
    );
    assert_eq!(
        resolve_close_request(true, true, Minimize, true),
        CloseAction::Quit
    );

    // No close requested
    assert_eq!(
        resolve_close_request(false, true, HideToTray, false),
        CloseAction::None
    );
}

#[test]
fn idle_frames_never_change_the_window_for_any_close_preference() {
    use WindowCloseAction::*;
    for pref in [Quit, HideToTray, Minimize, HideWindow] {
        for tray_active in [true, false] {
            let action = resolve_close_request(false, tray_active, pref, false);
            assert_eq!(
                close_effect(false, action, pref),
                CloseEffect::None,
                "pref={pref:?} tray={tray_active} must not touch the window without a close request"
            );
        }
    }
}

#[test]
fn close_requests_map_to_hide_minimize_or_quit() {
    use WindowCloseAction::*;
    let eff = |pref, tray| close_effect(true, resolve_close_request(true, tray, pref, false), pref);
    assert_eq!(eff(HideToTray, true), CloseEffect::HideWindow);
    assert_eq!(eff(HideToTray, false), CloseEffect::Minimize);
    assert_eq!(eff(HideWindow, false), CloseEffect::Minimize);
    assert_eq!(eff(HideWindow, true), CloseEffect::HideWindow);
    assert!(hide_fell_back_to_minimize(HideToTray, false));
    assert!(hide_fell_back_to_minimize(HideWindow, false));
    assert!(!hide_fell_back_to_minimize(HideWindow, true));
    assert!(!hide_fell_back_to_minimize(Minimize, false));
    assert!(!hide_fell_back_to_minimize(Quit, false));
    assert_eq!(eff(Minimize, true), CloseEffect::Minimize);
    assert_eq!(eff(Quit, true), CloseEffect::AllowClose);
    assert_eq!(
        close_effect(
            true,
            resolve_close_request(true, true, Minimize, true),
            Minimize
        ),
        CloseEffect::AllowClose
    );
}

/// Every (preference x tray x explicit quit x close request) combination: a close request
/// always has a visible outcome, never a silent drop, and an idle frame never touches the window.
#[test]
fn close_matrix_always_yields_a_visible_outcome() {
    use WindowCloseAction::*;
    for pref in [Quit, HideToTray, Minimize, HideWindow] {
        for tray_active in [true, false] {
            for explicit_quit in [true, false] {
                let idle = close_effect(
                    false,
                    resolve_close_request(false, tray_active, pref, explicit_quit),
                    pref,
                );
                assert_eq!(idle, CloseEffect::None, "idle {pref:?}");

                let effect = close_effect(
                    true,
                    resolve_close_request(true, tray_active, pref, explicit_quit),
                    pref,
                );
                let ctx = format!("pref={pref:?} tray={tray_active} quit={explicit_quit}");
                assert_ne!(effect, CloseEffect::None, "X was swallowed: {ctx}");
                let may_quit = pref == Quit || explicit_quit;
                assert_eq!(effect == CloseEffect::AllowClose, may_quit, "{ctx}");
                // Hiding needs a tray that can bring the window back.
                if effect == CloseEffect::HideWindow {
                    assert!(tray_active, "ghost window without a tray: {ctx}");
                }
                if !may_quit && !tray_active {
                    assert_eq!(effect, CloseEffect::Minimize, "{ctx}");
                }
            }
        }
    }
}

#[test]
fn set_main_window_visible_from_mini_player_targets_root_viewport() {
    let handle = std::thread::spawn(|| {
        let (cmd_tx, _) = std::sync::mpsc::channel();
        let (_, evt_rx) = std::sync::mpsc::channel();
        let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None);
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        let mini_vp = egui::ViewportId::from_hash_of("dalga_mini_player_test");
        let builder = egui::ViewportBuilder::default().with_title("Mini");

        egui::Context::set_immediate_viewport_renderer(|ctx, mut vp| {
            let mut child_input = egui::RawInput {
                viewport_id: vp.ids.this,
                ..Default::default()
            };
            child_input
                .viewports
                .insert(vp.ids.this, Default::default());
            let _ = ctx.run(child_input, |child_ctx| {
                (vp.viewport_ui_cb)(child_ctx);
            });
        });

        let out = ctx.run(egui::RawInput::default(), |main_ctx| {
            main_ctx.show_viewport_immediate(mini_vp, builder.clone(), |_mini_ctx, class| {
                assert!(matches!(class, egui::ViewportClass::Immediate));
                set_main_window_visible(main_ctx, &mut app, true);
            });
        });

        let root_cmds = &out
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .expect("root viewport output")
            .commands;
        let mini_cmds = out
            .viewport_output
            .get(&mini_vp)
            .map(|v| v.commands.as_slice())
            .unwrap_or(&[]);

        assert!(
            root_cmds
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::Visible(true))),
            "expected Visible(true) on ROOT, got root={root_cmds:?} mini={mini_cmds:?}"
        );
        assert!(
            root_cmds
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::Minimized(false))),
            "expected Minimized(false) on ROOT, got root={root_cmds:?} mini={mini_cmds:?}"
        );
        assert!(
            root_cmds
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::Focus)),
            "expected Focus on ROOT, got root={root_cmds:?} mini={mini_cmds:?}"
        );
        assert!(
            !mini_cmds.iter().any(|c| matches!(
                c,
                egui::ViewportCommand::Visible(_)
                    | egui::ViewportCommand::Minimized(_)
                    | egui::ViewportCommand::Focus
            )),
            "mini player must not receive main-window commands: mini={mini_cmds:?}"
        );
    });
    handle.join().expect("viewport test thread panicked");
}

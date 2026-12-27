use super::*;

#[test]
fn range_select_marks_forward_and_backward_spans() {
    let visible = vec![10, 20, 30, 40, 50];
    let mut sel = HashSet::new();
    apply_range_select(&visible, 40, 20, &mut sel);
    assert_eq!(sel, HashSet::from([20, 30, 40]));
}

#[test]
fn global_input_decodes_ctrl_o_and_ctrl_shift_o_shortcuts() {
    let raw_o = egui::RawInput {
        modifiers: egui::Modifiers::CTRL,
        events: vec![egui::Event::Key {
            key: egui::Key::O,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        }],
        ..Default::default()
    };
    let mut state_o = egui::InputState::default();
    state_o = state_o.begin_pass(raw_o, false, 1.0, &Default::default());
    let decoded_o = decode_global_input(&state_o, false);
    assert!(decoded_o.open_ytm);
    assert!(!decoded_o.open_ytm_at_time);

    let raw_shift_o = egui::RawInput {
        modifiers: egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
        events: vec![egui::Event::Key {
            key: egui::Key::O,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
        }],
        ..Default::default()
    };
    let mut state_so = egui::InputState::default();
    state_so = state_so.begin_pass(raw_shift_o, false, 1.0, &Default::default());
    let decoded_so = decode_global_input(&state_so, false);
    assert!(decoded_so.open_ytm_at_time);
    assert!(!decoded_so.open_ytm);
}

#[test]
fn global_input_decodes_slash_search_and_ctrl_m_mini_player() {
    let raw_slash = egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::Slash,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let state_slash =
        egui::InputState::default().begin_pass(raw_slash.clone(), false, 1.0, &Default::default());
    assert!(decode_global_input(&state_slash, false).focus_search);
    assert!(!decode_global_input(&state_slash, true).focus_search);

    let raw_ctrl_m = egui::RawInput {
        modifiers: egui::Modifiers::CTRL,
        events: vec![egui::Event::Key {
            key: egui::Key::M,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        }],
        ..Default::default()
    };
    let state_m =
        egui::InputState::default().begin_pass(raw_ctrl_m, false, 1.0, &Default::default());
    assert!(decode_global_input(&state_m, false).toggle_mini_player);
}

#[test]
fn ctrl_enter_sync_shortcut_ignored_while_typing_or_repeating() {
    let raw_ctrl_enter = |repeat: bool| egui::RawInput {
        modifiers: egui::Modifiers::CTRL,
        events: vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: egui::Modifiers::CTRL,
        }],
        ..Default::default()
    };
    let state_idle = egui::InputState::default().begin_pass(
        raw_ctrl_enter(false),
        false,
        1.0,
        &Default::default(),
    );
    assert!(decode_global_input(&state_idle, false).trigger_sync);
    // Holding Enter into the next pass marks it as auto-repeat in egui.
    let state_repeat = state_idle.begin_pass(raw_ctrl_enter(true), false, 1.0, &Default::default());
    assert!(
        !decode_global_input(&state_repeat, false).trigger_sync,
        "repeated Ctrl+Enter must be ignored so one hold cannot skip review"
    );
    let state_typing = egui::InputState::default().begin_pass(
        raw_ctrl_enter(false),
        false,
        1.0,
        &Default::default(),
    );
    assert!(
        !decode_global_input(&state_typing, true).trigger_sync,
        "Ctrl+Enter must be ignored while typing in a text field"
    );
}

use super::*;

#[test]
fn priority_ordering_preempts_lower_messages() {
    let mut bus = StatusBus::new();
    bus.push_greeting("Good morning", 1000);
    assert_eq!(bus.current(1000).unwrap().text, "Good morning");

    bus.push_hint("Press Ctrl+K", 1100);
    assert_eq!(bus.current(1100).unwrap().text, "Press Ctrl+K");

    bus.push_info(true, "Saved", 1200);
    assert_eq!(bus.current(1200).unwrap().text, "Saved");

    let err_id = bus.push_info(false, "Network failed", 1300);
    assert_eq!(bus.current(1300).unwrap().text, "Network failed");

    // Error is sticky even far in the future until dismissed.
    assert_eq!(bus.current(999_999).unwrap().id, err_id);
    bus.dismiss(err_id);
    assert!(bus.current(999_999).is_none());
}

#[test]
fn only_expiring_messages_schedule_a_wake_up() {
    let ms = std::time::Duration::from_millis;
    let mut bus = StatusBus::new();
    bus.push_info(false, "Network failed", 1_000);
    assert_eq!(bus.next_expiry_in(1_000), None);
    bus.push_hint("hint", 1_000);
    bus.push_info(true, "Saved", 2_000);
    assert_eq!(bus.next_expiry_in(3_000), Some(ms(4_000)));
    // The hint ends at 9 s, the unread error stops holding the ribbon at 11 s.
    assert_eq!(bus.next_expiry_in(7_500), Some(ms(1_500)));
    assert_eq!(bus.next_expiry_in(9_000), Some(ms(2_000)));
    assert_eq!(bus.next_expiry_in(11_000), None);
}

#[test]
fn repeats_are_counted_once_and_an_old_error_lets_newer_results_show() {
    let mut bus = StatusBus::new();
    for at in [1_000, 2_000, 3_000] {
        bus.push_info(false, "Network failed", at);
    }
    assert_eq!((bus.active_count(), bus.history().len()), (1, 1));
    assert_eq!(bus.current(3_000).unwrap().repeats, 2);

    bus.push_info(true, "Saved", 20_000);
    assert_eq!(bus.current(20_000).unwrap().text, "Saved");
    assert_eq!(bus.current(26_000).unwrap().text, "Network failed");
}

#[test]
fn message_text_is_one_bounded_line_without_secrets() {
    let mut bus = StatusBus::new();
    let body = format!(
        "HTTP 400 Cookie: SAPISID=abc123secret\n{}",
        "x".repeat(9_000)
    );
    bus.push_info(false, body, 0);
    let shown = &bus.current(0).unwrap().text;
    assert!(!shown.contains("abc123secret"), "{shown}");
    assert!(!shown.contains('\n'));
    bus.push_info(false, "y".repeat(9_000), 1);
    assert!(bus.current(1).unwrap().text.chars().count() <= MAX_TEXT_CHARS + 1);
}

#[test]
fn history_ring_evicts_oldest_beyond_50() {
    let mut bus = StatusBus::new();
    for i in 0..65 {
        bus.push_info(true, format!("msg-{i}"), i * 100);
    }
    assert_eq!(bus.history().len(), HISTORY_CAP);
    assert_eq!(bus.history().front().unwrap().text, "msg-15");
    assert_eq!(bus.history().back().unwrap().text, "msg-64");
}

#[test]
fn clear_category_removes_only_matching_errors() {
    let mut bus = StatusBus::new();
    bus.push_info(false, "Stream playback failed in mpv", 1000);
    bus.push_info(false, "Auth cookies expired", 1100);
    assert_eq!(bus.active_count(), 2);

    bus.clear_category(StatusCategory::Playback);
    assert_eq!(bus.active_count(), 1);
    assert_eq!(bus.current(2000).unwrap().category, StatusCategory::Auth);

    bus.clear_category(StatusCategory::Auth);
    assert!(bus.current(2000).is_none());
}

#[test]
fn a_later_success_clears_an_explicitly_categorized_connect_error() {
    let mut bus = StatusBus::default();
    bus.push_info_in(
        StatusCategory::Auth,
        false,
        "Could not open the browser.",
        1000,
    );
    bus.clear_category(StatusCategory::Auth);
    assert!(bus.current(1001).is_none());
}

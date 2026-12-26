use super::*;

fn over(video_id: &str, rank: Rank) -> Mark {
    Mark {
        video_id: video_id.into(),
        rank,
    }
}

const MS: fn(u64) -> Duration = Duration::from_millis;

#[test]
fn moving_across_a_list_starts_nothing_and_resting_asks_once() {
    let mut tracker = Tracker::default();
    let t0 = Instant::now();
    for row in 0..20u64 {
        let mark = over(&format!("v{row}"), Rank::Hover);
        assert_eq!(
            tracker.step(Some(&mark), t0 + MS(row * 100)),
            Step::Wait(DWELL)
        );
    }
    let last = over("v19", Rank::Hover);
    assert_eq!(
        tracker.step(Some(&last), t0 + MS(2_150)),
        Step::Resolve(Urgency::Dwell)
    );
    assert_eq!(tracker.step(Some(&last), t0 + MS(5_000)), Step::Nothing);
}

#[test]
fn slow_reading_starts_at_most_one_resolve_a_second() {
    let mut tracker = Tracker::default();
    let t0 = Instant::now();
    let mut started = 0;
    // 400 ms on each row for eight seconds, a frame every 50 ms.
    for tick in 0..160u64 {
        let mark = over(&format!("v{}", tick / 8), Rank::Hover);
        if matches!(
            tracker.step(Some(&mark), t0 + MS(tick * 50)),
            Step::Resolve(_)
        ) {
            started += 1;
        }
    }
    assert!((1..=8).contains(&started), "{started}");
}

#[test]
fn a_click_asks_at_once() {
    let mut tracker = Tracker::default();
    let t0 = Instant::now();
    let hover = over("a", Rank::Hover);
    tracker.step(Some(&hover), t0);
    assert_eq!(
        tracker.step(Some(&over("a", Rank::Click)), t0 + MS(10)),
        Step::Resolve(Urgency::Click)
    );
    assert_eq!(tracker.step(Some(&hover), t0 + MS(20)), Step::Nothing);
}

#[test]
fn the_pointer_wins_over_keyboard_focus_and_a_click_over_both() {
    let ctx = egui::Context::default();
    mark_focused(&ctx, "focused");
    put(&ctx, "clicked", Rank::Click);
    put(&ctx, "hovered", Rank::Hover);
    assert_eq!(take_mark(&ctx).expect("mark").video_id, "clicked");
    assert!(take_mark(&ctx).is_none(), "a mark lives for one frame");
    mark_focused(&ctx, "focused");
    put(&ctx, "hovered", Rank::Hover);
    mark_focused(&ctx, "focused");
    assert_eq!(take_mark(&ctx).expect("mark").video_id, "hovered");
}

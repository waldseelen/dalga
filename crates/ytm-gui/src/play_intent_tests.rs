use eframe::egui::pos2;

use super::{
    ClickIntent, StatusLabel, click_intent, is_current_file, is_current_group, is_repeat_click,
    status_label,
};
use crate::i18n::Key;
use crate::media_source::{MediaSource, PlayableItem};
use crate::player::PlayerState;

fn all_states() -> [PlayerState; 8] {
    let id = || "v".to_string();
    [
        PlayerState::Loading {
            video_id: id(),
            title: "t".into(),
        },
        PlayerState::Playing { video_id: id() },
        PlayerState::Buffering { video_id: id() },
        PlayerState::Paused { video_id: id() },
        PlayerState::Retrying {
            video_id: id(),
            attempt: 1,
        },
        PlayerState::Stopped,
        PlayerState::Offline,
        PlayerState::Error("x".into()),
    ]
}

#[test]
fn row_click_is_a_no_op_only_on_the_live_current_item() {
    use ClickIntent::{NoOp, Play};
    let expected = [NoOp, NoOp, NoOp, NoOp, NoOp, Play, Play, Play];
    for (state, want) in all_states().iter().zip(expected) {
        assert_eq!(click_intent(true, state), want, "current {state:?}");
        assert_eq!(click_intent(false, state), Play, "other {state:?}");
    }
}

#[test]
fn player_state_maps_to_one_status_label() {
    use StatusLabel::{Buffering, Connecting, Live, None, Offline, Retrying};
    let expected = [
        Connecting, Live, Buffering, None, Retrying, None, Offline, None,
    ];
    for (state, want) in all_states().iter().zip(expected) {
        assert_eq!(status_label(state), want, "{state:?}");
    }
    assert_eq!(Connecting.key(), Some(Key::PlayerConnecting));
    assert_eq!(Buffering.key(), Some(Key::PlayerBuffering));
    assert_eq!(Live.key(), Option::None);
    assert_eq!(None.key(), Option::None);
}

#[test]
fn a_group_is_current_only_when_the_queue_is_that_group() {
    let item = |p: &str| PlayableItem::from_local_path(std::path::Path::new(p));
    let current = item("a.mp3").source;
    let album = [item("a.mp3"), item("b.mp3")];
    let songs = [item("a.mp3"), item("b.mp3"), item("c.mp3")];

    assert!(is_current_file(Some(&current), "a.mp3"));
    assert!(!is_current_file(Some(&current), "b.mp3"));
    assert!(!is_current_file(
        Some(&MediaSource::YouTube {
            video_id: "a.mp3".into()
        }),
        "a.mp3"
    ));
    assert!(is_current_group(
        Some(&current),
        &["a.mp3", "b.mp3"],
        &album
    ));
    assert!(!is_current_group(
        Some(&current),
        &["a.mp3", "b.mp3"],
        &songs
    ));
    assert!(!is_current_group(Some(&current), &["b.mp3"], &album));
    assert!(!is_current_group(None, &["a.mp3", "b.mp3"], &album));
}

#[test]
fn a_double_click_counts_once_but_a_quick_click_elsewhere_still_counts() {
    let at = Some(pos2(10.0, 10.0));
    assert!(is_repeat_click(at, Some(pos2(12.0, 11.0)), true));
    assert!(!is_repeat_click(at, Some(pos2(10.0, 56.0)), true));
    assert!(!is_repeat_click(at, at, false));
    assert!(!is_repeat_click(None, at, true));
}

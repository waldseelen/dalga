use super::*;

#[test]
fn playing_to_retrying_to_offline_progression() {
    let mut state = RetryState::default();
    assert_eq!(state, RetryState::Playing);

    assert_eq!(
        state.on_error(),
        RetryDecision::Retry {
            attempt: 1,
            delay: Duration::from_secs(2)
        }
    );
    assert_eq!(state, RetryState::Retrying { attempt: 1 });

    assert_eq!(
        state.on_error(),
        RetryDecision::Retry {
            attempt: 2,
            delay: Duration::from_secs(5)
        }
    );
    assert_eq!(state, RetryState::Retrying { attempt: 2 });

    assert_eq!(state.on_error(), RetryDecision::Offline);
    assert_eq!(state, RetryState::Offline);
}

#[test]
fn offline_is_terminal_until_reset() {
    let mut state = RetryState::Offline;
    assert_eq!(state.on_error(), RetryDecision::Offline);
    assert_eq!(state, RetryState::Offline);
    state.reset();
    assert_eq!(state, RetryState::Playing);
}

#[test]
fn successful_playback_resets_retry_budget() {
    let mut state = RetryState::Retrying { attempt: 2 };
    state.reset();
    assert_eq!(
        state.on_error(),
        RetryDecision::Retry {
            attempt: 1,
            delay: Duration::from_secs(2)
        }
    );
}

#[test]
fn spawn_gate_backs_off_500_1500_3000_then_cools_down_and_success_resets() {
    let t0 = Instant::now();
    let mut gate = SpawnGate::default();
    assert!(gate.check(t0).is_ok());

    gate.failed(t0);
    assert!(gate.check(t0 + Duration::from_millis(499)).is_err());
    assert!(gate.check(t0 + Duration::from_millis(500)).is_ok());

    gate.failed(t0);
    assert_eq!(gate.check(t0), Err(Duration::from_millis(1500)));
    gate.failed(t0);
    assert_eq!(gate.check(t0), Err(Duration::from_millis(3000)));
    // Fourth consecutive failure: long cool-down, then the schedule starts over.
    gate.failed(t0);
    assert_eq!(gate.check(t0), Err(SpawnGate::COOLDOWN));
    gate.failed(t0);
    assert_eq!(gate.check(t0), Err(Duration::from_millis(500)));

    gate.succeeded();
    assert!(gate.check(t0).is_ok());
    gate.failed(t0);
    assert_eq!(gate.check(t0), Err(Duration::from_millis(500)));
}

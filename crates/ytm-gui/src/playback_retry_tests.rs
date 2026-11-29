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

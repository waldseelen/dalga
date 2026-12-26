//! Radio playback goes through a worker-side stream host check before mpv is started.

use crate::app::YtmGuiApp;
use crate::media_source::{MediaSource, PlayableItem};
use crate::state::WorkerCmd;

/// Start `item`. Radio items show as loading and wait for [`on_vetted`]; everything else starts
/// immediately.
pub(crate) fn begin_playback(item: &PlayableItem, app: &mut YtmGuiApp) {
    let MediaSource::Radio { url, .. } = &item.source else {
        app.pending_radio = None;
        app.player.play_item(item);
        return;
    };
    app.player.mark_loading(item);
    // The previous item must not play on under the new station's name, or after it is blocked.
    app.player.silence();
    app.radio_vet_seq = app.radio_vet_seq.wrapping_add(1);
    let token = app.radio_vet_seq;
    app.pending_radio = Some((token, item.clone()));
    let _ = app.cmd_tx.send(WorkerCmd::VetRadioStream {
        token,
        url: url.clone(),
        allow_lan: app.gui_config.allow_lan_streams,
    });
}

/// What to do with a worker verdict.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Stale answer, or the user stopped/replaced the station meanwhile.
    Ignore,
    Play,
    Block(String),
}

/// Pure decision: `pending_token` is the token we are waiting on, `still_loading` says the player
/// still targets that station.
pub(crate) fn decide(
    pending_token: Option<u64>,
    token: u64,
    still_loading: bool,
    result: Result<(), String>,
) -> Verdict {
    if pending_token != Some(token) || !still_loading {
        return Verdict::Ignore;
    }
    match result {
        Ok(()) => Verdict::Play,
        Err(message) => Verdict::Block(format!("Radio stream blocked: {message}")),
    }
}

/// Apply the worker's verdict. Stale tokens (the user picked something else or pressed stop in the
/// meantime) are ignored, so a late answer never starts a station nobody asked for.
pub(crate) fn on_vetted(app: &mut YtmGuiApp, token: u64, result: Result<(), String>) {
    let pending_token = app.pending_radio.as_ref().map(|(t, _)| *t);
    let Some((_, item)) = app.pending_radio.take_if(|(t, _)| *t == token) else {
        return;
    };
    let loading = app.player.is_loading_source(&item.source);
    match decide(pending_token, token, loading, result) {
        Verdict::Ignore => {}
        Verdict::Play => app.player.dispatch_play(&item),
        Verdict::Block(shown) => {
            app.player.fail_loading(shown.clone());
            let now = app.now_ms();
            app.status_bus.push_info(false, shown, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Verdict, decide};

    #[test]
    fn only_the_awaited_token_while_still_loading_can_start_playback() {
        assert_eq!(decide(Some(3), 3, true, Ok(())), Verdict::Play);
        assert_eq!(decide(Some(4), 3, true, Ok(())), Verdict::Ignore);
        assert_eq!(decide(None, 3, true, Ok(())), Verdict::Ignore);
        assert_eq!(decide(Some(3), 3, false, Ok(())), Verdict::Ignore);
    }

    #[test]
    fn a_rejected_host_blocks_and_names_the_reason() {
        let v = decide(Some(7), 7, true, Err("host resolves to 10.0.0.7".into()));
        assert_eq!(
            v,
            Verdict::Block("Radio stream blocked: host resolves to 10.0.0.7".into())
        );
        assert_eq!(decide(Some(7), 6, true, Err("x".into())), Verdict::Ignore);
    }
}

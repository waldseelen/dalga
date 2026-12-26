use std::time::Duration;

use ytm_core::SessionStatus;

use super::*;

fn status(authenticated: bool) -> SessionStatus {
    SessionStatus {
        authenticated,
        account_name: None,
        channel_handle: None,
        auth_user: "0".into(),
        brand_page_id: None,
    }
}

#[tokio::test]
async fn new_generation_aborts_the_previous_task_so_its_result_is_never_delivered() {
    let slot = BootstrapSlot::default();
    let (tx, rx) = std::sync::mpsc::channel::<&'static str>();

    let old_gen = slot.begin();
    let old_tx = tx.clone();
    slot.register(tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let _ = old_tx.send("stale SessionLoaded(Err(expired))");
    }));

    // Fresh credentials were imported: a new bootstrap supersedes the old one.
    let new_gen = slot.begin();
    assert!(!slot.is_current(old_gen));
    assert!(slot.is_current(new_gen));
    let new_tx = tx.clone();
    slot.register(tokio::spawn(async move {
        let _ = new_tx.send("fresh SessionLoaded(Ok)");
    }));

    tokio::time::sleep(Duration::from_millis(400)).await;
    drop(tx);
    let delivered: Vec<_> = rx.try_iter().collect();
    assert_eq!(delivered, vec!["fresh SessionLoaded(Ok)"]);
}

#[tokio::test]
async fn abort_cancels_the_in_flight_task_on_shutdown() {
    let slot = BootstrapSlot::default();
    let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = Arc::clone(&flag);
    slot.begin();
    slot.register(tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(150)).await;
        seen.store(true, Ordering::SeqCst);
    }));
    slot.abort();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!flag.load(Ordering::SeqCst), "aborted task must not finish");
}

#[tokio::test]
async fn unauthenticated_session_drops_the_library_request_instead_of_awaiting_it() {
    let completed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = Arc::clone(&completed);
    let raced = race_session(
        async { Ok(status(false)) },
        async move {
            tokio::time::sleep(Duration::from_secs(30)).await;
            seen.store(true, Ordering::SeqCst);
        },
        |_| panic!("a signed-out session is never announced"),
    )
    .await;
    assert!(matches!(raced, Raced::Unauthenticated(Ok(_))));
    assert!(!completed.load(Ordering::SeqCst));
}

#[tokio::test]
async fn authenticated_session_waits_for_the_library() {
    let raced = race_session(
        async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            Ok(status(true))
        },
        async { 7u8 },
        |_| {},
    )
    .await;
    assert!(matches!(raced, Raced::Done(Ok(_), 7)));
}

#[tokio::test]
async fn a_good_session_is_announced_while_the_library_is_still_loading() {
    let announced = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (set, seen) = (Arc::clone(&announced), Arc::clone(&announced));
    let raced = race_session(
        async { Ok(status(true)) },
        async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            seen.load(Ordering::SeqCst)
        },
        move |_| set.store(true, Ordering::SeqCst),
    )
    .await;
    assert!(matches!(raced, Raced::Done(Ok(_), true)));
}

use super::*;

#[test]
fn due_in_names_the_next_debounce_deadline_then_goes_quiet() {
    let ms = std::time::Duration::from_millis;
    let mut ctrl = SearchController::default();
    assert_eq!(ctrl.due_in(0), None);
    ctrl.on_query_change("daft", 1_000);
    assert_eq!(ctrl.due_in(1_040), Some(ms(60)));
    assert!(ctrl.poll_due(1_100).fetch_suggestions.is_some());
    assert_eq!(ctrl.due_in(1_100), Some(ms(150)));
    assert!(ctrl.poll_due(1_250).fetch_live.is_some());
    assert_eq!(ctrl.due_in(1_250), None);
}

#[test]
fn debounce_coalesces_keystrokes_and_ignores_stale_responses() {
    let mut ctrl = SearchController::default();

    ctrl.on_query_change("d", 100);
    assert_eq!(ctrl.poll_due(150), SearchDueActions::default());

    // Rapid next keystroke resets the debounce timer.
    ctrl.on_query_change("daft", 160);
    assert_eq!(ctrl.poll_due(240), SearchDueActions::default());

    // At +100ms (260ms) suggestions fire, live search does not yet.
    let due1 = ctrl.poll_due(260);
    let (sug_id_1, sug_q) = due1.fetch_suggestions.expect("suggestions due at 100ms");
    assert_eq!(sug_q, "daft");
    assert!(due1.fetch_live.is_none());

    // User keeps typing -> invalidates old suggestion request ID.
    ctrl.on_query_change("daft punk", 300);
    assert!(!ctrl.apply_suggestions(sug_id_1, vec!["stale".to_string()], 310));
    assert!(ctrl.suggestions.is_empty());

    // At +250ms (550ms) both new suggestions and live results are due.
    let due2 = ctrl.poll_due(550);
    let (sug_id_2, q2) = due2.fetch_suggestions.expect("suggestions 2");
    let (live_id_2, lq2) = due2.fetch_live.expect("live 2");
    assert_eq!(q2, "daft punk");
    assert_eq!(lq2, "daft punk");

    assert!(ctrl.apply_suggestions(sug_id_2, vec!["daft punk".to_string()], 580));
    assert_eq!(ctrl.suggestions, vec!["daft punk"]);
    assert_eq!(ctrl.last_suggestion_latency_ms, Some(30));

    assert!(!ctrl.apply_live_results(
        sug_id_1,
        SearchPage {
            tracks: Vec::new(),
            cards: Vec::new(),
            continuation: None,
        },
    ));
    assert!(ctrl.live_page.is_none());

    assert!(ctrl.apply_live_results(
        live_id_2,
        SearchPage {
            tracks: Vec::new(),
            cards: Vec::new(),
            continuation: None,
        },
    ));
    assert!(ctrl.live_page.is_some());
}

#[test]
fn recent_queries_lru_deduplicates_and_caps() {
    let mut ctrl = SearchController::default();
    for i in 0..15 {
        ctrl.record_recent(&format!("query-{i}"));
    }
    assert_eq!(ctrl.recent_queries.len(), MAX_RECENT_SEARCHES);
    assert_eq!(ctrl.recent_queries.front().unwrap(), "query-14");

    ctrl.record_recent("QUERY-5");
    assert_eq!(ctrl.recent_queries.front().unwrap(), "QUERY-5");
    assert_eq!(ctrl.recent_queries.len(), MAX_RECENT_SEARCHES);
}

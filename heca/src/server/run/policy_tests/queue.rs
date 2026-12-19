use super::*;

/// **The queue answers at once when it is full, and refuses an id that is still open.**
#[test]
fn a_full_queue_and_a_duplicate_open_id_are_turned_away() {
    let log = declare(true, false);
    let mut server = server(&config("[settings.services]\nrequest_queue_capacity = 2"));
    let key = key_of(&server, 0);
    // `demo.later` stays open: its answer has not come.
    submit(
        &mut server,
        &log,
        [
            request(key, "a", "demo.later"),
            request(key, "a", "demo.later"),
            request(key, "b", "demo.later"),
            request(key, "c", "demo.later"),
        ],
    );
    let results: Vec<_> = log
        .submitted
        .borrow()
        .iter()
        .map(|result| result.clone().map(|r| r.request_id().to_owned()))
        .collect();
    assert_eq!(
        results,
        [
            Ok("a".into()),
            Err(SubmitError::DuplicateId),
            Ok("b".into()),
            Err(SubmitError::QueueFull)
        ]
    );

    // Once they end, the room and the ids are free again.
    log.inbox().send(Msg::Settle).unwrap();
    pump(&mut server);
    assert_eq!(log.done().len(), 2);
    submit(
        &mut server,
        &log,
        [request(key, "a", "demo.add"), request(key, "c", "demo.add")],
    );
    assert!(
        log.submitted.borrow()[4].is_ok() && log.submitted.borrow()[5].is_ok(),
        "a finished id is forgotten"
    );
}

/// **A line that is empty or longer than a frame is refused at once.**
#[test]
fn an_empty_or_oversized_line_is_refused_at_once() {
    let log = declare(true, false);
    let mut server = server(&config("[settings.connection]\nmax_frame_bytes = 4096"));
    let key = key_of(&server, 0);
    let long = format!("demo.add {}", "x".repeat(5000));
    submit(
        &mut server,
        &log,
        [request(key, "r1", "  "), request(key, "r2", &long)],
    );
    assert!(matches!(
        log.submitted.borrow()[0],
        Err(SubmitError::Refused(_))
    ));
    assert!(
        matches!(&log.submitted.borrow()[1], Err(SubmitError::Refused(reason)) if reason.contains("limit"))
    );
    assert!(log.ran().is_empty());
}

/// **A deferred answer ends the request it belongs to, correlated by what `submit` returned.**
#[test]
fn a_deferred_result_arrives_with_the_request_it_belongs_to() {
    let log = declare(true, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    submit(&mut server, &log, [request(key, "r1", "demo.chain_later")]);
    assert!(
        log.done().is_empty(),
        "accepted, not over: a ticket is owed"
    );
    log.inbox().send(Msg::Settle).unwrap();
    pump(&mut server);
    let sent = log.submitted.borrow()[0].clone().unwrap();
    assert_eq!(
        log.done.borrow().as_slice(),
        [(sent, RequestOutcome::Done(Some("settled".into())))]
    );
    pump(&mut server);
    assert_eq!(log.done().len(), 1, "told once");
}

/// **At shutdown a request that never started is refused and one that started is unknown — and
/// neither is run again by the next server.**
#[test]
fn shutdown_ends_open_requests_and_nothing_runs_again() {
    let log = declare(true, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    submit(&mut server, &log, [request(key, "started", "demo.later")]);
    // Taken by the service while it stops, and never given a turn to run.
    log.inbox()
        .send(Msg::Submit(request(key, "waiting", "demo.add")))
        .unwrap();
    server.shutdown();
    assert_eq!(
        log.done(),
        [
            ("started".into(), RequestOutcome::Unknown),
            ("waiting".into(), refused("server stopped, not executed"))
        ]
    );
    assert!(
        log.ran().is_empty(),
        "the one that never started did not run"
    );
    server.shutdown();
    assert_eq!(log.done().len(), 2, "each told once");

    let again = declare(true, false);
    let mut restarted = super::super::service_tests::server(&config(""));
    pump(&mut restarted);
    assert!(
        again.done().is_empty() && again.ran().is_empty(),
        "a new server starts with nothing to redo"
    );
}

use super::*;

/// **The requester is carried to every follow-up, and a follow-up is asked about as a follow-up.**
#[test]
fn the_requester_reaches_a_chains_follow_ups_and_a_chain_never_escalates() {
    let log = declare(true, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    submit(&mut server, &log, [request(key, "r1", "demo.chain")]);
    let who = |action: &str, parent: Option<&str>| Asked {
        requester: "demo.relay/alice".into(),
        action: action.into(),
        parent: parent.map(str::to_owned),
        session: Some(key),
    };
    assert_eq!(
        log.asked(),
        [who("demo.chain", None), who("demo.add", Some("demo.chain"))]
    );
    assert_eq!(
        log.ran(),
        ["add in 1 for Some(\"alice\")"],
        "the action saw who it was run for"
    );
    assert_eq!(
        log.done(),
        [("r1".into(), RequestOutcome::Done(Some("added".into())))]
    );

    // The same chain from a script is the user's, all the way down; nothing turns it into a sender.
    log.asked.borrow_mut().clear();
    assert_eq!(server.rpc("demo.chain"), "ok");
    let local = |action: &str, parent: Option<&str>| Asked {
        requester: "local".into(),
        ..who(action, parent)
    };
    assert_eq!(
        log.asked(),
        [
            local("demo.chain", None),
            local("demo.add", Some("demo.chain"))
        ]
    );

    // A policy that refuses the follow-up for this sender stops the chain there: the first step
    // had already run, so the request has failed, not been refused.
    log.inbox().send(Msg::Deny("demo.add")).unwrap();
    submit(&mut server, &log, [request(key, "r2", "demo.chain")]);
    assert_eq!(
        log.done()[1],
        (
            "r2".into(),
            RequestOutcome::Failed("demo.add is not allowed".into())
        )
    );
}

/// **A refusal part way through a chain is a failure, and what ran before stays done.**
#[test]
fn a_refusal_mid_chain_fails_the_request_and_undoes_nothing() {
    let log = declare(true, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    submit(
        &mut server,
        &log,
        [request(key, "r1", "demo.chain_then_refuse")],
    );
    assert_eq!(
        log.done(),
        [("r1".into(), RequestOutcome::Failed("not now".into()))]
    );
    assert_eq!(log.ran().len(), 1, "the first follow-up ran");
}

/// **A rule that changed before a queued request ran applies to it.**
#[test]
fn a_revocation_applies_to_a_request_already_queued() {
    let log = declare(true, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    // One turn takes the submit and then the revocation, so the request is judged after it.
    log.inbox()
        .send(Msg::Submit(request(key, "r1", "demo.add")))
        .unwrap();
    log.inbox().send(Msg::Deny("demo.add")).unwrap();
    pump(&mut server);
    assert_eq!(log.submitted.borrow().len(), 1);
    assert!(log.submitted.borrow()[0].is_ok(), "it was taken");
    assert_eq!(
        log.done(),
        [("r1".into(), refused("demo.add is not allowed"))]
    );
    assert!(log.ran().is_empty());
}

/// **A request runs in the session it names — never in another, never in a made-up one.**
#[test]
fn the_session_is_explicit_and_never_substituted() {
    let log = declare(true, false);
    let mut server = two_sessions("");
    let (first, second) = (key_of(&server, 0), key_of(&server, 1));
    submit(
        &mut server,
        &log,
        [
            request(first, "r1", "demo.add"),
            request(second, "r2", "demo.add"),
        ],
    );
    assert_eq!(
        log.ran(),
        [
            "add in 1 for Some(\"alice\")",
            "add in 2 for Some(\"alice\")"
        ],
        "the most recent session is 2"
    );

    submit(
        &mut server,
        &log,
        [request(SessionKey::generate(), "r3", "demo.add")],
    );
    assert_eq!(log.submitted.borrow()[2], Err(SubmitError::UnknownSession));
    assert_eq!(log.ran().len(), 2, "and it ran nowhere");

    // A session deleted before its request arrives is no longer known: it is not moved elsewhere.
    log.inbox()
        .send(Msg::Submit(request(first, "r4", "demo.add")))
        .unwrap();
    let name = server.sessions[0].info().name;
    server
        .execute_session(SessionCommand::Delete { name })
        .unwrap();
    submit(&mut server, &log, []);
    assert!(
        log.submitted.borrow()[3].is_err(),
        "the key is no longer known"
    );
    assert_eq!(log.ran().len(), 2);
}

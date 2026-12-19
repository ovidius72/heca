use super::*;

/// **One rule for every way in.** A window, a script (service action and built-in) and a helper's
/// request are all refused by the same policy with the same reason, and nothing runs; a script
/// is told `error: …` and a window is shown a notification.
#[test]
fn the_same_policy_judges_a_window_a_script_and_a_helper() {
    let log = declare(true, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    let window = attached(&mut server);
    drain(&window);

    split(&window, 1);
    pump(&mut server);
    assert!(
        reply_changes(&window).is_some_and(|changes| changes > 0),
        "allowed, it splits"
    );
    assert_eq!(server.rpc("split_horizontal"), "ok");

    for action in ["demo.add", "split_horizontal"] {
        log.inbox().send(Msg::Deny(action)).unwrap();
    }
    pump(&mut server);
    log.ran.borrow_mut().clear();

    assert_eq!(
        rpc(&mut server, "demo.add").try_recv().unwrap(),
        "error: not permitted: demo.add is not allowed",
        "a script, service action"
    );
    assert_eq!(
        server.rpc("split_horizontal"),
        "error: not permitted: split_horizontal is not allowed",
        "a script, built-in"
    );

    window
        .send(ClientMsg::Invoke {
            intent: crate::chrome::Intent::new("demo.add"),
        })
        .unwrap();
    pump(&mut server);
    assert!(
        notified(&window, "demo.add was refused", "demo.add is not allowed"),
        "a window, service action"
    );
    split(&window, 2);
    pump(&mut server);
    let messages = drain(&window);
    assert!(messages.iter().any(|message| matches!(message, ServerMsg::Reply { request_id: 2, changes } if changes.is_empty())),
        "the window's request is answered with nothing changed");
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, ServerMsg::Notifications(views)
        if views.iter().map(|n| &n.view).any(|view| view.title.contains("split_horizontal was refused")))),
        "a window, built-in"
    );

    // A plain extension action from a window is judged before it hands its follow-ups back.
    log.inbox().send(Msg::Deny("demo.chain")).unwrap();
    pump(&mut server);
    window
        .send(ClientMsg::Invoke {
            intent: crate::chrome::Intent::new("demo.chain"),
        })
        .unwrap();
    pump(&mut server);
    let messages = drain(&window);
    assert!(
        !messages
            .iter()
            .any(|message| matches!(message, ServerMsg::Dispatch { .. })),
        "its follow-ups are not handed back"
    );
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, ServerMsg::Notifications(views)
        if views.iter().map(|n| &n.view).any(|view| view.title.contains("demo.chain was refused")))),
        "a window, plain extension action"
    );

    submit(
        &mut server,
        &log,
        [
            request(key, "r1", "demo.add"),
            request(key, "r2", "split_horizontal"),
        ],
    );
    assert_eq!(
        log.done(),
        [
            ("r1".into(), refused("demo.add is not allowed")),
            ("r2".into(), refused("split_horizontal is not allowed"))
        ],
        "a helper"
    );
    assert!(log.ran().is_empty(), "nothing ran");
}

/// **With no policy declared, the user's requests go through and a service's are refused.** A
/// service with no policy of its own is refused even when another declares one.
#[test]
fn without_a_policy_local_passes_and_external_is_refused() {
    let log = declare(false, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    assert_eq!(rpc(&mut server, "demo.add").try_recv().unwrap(), "added");
    assert_eq!(server.rpc("split_horizontal"), "ok");
    submit(&mut server, &log, [request(key, "r1", "demo.add")]);
    assert!(
        matches!(&log.submitted.borrow()[0], Err(SubmitError::Refused(reason)) if reason.contains("no action policy"))
    );
    assert_eq!(log.ran().len(), 1, "only the script's ran");

    let log = declare(false, true);
    let mut server = super::super::service_tests::server(&config(""));
    let key = key_of(&server, 0);
    submit(&mut server, &log, [request(key, "r1", "demo.add")]);
    assert!(
        matches!(&log.submitted.borrow()[0], Err(SubmitError::Refused(_))),
        "another service's policy does not stand in for its own"
    );
    assert_eq!(
        rpc(&mut server, "demo.add").try_recv().unwrap(),
        "added",
        "and the user's request is judged by it, and allowed"
    );
}

const NO_CONFIRMATION: &str =
    "'demo.wipe' asks for a confirmation, which a request handed in by a service cannot give";

/// **An action that declares a confirmation is never run for a sender — even when the user turned
/// that confirmation off for themselves** — and the same holds for a chain's follow-up. The user's
/// own call is judged by their settings as before.
#[test]
fn a_declared_confirmation_is_refused_for_a_sender_whatever_the_users_settings() {
    let log = declare(true, false);
    let off = config("[confirm]\n\"demo.wipe\" = false\nterminate_session = false");
    let mut server = server(&off);
    let key = key_of(&server, 0);
    submit(
        &mut server,
        &log,
        [
            request(key, "direct", "demo.wipe"),
            request(key, "chained", "demo.chain_wipe"),
            request(key, "built-in", "terminate_session session=nobody"),
        ],
    );
    assert_eq!(
        log.done(),
        [
            ("direct".into(), refused(NO_CONFIRMATION)),
            (
                "chained".into(),
                RequestOutcome::Failed(NO_CONFIRMATION.into())
            ),
            (
                "built-in".into(),
                refused(
                    "'terminate_session' asks for a confirmation, which a request handed in by a service cannot give"
                )
            ),
        ],
        "refused with the prompt off; a follow-up fails the chain that had started"
    );
    assert!(log.ran().is_empty());

    assert_eq!(
        rpc(&mut server, "demo.wipe").try_recv().unwrap(),
        "wiped",
        "the user, with that prompt off, runs it"
    );
    assert_eq!(
        server.rpc("demo.chain_wipe"),
        "ok",
        "and so does their chain"
    );
    assert_eq!(log.ran(), ["wipe", "wipe"]);

    // With the prompt on, the user is refused as before, and so is the sender.
    let log = declare(true, false);
    let mut server = super::super::service_tests::server(&config(""));
    let key = key_of(&server, 0);
    assert_eq!(
        rpc(&mut server, "demo.wipe").try_recv().unwrap(),
        "error: action 'demo.wipe' is not allowed right now"
    );
    submit(&mut server, &log, [request(key, "r1", "demo.wipe")]);
    assert_eq!(log.done(), [("r1".into(), refused(NO_CONFIRMATION))]);
    assert!(log.ran().is_empty());
}

/// **A read is judged like anything else**, for the user and for a sender: the policy is asked about
/// listing sessions, and its refusal stops it.
#[test]
fn a_read_action_is_judged_for_the_user_and_for_a_sender() {
    let log = declare(true, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    assert!(
        server.rpc("list_sessions").starts_with('['),
        "allowed, the user reads the list"
    );
    submit(&mut server, &log, [request(key, "r1", "list_sessions")]);
    assert_eq!(
        log.done()[0].0,
        "r1",
        "a sender is asked about too, and a session list is not one it can run"
    );
    assert!(
        matches!(&log.done()[0].1, RequestOutcome::Refused(reason) if reason.contains("no runnable owner"))
    );
    let asked: Vec<_> = log
        .asked()
        .into_iter()
        .map(|asked| (asked.requester, asked.action))
        .collect();
    assert_eq!(
        asked,
        [
            ("local".into(), "list_sessions".into()),
            ("demo.relay/alice".into(), "list_sessions".into())
        ]
    );

    log.inbox().send(Msg::Deny("list_sessions")).unwrap();
    pump(&mut server);
    assert_eq!(
        server.rpc("list_sessions"),
        "error: not permitted: list_sessions is not allowed"
    );
    submit(&mut server, &log, [request(key, "r2", "list_sessions")]);
    assert_eq!(
        log.done()[1],
        ("r2".into(), refused("list_sessions is not allowed")),
        "the policy's word, not the catalog's"
    );
}

/// **A query is not an action**: it answers from the catalog and no policy would see it, so it
/// cannot be handed in.
#[test]
fn a_query_cannot_be_handed_in() {
    let log = declare(true, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    submit(
        &mut server,
        &log,
        [
            request(key, "a", "list-actions"),
            request(key, "b", "  Describe-Action demo.add"),
        ],
    );
    assert!(log.submitted.borrow().iter().all(|result| matches!(result, Err(SubmitError::Refused(reason)) if reason.contains("not an action"))));
    assert!(log.done().is_empty() && log.asked().is_empty() && log.ran().is_empty());
}

/// **A request handed in never reaches a window.** A script's line for an action only a window can
/// run is sent to the attached window; the same line handed in by a service is not run and not sent.
#[test]
fn a_request_handed_in_is_never_forwarded_to_a_window() {
    let log = declare(true, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    let window = attached(&mut server);
    drain(&window);

    let _ = rpc(&mut server, "focus_left");
    assert!(
        drain(&window)
            .iter()
            .any(|message| matches!(message, ServerMsg::Rpc { .. })),
        "the script's line goes to the window"
    );

    submit(&mut server, &log, [request(key, "r1", "focus_left")]);
    assert!(
        matches!(&log.done()[0], (id, RequestOutcome::Refused(reason)) if id == "r1" && reason.contains("no runnable owner"))
    );
    assert!(
        !drain(&window)
            .iter()
            .any(|message| matches!(message, ServerMsg::Rpc { .. })),
        "nothing was sent to the window"
    );
}

/// **What belongs to no session is asked about with no session**, and everything else with its own.
#[test]
fn a_global_action_is_asked_with_no_session() {
    let log = declare(true, false);
    let mut server = server(&config(""));
    let key = key_of(&server, 0);
    assert!(server.rpc("list_sessions").starts_with('['));
    assert_eq!(server.rpc("split_horizontal"), "ok");
    let asked = log.asked();
    assert_eq!(
        (asked[0].action.as_str(), asked[0].session),
        ("list_sessions", None)
    );
    assert_eq!(
        (asked[1].action.as_str(), asked[1].session),
        ("split_horizontal", Some(key))
    );
    assert_eq!(asked[0].requester, "local");
}

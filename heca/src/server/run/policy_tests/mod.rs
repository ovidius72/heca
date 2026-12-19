//! Action policies and the requests a service hands in for others, through a real server loop: one
//! rule for a window, a script, a helper and a chain's follow-ups; a queue that answers at once,
//! keeps what is open and ends every request exactly once.

use super::service_tests::{attached, config, drain, register_actions, rpc, server};
use super::*;
use crate::entry::service::{
    ActionResult, ExternalRequest, Permit, ProjectCx, Projection, RequestOutcome, RequestRef,
    Requester, Sender, Service, ServiceCx, ServiceInbox, ServiceResult, ServiceTicket, SessionKey,
    SubmitError,
};
use crate::server::identity::{ServerIdentity, ServerKind};
use crate::server::wire::ClientLink;
use heca_core::layout::LayoutOptions;
use std::cell::RefCell;

/// What one policy question was about.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    requester: String,
    action: String,
    parent: Option<String>,
    session: Option<SessionKey>,
}

#[derive(Debug)]
enum Msg {
    Submit(ExternalRequest),
    Deny(&'static str),
    Settle,
}

/// Everything a test wants to look at after the service did it.
#[derive(Clone, Default)]
struct Log {
    asked: Rc<RefCell<Vec<Asked>>>,
    denied: Rc<RefCell<Vec<&'static str>>>,
    submitted: Rc<RefCell<Vec<Result<RequestRef, SubmitError>>>>,
    done: Rc<RefCell<Vec<(RequestRef, RequestOutcome)>>>,
    /// `"<action> in <session number> for <sender>"`, for each action that ran.
    ran: Rc<RefCell<Vec<String>>>,
    inboxes: Rc<RefCell<Vec<ServiceInbox<Msg>>>>,
}

impl Log {
    fn inbox(&self) -> ServiceInbox<Msg> {
        self.inboxes.borrow().last().cloned().expect("started")
    }

    fn ran(&self) -> Vec<String> {
        self.ran.borrow().clone()
    }

    fn done(&self) -> Vec<(String, RequestOutcome)> {
        self.done
            .borrow()
            .iter()
            .map(|(request, outcome)| (request.request_id().to_owned(), outcome.clone()))
            .collect()
    }

    fn asked(&self) -> Vec<Asked> {
        self.asked.borrow().clone()
    }
}

struct Relay {
    log: Log,
    tickets: Vec<ServiceTicket>,
}

impl Service for Relay {
    type Message = Msg;
    type Snapshot = u8;
    type Delta = u8;
    const SCHEMA_VERSION: u32 = 1;

    fn receive(&mut self, cx: &mut ServiceCx<'_, Msg>, message: Msg) -> ServiceResult<()> {
        match message {
            Msg::Submit(request) => {
                let result = cx.submit(request);
                self.log.submitted.borrow_mut().push(result);
            }
            Msg::Deny(action) => self.log.denied.borrow_mut().push(action),
            Msg::Settle => {
                for ticket in self.tickets.drain(..) {
                    cx.complete(ticket, Ok(Some("settled".into())))
                }
            }
        }
        Ok(())
    }

    fn project(&self, _: &ProjectCx<'_>) -> Option<Projection<u8, u8>> {
        None
    }

    fn request_done(
        &mut self,
        _: &mut ServiceCx<'_, Msg>,
        request: &RequestRef,
        outcome: RequestOutcome,
    ) {
        self.log.done.borrow_mut().push((request.clone(), outcome));
    }
}

fn who(requester: Requester<'_>) -> String {
    match requester {
        Requester::Local { window: None } => "local".into(),
        Requester::Local {
            window: Some(window),
        } => format!("window {window}"),
        Requester::External { service, sender } => format!("{service}/{sender}"),
    }
}

/// `demo.relay`, which declares a policy when asked, and the actions the tests run. A second
/// service, `demo.judge`, declares a policy that allows everything, when asked.
fn declare(policy: bool, judge: bool) -> Log {
    crate::entry::service::reset();
    let log = Log::default();
    let demo = crate::entry::extension("demo");
    let started = log.clone();
    let relay = demo.service("relay", move |cx| {
        started.inboxes.borrow_mut().push(cx.inbox());
        Ok(Relay {
            log: started.clone(),
            tickets: Vec::new(),
        })
    });
    if policy {
        let log = log.clone();
        relay.action_policy(move |_, _, request| {
            log.asked.borrow_mut().push(Asked {
                requester: who(request.requester()),
                action: request.action().to_owned(),
                parent: request.parent().map(str::to_owned),
                session: request.session(),
            });
            if log.denied.borrow().contains(&request.action()) {
                Permit::Deny(format!("{} is not allowed", request.action()))
            } else {
                Permit::Allow
            }
        });
    }
    if judge {
        let other = demo.service("judge", |_| {
            Ok(Relay {
                log: Log::default(),
                tickets: Vec::new(),
            })
        });
        other.action_policy(|_, _, _| Permit::Allow);
    }
    let ran = log.ran.clone();
    relay.action(demo.action("add"), move |_, cx, _| {
        ran.borrow_mut().push(format!(
            "add in {} for {:?}",
            cx.session(),
            cx.sender().map(Sender::as_str)
        ));
        ActionResult::Done(Some("added".into()))
    });
    relay.action(demo.action("later"), |relay, cx, _| {
        let ticket = cx.later();
        relay.tickets.push(ticket);
        ActionResult::Later(ticket)
    });
    let ran = log.ran.clone();
    relay.action(demo.action("wipe").destructive(), move |_, _, _| {
        ran.borrow_mut().push("wipe".into());
        ActionResult::Done(Some("wiped".into()))
    });
    relay.action(demo.action("refuse"), |_, _, _| {
        ActionResult::Refused("not now".into())
    });
    demo.action("chain").run(|cx, _| {
        cx.dispatch("demo.add", crate::chrome::PropMap::new());
        heca_grid_ui::event::Handled::Yes
    });
    demo.action("chain_then_refuse").run(|cx, _| {
        cx.dispatch("demo.add", crate::chrome::PropMap::new());
        cx.dispatch("demo.refuse", crate::chrome::PropMap::new());
        heca_grid_ui::event::Handled::Yes
    });
    demo.action("chain_kill").run(|cx, _| {
        cx.dispatch("kill_server", crate::chrome::PropMap::new());
        heca_grid_ui::event::Handled::Yes
    });
    demo.action("chain_wipe").run(|cx, _| {
        cx.dispatch("demo.wipe", crate::chrome::PropMap::new());
        heca_grid_ui::event::Handled::Yes
    });
    demo.action("chain_later").run(|cx, _| {
        cx.dispatch("demo.later", crate::chrome::PropMap::new());
        heca_grid_ui::event::Handled::Yes
    });
    log
}

fn key_of(server: &ServerLoop, index: usize) -> SessionKey {
    server.sessions[index].service_ref().key
}

fn request(session: SessionKey, id: &str, line: &str) -> ExternalRequest {
    ExternalRequest {
        sender: Sender::new("alice"),
        session,
        request_id: id.into(),
        line: line.into(),
    }
}

fn pump(server: &mut ServerLoop) {
    server.pump(Instant::now());
}

/// Hand `requests` in through the service's own inbox and let the server take its turn once.
fn submit(server: &mut ServerLoop, log: &Log, requests: impl IntoIterator<Item = ExternalRequest>) {
    for request in requests {
        log.inbox().send(Msg::Submit(request)).unwrap();
    }
    pump(server);
}

fn refused(reason: &str) -> RequestOutcome {
    RequestOutcome::Refused(reason.into())
}

fn two_sessions(settings: &str) -> ServerLoop {
    let mut server = ServerLoop::from_config(
        &config(settings),
        ServerIdentity::for_tests(ServerKind::Background),
        ServerWaker::new(|| {}),
    )
    .unwrap()
    .with_session(
        ServerState::for_tests(Default::default()),
        Session::new(SessionId(1), LayoutOptions::default()),
    )
    .with_session(
        ServerState::for_tests(Default::default()),
        Session::new(SessionId(2), LayoutOptions::default()),
    );
    register_actions(&mut server);
    server
}

fn notified(window: &impl crate::server::wire::ClientLink, title: &str, reason: &str) -> bool {
    drain(window).iter().any(|message| matches!(message, ServerMsg::Notifications(views)
        if views.iter().map(|n| &n.view).any(|view| view.title.contains(title) && format!("{view:?}").contains(reason))))
}

fn split(window: &impl crate::server::wire::ClientLink, id: u64) {
    window
        .send(ClientMsg::Act {
            action: crate::input::WmAction::SplitHorizontal,
            asker: super::tests::test_asker(),
            request_id: Some(id),
            terminal_owner: None,
        })
        .unwrap();
}

fn reply_changes(window: &impl crate::server::wire::ClientLink) -> Option<usize> {
    drain(window).into_iter().find_map(|message| match message {
        ServerMsg::Reply { changes, .. } => Some(changes.len()),
        _ => None,
    })
}

mod authorization;
mod chains;
mod queue;
mod shutdown;

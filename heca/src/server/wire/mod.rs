//! **The client ↔ server protocol** (F012, P099/T544 C2).
//!
//! A client sends [`ClientMsg`]; the server sends [`ServerMsg`]. Both ends are written against this
//! one vocabulary whatever carries it: in standalone an in-process channel pair ([`in_process_with_limits`])
//! moves the values directly, with no serialization; over the socket the same values are
//! framed bytes. The server and client code never know which is under them — that is what keeps
//! standalone and an attached window one code path (decision d108b88c).
//!
//! What travels and how is described in `docs/server-client-architecture.md` → "The wire model".

use std::io;
#[cfg(test)]
use std::sync::mpsc::channel;

mod frame;
pub(crate) use frame::write as write_frame;
mod queue;
mod rows;
mod wait;
pub(crate) use wait::await_message;
pub(crate) mod image;
pub(crate) mod service;
pub(crate) mod socket;
pub(crate) mod terminal;

/// What a reader of the server's messages remembers between them: the screens a terminal's changed
/// rows are applied to.
pub(crate) type ServerMemory = rows::Screens;

/// **The server's next message, whole** — a terminal's changed rows applied to the screen they
/// change. The one reader every client uses, heca's window and `heca::socket::Attached` alike.
pub(crate) fn read_server_message(
    memory: &mut ServerMemory,
    stream: &mut impl std::io::Read,
    limit: std::num::NonZeroUsize,
) -> std::io::Result<Option<ServerMsg>> {
    use frame::Carried;
    ServerMsg::read_from(memory, stream, limit)
}

use heca_core::layout::SessionContent;

use super::{Asker, Change, Refusal, ServerWaker};
use crate::input::WmAction;

/// What a client asks the server to do.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum ClientMsg {
    /// Attach to the session; the server replies with [`ServerMsg::Attached`].
    Attach,
    /// Select one existing session on a new connection. The ordinary Attach selects the last one.
    AttachTo {
        name: String,
    },
    /// Leave session membership while keeping this window's physical connection available.
    LeaveSession,
    Session {
        request_id: u64,
        command: super::sessions::SessionCommand,
    },
    /// Detach — the window is going away; the session and its programs keep running.
    Detach,
    /// Run a server action, carrying this window's own view facts (the server holds no per-client
    /// view, decision 2c249a29, so each request brings its own [`Asker`]).
    Act {
        action: WmAction,
        asker: Asker,
        #[serde(default)]
        request_id: Option<u64>,
        #[serde(default)]
        terminal_owner: Option<crate::app::backend_store::TerminalOwner>,
    },
    EnsureTerminal {
        owner: crate::app::backend_store::TerminalOwner,
        spec: crate::app::backend_store::TerminalSpec,
        cell: (f32, f32),
    },
    Terminal {
        owner: crate::app::backend_store::TerminalOwner,
        input: terminal::ProcessInput,
    },
    Viewport {
        owner: crate::app::backend_store::TerminalOwner,
        offset: usize,
    },
    RpcReply {
        request_id: u64,
        answer: String,
    },
    /// Raise/dismiss/hover a notification — the server owns the queue, timers and dedup and sends
    /// back a [`ServerMsg::Notifications`] projection.
    Notify(crate::server::NotificationCommand),
    /// Ask for the notification history; the server replies with [`ServerMsg::NotificationHistory`].
    /// Only on request: the history is not pushed, so a window that never opens it never receives it.
    NotificationHistory,
    AcknowledgeFeedback {
        session_id: heca_core::layout::SessionId,
        pane_id: heca_core::layout::PaneId,
        revision: u64,
    },
    RequestFeedbackSound {
        session_id: heca_core::layout::SessionId,
        pane_id: heca_core::layout::PaneId,
        revision: u64,
    },
    /// Config changed on disk (`prefix+Shift+r`): the server re-reads it and re-applies its own
    /// terminal and notification settings. The window never hands settings over — it keeps only
    /// its own view-side config.
    Reload,
    Invoke {
        intent: crate::chrome::Intent,
    },
    ImageInfo {
        id: u64,
    },
    ImageChunk {
        id: u64,
        frame: usize,
        offset: usize,
    },
    Read {
        request_id: u64,
        owner: crate::app::backend_store::TerminalOwner,
        start: isize,
        end: isize,
        cols: usize,
        query: Option<String>,
    },
    /// The title this window formatted for itself (from the session folder and its ordinal). The
    /// server stores it against this connection — the stamped id, never a client-named one — and
    /// republishes the session's window directory ([`ServerMsg::Windows`]).
    ReportWindowTitle(String),
    /// Follow another window (mirror its view), by its id from the directory, or `None` to stop.
    /// The id is resolved from the displayed title by the picker, so a rename never breaks it.
    Follow {
        target: Option<u64>,
    },
    /// This window's current view, sent only while the server says it is followed
    /// ([`ServerMsg::Followed`]). The server relays it to this window's followers.
    ReportView(heca_core::layout::ViewSnapshot),
    /// Where this window is looking — its shown workspace and focused pane — reported when it
    /// changes. The server turns a change into a `Focus`/`Workspace` event on the `--events` stream.
    ReportPresence {
        workspace: usize,
        pane: Option<heca_core::layout::PaneId>,
    },
    /// This window's copy of an extension service's projection is out of step (a missed revision
    /// or another server run): send it a fresh snapshot.
    ServiceResync {
        service: String,
    },
}

/// What the server tells a client.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum ServerMsg {
    /// The whole shared content, on attach — the client rebuilds a `Session` from it to draw
    /// ([`SessionContent::rebuild`]).
    Attached {
        session: super::sessions::SessionInfo,
        client_id: u64,
        window_ordinal: u64,
        content: SessionContent,
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        widgets: crate::entry::widgets::ManagedWidgets,
    },
    /// The attach's terminal snapshots have all been sent, including an empty/stopped session.
    ProjectionReady {
        session_id: heca_core::layout::SessionId,
    },
    Sessions {
        request_id: u64,
        result: Result<super::sessions::SessionReply, String>,
    },
    SessionTerminated {
        session: super::sessions::SessionInfo,
    },
    SessionDeleted {
        id: heca_core::layout::SessionId,
    },
    SessionDetached {
        id: heca_core::layout::SessionId,
    },
    /// This window's session was terminated or deleted and the server is moving the window to the
    /// most recent session still running; the [`Attached`](Self::Attached) for it follows. Sent
    /// instead of `SessionTerminated` / `SessionDeleted`, so the window says where it went rather
    /// than asking what to do.
    SessionLeft {
        /// The session that went.
        name: String,
        /// Deleted rather than terminated.
        deleted: bool,
    },
    /// Something changed in the shared content; the client reacts to it for itself.
    Changed(Change),
    /// The server refused an action, and why.
    Refused(Refusal),
    /// Process output changed, or a process emitted a client-side effect.
    BackendEffects(super::BackendPoll),
    /// A terminal's screen. Shared, so every window it goes to — and the socket writer that keeps
    /// it as the screen to compare the next one with — holds the same one, never a copy.
    Terminal(std::sync::Arc<terminal::TerminalFrame>),
    Content {
        content: SessionContent,
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        widgets: crate::entry::widgets::ManagedWidgets,
    },
    /// The notifications on show, as plain serializable data — the window builds its own toasts
    /// from them. Sent on attach and whenever the visible set changes; a newer one replaces a
    /// still-queued older one (it is a whole snapshot).
    Notifications(Vec<crate::notification::NotificationView>),
    /// The notification history this window asked for ([`ClientMsg::NotificationHistory`]), newest
    /// first: what is still on screen and what was dismissed or expired, as plain data. The same
    /// list for every window, whenever it attached.
    NotificationHistory(Vec<crate::notification::NotificationRecord>),
    Feedback {
        session_id: heca_core::layout::SessionId,
        panes: Vec<super::feedback::PaneFeedback>,
    },
    FeedbackSound {
        session_id: heca_core::layout::SessionId,
        pane_id: heca_core::layout::PaneId,
        revision: u64,
    },
    Reply {
        request_id: u64,
        changes: Vec<Change>,
    },
    Rpc {
        request_id: u64,
        line: String,
    },
    Dispatch {
        intents: Vec<crate::chrome::Intent>,
    },
    ImageInfo(image::ImageInfo),
    ImageChunk(image::ImageChunk),
    ResourceUnavailable {
        id: u64,
        reason: String,
    },
    ProcessExited {
        pane: heca_core::layout::PaneId,
        code: Option<i32>,
    },
    Read {
        request_id: u64,
        start: isize,
        data: terminal::ReadData,
    },
    TerminalClosed {
        owner: crate::app::backend_store::TerminalOwner,
    },
    /// The windows attached to this session and their titles, so each window can list the others —
    /// the follow picker — and show them. Sent after [`Attached`](ServerMsg::Attached) and on every
    /// join, leave and title change.
    Windows {
        session_id: heca_core::layout::SessionId,
        windows: Vec<super::sessions::WindowInfo>,
    },
    /// Whether any window now follows this one. While `true`, this window reports its view
    /// ([`ClientMsg::ReportView`]) so the server can relay it; while `false` it need not.
    Followed {
        active: bool,
    },
    /// The view of the window this one follows, to mirror. Sent when the leader reports a new view
    /// and once on starting to follow if the leader's view is already known.
    FollowView(heca_core::layout::ViewSnapshot),
    /// What an extension service shows this window: a snapshot, a delta or a removal.
    Service(service::ServiceUpdate),
}

/// The client's end of the link. The client is written against this, so the socket transport (later)
/// drops in behind the same two calls.
pub(crate) trait ClientLink: Send {
    /// Send a message to the server.
    fn send(&self, msg: ClientMsg) -> io::Result<()>;
    /// Finish queued writes before closing. In-process links deliver synchronously.
    fn flush(&self) -> io::Result<()> {
        Ok(())
    }
    /// Take the next message from the server, if one is waiting. Never blocks.
    fn poll(&self) -> io::Result<Option<ServerMsg>>;
}

/// The server's end, independent of the transport used by the client.
pub(crate) trait ServerLink {
    fn poll(&self) -> io::Result<Option<ClientMsg>>;
    fn send(&self, msg: ServerMsg) -> io::Result<()>;
}

/// The client half of an in-process pair.
pub(crate) struct InProcessClient {
    to_server: WakeSender<ClientMsg>,
    from_server: queue::Receiver<ServerMsg>,
}

/// The server half of an in-process pair: what the server loop drains and answers for this client.
pub(crate) struct InProcessServer {
    from_client: queue::Receiver<ClientMsg>,
    to_client: WakeSender<ServerMsg>,
}

/// Sending and closing a channel both wake its reader, including an idle headless loop.
struct WakeSender<T> {
    sender: Option<queue::Sender<T>>,
    wake: ServerWaker,
}

impl<T: queue::Message> WakeSender<T> {
    fn send(&self, message: T) -> io::Result<()> {
        let Some(sender) = &self.sender else {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "channel closed"));
        };
        sender.send(message)?;
        self.wake.wake();
        Ok(())
    }
}

impl<T> Drop for WakeSender<T> {
    fn drop(&mut self) {
        // Disconnect before waking so a reader cannot observe an empty but still-live channel.
        self.sender.take();
        self.wake.wake();
    }
}

impl ClientLink for InProcessClient {
    fn send(&self, msg: ClientMsg) -> io::Result<()> {
        self.to_server.send(msg)
    }
    fn poll(&self) -> io::Result<Option<ServerMsg>> {
        self.from_server.poll()
    }
}

impl ServerLink for InProcessServer {
    /// Take the next message from this client, if one is waiting. Never blocks.
    fn poll(&self) -> io::Result<Option<ClientMsg>> {
        self.from_client.poll()
    }
    /// Send a message to this client.
    fn send(&self, msg: ServerMsg) -> io::Result<()> {
        self.to_client.send(msg)
    }
}

/// A client and the server in one process, joined by two channels that carry the messages **as they
/// are** — no serialization. The standalone path.
#[cfg(test)]
pub(crate) fn in_process() -> (InProcessClient, InProcessServer) {
    in_process_waking(ServerWaker::new(|| {}), ServerWaker::new(|| {}))
}

#[cfg(test)]
pub(crate) fn in_process_waking(
    server_wake: ServerWaker,
    client_wake: ServerWaker,
) -> (InProcessClient, InProcessServer) {
    in_process_with_limits(server_wake, client_wake, Default::default())
}

pub(crate) fn in_process_with_limits(
    server_wake: ServerWaker,
    client_wake: ServerWaker,
    limits: heca_config::settings::ConnectionConfig,
) -> (InProcessClient, InProcessServer) {
    let (to_server, from_client) = queue::channel(limits.queue_capacity);
    let (to_client, from_server) = queue::channel(limits.queue_capacity);
    (
        InProcessClient {
            to_server: WakeSender {
                sender: Some(to_server),
                wake: server_wake,
            },
            from_server,
        },
        InProcessServer {
            from_client,
            to_client: WakeSender {
                sender: Some(to_client),
                wake: client_wake,
            },
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use heca_core::layout::{PaneId, Rectangle, Size};

    fn asker() -> Asker {
        Asker {
            focused_pane: Some(PaneId(1)),
            workspace: 0,
            column: 0,
            area: Rectangle::from_size(Size::new(800.0, 600.0)),
            cell: (8.0, 14.0),
        }
    }

    /// An action goes client→server and a change comes back server→client, over the in-process
    /// link, with nothing serialized — the standalone spine.
    #[test]
    fn a_message_crosses_each_way() {
        let (client, server) = in_process();

        client
            .send(ClientMsg::Act {
                action: WmAction::SplitHorizontal,
                asker: asker(),
                request_id: None,
                terminal_owner: None,
            })
            .expect("connected");
        match server.poll().expect("connected") {
            Some(ClientMsg::Act { action, .. }) => assert_eq!(action, WmAction::SplitHorizontal),
            other => panic!("server did not receive the action: {other:?}"),
        }

        server
            .send(ServerMsg::Changed(Change::LayoutChanged))
            .expect("connected");
        match client.poll().expect("connected") {
            Some(ServerMsg::Changed(change)) => assert_eq!(change, Change::LayoutChanged),
            other => panic!("client did not receive the change: {other:?}"),
        }
    }

    #[test]
    fn a_dropped_peer_is_not_an_empty_queue() {
        let (client, server) = in_process();
        assert!(client.poll().expect("connected").is_none());
        drop(server);
        assert_eq!(client.poll().unwrap_err().kind(), io::ErrorKind::BrokenPipe);
        assert!(client.send(ClientMsg::Attach).is_err());
    }

    #[test]
    fn in_process_messages_and_disconnects_wake_the_reader() {
        let (server_tx, server_rx) = channel();
        let (client_tx, client_rx) = channel();
        let (client, server) = in_process_waking(
            ServerWaker::new(move || {
                let _ = server_tx.send(());
            }),
            ServerWaker::new(move || {
                let _ = client_tx.send(());
            }),
        );
        client.send(ClientMsg::Attach).unwrap();
        server_rx.try_recv().expect("message wakes server");
        assert!(matches!(server.poll().unwrap(), Some(ClientMsg::Attach)));
        server
            .send(ServerMsg::Changed(Change::LayoutChanged))
            .unwrap();
        client_rx.try_recv().expect("reply wakes client");
        assert!(client.poll().unwrap().is_some());
        drop(client);
        server_rx.try_recv().expect("disconnect wakes server");
        assert_eq!(server.poll().unwrap_err().kind(), io::ErrorKind::BrokenPipe);
    }
}

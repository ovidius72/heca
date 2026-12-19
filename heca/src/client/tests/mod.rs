use super::*;
use crate::server::sessions::{SessionInfo, SessionStatus};
use heca_core::layout::{Session, SessionId};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

struct RecordingLink {
    sent: Arc<Mutex<Vec<ClientMsg>>>,
    incoming: Arc<Mutex<VecDeque<ServerMsg>>>,
}

impl ClientLink for RecordingLink {
    fn send(&self, message: ClientMsg) -> io::Result<()> {
        self.sent.lock().unwrap().push(message);
        Ok(())
    }
    fn poll(&self) -> io::Result<Option<ServerMsg>> {
        Ok(self.incoming.lock().unwrap().pop_front())
    }
}

fn info(id: u64, name: &str) -> SessionInfo {
    SessionInfo {
        key: None,
        id: SessionId(id),
        name: name.into(),
        folder: None,
        label: None,
        status: SessionStatus::Active,
        windows: 1,
        agents: 0,
    }
}

pub(super) fn client(link: impl ClientLink + 'static) -> ClientState {
    let connection = heca_config::settings::ConnectionConfig::default();
    let wake = ServerWaker::new(|| {});
    let (outbox, requests) = outbox::channel(wake.clone());
    ClientState {
        client_id: 1,
        window_ordinal: 1,
        title: "A".into(),
        title_fmt: "{folder}".into(),
        title_fmt_numbered: "{folder} #{number}".into(),
        title_server: String::new(),
        followed: false,
        following: None,
        feedback: Default::default(),
        session: info(1, "A"),
        sessions: Vec::new(),
        servers: Vec::new(),
        notification_history: None,
        left: None,
        previous_session: None,
        backends: BackendStore::new(),
        widgets: Default::default(),
        programs: Rc::new(ProgramsConfig::default()),
        link: Box::new(link),
        local: None,
        data: Default::default(),
        outbox,
        requests,
        pending: HashMap::new(),
        next_request: 1,
        images: Default::default(),
        image_limit: connection.max_image_bytes.get(),
        reads: Default::default(),
        failed: false,
        switching: false,
        detached: false,
        pending_selection: None,
        hold_selection: None,
        projection_deadline: None,
        wake,
        connection,
    }
}

mod sessions;
mod terminal_views;

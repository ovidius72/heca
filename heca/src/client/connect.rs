use super::*;

impl ClientState {
    pub(crate) fn connect(
        config: &AppConfig,
        wake: ServerWaker,
        launch: crate::app::cli::LaunchMode,
    ) -> io::Result<(Self, SessionContent)> {
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let app_wake = wake.clone();
        let wake = ServerWaker::new(move || {
            app_wake.wake();
            let _ = ready_tx.try_send(());
        });
        let (link, mut local): (Box<dyn ClientLink>, _) =
            if launch == crate::app::cli::LaunchMode::Standalone || !cfg!(unix) {
                let mut server = local::LocalServer::new(config, wake.clone())?;
                let (client, link) = in_process_with_limits(
                    wake.clone(),
                    wake.clone(),
                    config.config.settings.connection,
                );
                server.add_client(link);
                (Box::new(client), Some(server))
            } else {
                (
                    crate::server::socket::connect(
                        config.config.settings.connection,
                        wake.clone(),
                        crate::server::socket::Start::IfMissing,
                    )?,
                    None,
                )
            };
        let target = match launch {
            crate::app::cli::LaunchMode::Session(name) => ClientMsg::AttachTo { name },
            crate::app::cli::LaunchMode::New { path, name } => {
                let folder = crate::server::sessions::resolve_folder(
                    path.as_deref(),
                    &std::env::current_dir()?,
                )?;
                link.send(ClientMsg::Session {
                    request_id: 1,
                    command: crate::server::sessions::SessionCommand::Create {
                        folder,
                        name,
                        label: None,
                    },
                })?;
                match crate::server::wire::await_message(
                    link.as_ref(),
                    &ready_rx,
                    config.config.settings.connection,
                    || {
                        if let Some(server) = &mut local {
                            server.pump();
                        }
                    },
                )? {
                    ServerMsg::Sessions {
                        result: Ok(crate::server::sessions::SessionReply::Updated(info)),
                        ..
                    } => ClientMsg::AttachTo { name: info.name },
                    ServerMsg::Sessions {
                        result: Err(error), ..
                    } => return Err(io::Error::other(error)),
                    _ => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "unexpected session create reply",
                        ));
                    }
                }
            }
            _ => ClientMsg::Attach,
        };
        link.send(target)?;
        let (session, client_id, window_ordinal, content, widgets) =
            match crate::server::wire::await_message(
                link.as_ref(),
                &ready_rx,
                config.config.settings.connection,
                || {
                    if let Some(server) = &mut local {
                        server.pump();
                    }
                },
            )? {
                ServerMsg::Attached {
                    session,
                    client_id,
                    window_ordinal,
                    content,
                    widgets,
                } => (session, client_id, window_ordinal, content, widgets),
                ServerMsg::Sessions {
                    result: Err(error), ..
                } => return Err(io::Error::other(error)),
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "server did not acknowledge attach",
                    ));
                }
            };
        let title_fmt = config.config.settings.session_text.window_title.clone();
        let title_fmt_numbered = config
            .config
            .settings
            .session_text
            .window_title_numbered
            .clone();
        let title_server = crate::server::socket::registry::own_short_name();
        let title = format_window_title(
            &session,
            window_ordinal,
            &title_fmt,
            &title_fmt_numbered,
            &title_server,
        );
        // Report this window's title so the server's session directory has it from the start.
        link.send(ClientMsg::ReportWindowTitle(title.clone()))?;
        let (outbox, requests) = outbox::channel(wake.clone());
        Ok((
            Self {
                client_id,
                window_ordinal,
                title,
                title_fmt,
                title_fmt_numbered,
                title_server,
                followed: false,
                following: None,
                feedback: Default::default(),
                session,
                sessions: Vec::new(),
                servers: Vec::new(),
                notification_history: None,
                left: None,
                previous_session: None,
                backends: BackendStore::new(),
                widgets: Rc::new(widgets),
                programs: Rc::new(config.config.programs.clone()),
                link,
                local,
                data: Default::default(),
                outbox,
                requests,
                pending: HashMap::new(),
                next_request: 1,
                images: Default::default(),
                image_limit: config.config.settings.connection.max_image_bytes.get(),
                reads: Default::default(),
                failed: false,
                detached: false,
                switching: false,
                pending_selection: None,
                hold_selection: None,
                projection_deadline: Some(
                    Instant::now()
                        + std::time::Duration::from_millis(
                            config.config.settings.connection.request_timeout_ms.get(),
                        ),
                ),
                wake,
                connection: config.config.settings.connection,
            },
            content,
        ))
    }
}

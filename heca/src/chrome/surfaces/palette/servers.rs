//! Server rows: every heca server running for this user, as the server last listed them.

use super::*;
use crate::server::socket::registry::Listed;

/// **One row per running server**: its name (`default`, or its data folder), its sessions, and on
/// its row Open Window and Stop Server; choosing it opens a window on it. The server this window is
/// connected to carries a check, so the list says which one you are on. Each action is the
/// catalog's own, naming the server by its name — which every server has, even one an earlier heca
/// started without writing its process id — so it is judged and confirmed as from a key or RPC.
pub(super) fn entries(
    servers: &[Listed],
    catalog: &crate::actions::ActionCatalog,
) -> Vec<PaletteEntry> {
    let label = |action: &str| catalog.label(action).unwrap_or(action).to_string();
    servers
        .iter()
        .map(|listed| {
            let open = WmAction::OpenServerWindow {
                server: listed.name.clone(),
            };
            let own = listed.server.is_own();
            PaletteEntry {
                id: format!("server:{}", listed.name),
                rank_id: Some(listed.name.clone()),
                pane: None,
                current: own,
                preselect: false,
                label: listed.name.clone(),
                description: listed.sessions.join(", "),
                description_path: false,
                detail: listed.server.pid.map(|pid| pid.to_string()),
                icon: own.then_some(Glyph::CheckCircle),
                shortcuts: Vec::new(),
                actions: vec![
                    super::model::RowAction {
                        label: label("open_server_window"),
                        intent: InteractionIntent::ActivateAction(open.clone()),
                        danger: false,
                    },
                    super::model::RowAction {
                        label: label("stop_server"),
                        intent: InteractionIntent::ActivateAction(WmAction::StopServer {
                            server: listed.name.clone(),
                        }),
                        danger: true,
                    },
                ],
                intent: Some(InteractionIntent::ActivateAction(open)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::socket::registry::RunningServer;

    /// **Every server row offers Open Window and Stop Server, naming its server by its name** —
    /// also a server an earlier heca started, which wrote no process id; choosing the row opens a
    /// window on it; and only the server this window is connected to carries the check.
    #[test]
    fn every_server_row_names_its_server_and_the_connected_one_is_checked() {
        let own_socket = crate::server::socket::socket_path().unwrap();
        let listed = |pid: Option<u32>, data: Option<&str>, socket: std::path::PathBuf| Listed {
            server: RunningServer {
                pid,
                socket,
                data: data.map(Into::into),
            },
            name: data.unwrap_or("default").into(),
            sessions: vec!["Work".into(), "Play".into()],
        };
        let catalog = crate::actions::ActionCatalog::with_builtins();
        let rows = entries(
            &[
                listed(Some(42), Some("/tmp/t"), own_socket),
                listed(None, None, "/elsewhere/default.sock".into()),
            ],
            &catalog,
        );
        assert_eq!(rows[0].description, "Work, Play");
        assert_eq!(rows[0].detail.as_deref(), Some("42"));
        use InteractionIntent::ActivateAction as Run;
        let acts = |row: &PaletteEntry| {
            row.actions
                .iter()
                .map(|action| match &action.intent {
                    Run(action) => action.clone(),
                    other => panic!("not an action: {other:?}"),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            acts(&rows[1]),
            [
                WmAction::OpenServerWindow {
                    server: "default".into()
                },
                WmAction::StopServer {
                    server: "default".into()
                },
            ],
            "a server without a process id is still named"
        );
        assert!(matches!(
            &rows[1].intent,
            Some(Run(WmAction::OpenServerWindow { server })) if server == "default"
        ));
        assert_eq!(
            rows[0].icon,
            Some(Glyph::CheckCircle),
            "the connected server is checked"
        );
        assert_eq!(rows[1].icon, None, "another server is not");
        assert!(rows[0].current && !rows[1].current);
        assert!(
            rows[0].actions[1].danger,
            "stopping a server is marked as such"
        );
    }
}

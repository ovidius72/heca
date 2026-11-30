//! Making a pane — in a column, in a column of its own, in a new workspace — with the user's shell
//! running in it.

use heca_core::layout::{Added, Pane, PaneId};
use heca_view::{PropMap, PropValue};

use super::pane_placement::Destination;

const TERMINAL_VIEW: &str = "terminal.view";

use crate::input::WmAction;
use crate::server::{Change, ServerCx};

/// Start the shell of a pane that was made, and say what making it did, then where it is.
///
/// **A pane made from a pane starts where that pane is**: the shell opens in the folder the
/// asker's focused pane is in now, as a split does in other terminals. With no focused pane, or no
/// folder known for it, the shell starts where a shell starts by default.
fn with_shell(cx: &mut ServerCx<'_>, added: Option<Added>) -> Vec<Change> {
    let cwd = cx.asker_folder();
    start_shell_in(cx, added, cwd)
}

/// [`with_shell`], in a folder the caller chose (`None` = where a shell starts by default).
fn start_shell_in(
    cx: &mut ServerCx<'_>,
    added: Option<Added>,
    cwd: Option<std::path::PathBuf>,
) -> Vec<Change> {
    let Some(a) = added else {
        return Vec::new();
    };
    let (grid, cell) = (cx.asker.grid(), cx.asker.cell);
    cx.terminals.start_shell(a.pane, cwd, grid, cell);
    Change::after_adding(a)
}

/// Where a new column of workspace `ws` goes: after the asker's active column in the workspace it
/// shows, at the end of any other.
fn new_column_place(cx: &ServerCx<'_>, ws: usize) -> usize {
    match ws == cx.asker.workspace {
        true => cx.asker.column + 1,
        false => heca_core::layout::END,
    }
}

/// Make a pane at the bottom of a column of a workspace.
pub(super) fn add_pane_to_column(cx: &mut ServerCx<'_>, action: &WmAction) -> Vec<Change> {
    let WmAction::AddPaneToColumn { ws_idx, col_idx } = action else {
        return Vec::new();
    };
    let height = cx.asker.area.size.h;
    let added = cx.layout.add_pane_to_column(*ws_idx, *col_idx, height);
    with_shell(cx, added)
}

/// Make a pane in a new column of a workspace.
pub(super) fn add_column_to_workspace(cx: &mut ServerCx<'_>, action: &WmAction) -> Vec<Change> {
    let WmAction::AddColumnToWorkspace { ws_idx } = action else {
        return Vec::new();
    };
    let at = new_column_place(cx, *ws_idx);
    let added = cx.layout.add_column(*ws_idx, at);
    with_shell(cx, added)
}

/// Make a pane in a new column right of the asker's.
pub(super) fn split_horizontal(cx: &mut ServerCx<'_>, _action: &WmAction) -> Vec<Change> {
    open_pane(
        cx,
        &WmAction::OpenPane {
            factory: TERMINAL_VIEW.into(),
            args: None,
            placement: None,
            float: false,
        },
    )
}

/// Make a pane at the bottom of the asker's column.
pub(super) fn split_vertical(cx: &mut ServerCx<'_>, _action: &WmAction) -> Vec<Change> {
    let (ws, col, height) = (cx.asker.workspace, cx.asker.column, cx.asker.area.size.h);
    let added = cx.layout.add_pane_to_column(ws, col, height);
    with_shell(cx, added)
}

/// Make a workspace, after the last, with a pane in it. A new workspace is not made from a pane, so
/// its shell starts in the configured folder (`[settings] new_workspace_cwd`).
pub(super) fn create_workspace(cx: &mut ServerCx<'_>, _action: &WmAction) -> Vec<Change> {
    cx.layout.add_workspace();
    let index = cx.layout.workspaces.len() - 1;
    let added = cx.layout.add_column(index, 0);
    let cwd = cx.terminals.new_workspace_cwd();
    [Change::WorkspaceAdded { index }]
        .into_iter()
        .chain(start_shell_in(cx, added, cwd))
        .collect()
}

/// Open a pane from the ordinary widget factory. The server keeps the description; each window
/// builds its own view of the resulting pane.
pub(super) fn open_pane(cx: &mut ServerCx<'_>, action: &WmAction) -> Vec<Change> {
    use crate::entry::widgets::{ManagedWidget, validate_managed};

    let WmAction::OpenPane {
        factory,
        args,
        placement,
        float,
    } = action
    else {
        return Vec::new();
    };
    let args = match args
        .as_deref()
        .map(crate::actions::parse_widget_args)
        .transpose()
    {
        Ok(args) => args.unwrap_or_default(),
        Err(error) => return invalid_factory(factory, error),
    };
    let destination = match Destination::resolve(cx, placement.as_deref(), *float) {
        Ok(destination) => destination,
        Err(error) => {
            crate::notification::Notification::warning("Could not place pane")
                .body(error)
                .send();
            return vec![Change::Refused(
                crate::server::Refusal::InvalidPanePlacement,
            )];
        }
    };
    if factory == TERMINAL_VIEW {
        return open_terminal_view(cx, destination, args);
    }

    let widget = ManagedWidget {
        factory: factory.as_str().into(),
        args,
    };
    if let Err(error) = validate_managed(&widget) {
        return invalid_factory(factory, error.to_string());
    }
    let pane_id = PaneId(cx.layout.next_id());
    let changes = place_at(cx, Pane::new(pane_id, factory), destination);
    if !changes.is_empty() {
        cx.widgets.insert(pane_id, widget);
    }
    changes
}

fn invalid_factory(factory: &str, error: String) -> Vec<Change> {
    crate::notification::Notification::warning(format!("Could not open {factory}"))
        .body(error)
        .send();
    vec![Change::Refused(crate::server::Refusal::InvalidPaneFactory)]
}

/// A terminal pane acquires its usual pane-owned PTY through the existing server store.
fn open_terminal_view(
    cx: &mut ServerCx<'_>,
    destination: Destination,
    mut args: PropMap,
) -> Vec<Change> {
    let cwd = match args.remove("cwd") {
        None => cx.asker_folder(),
        Some(PropValue::Text(cwd)) => {
            super::terminal::command_folder(Some(&cwd), cx.asker_folder().as_deref())
        }
        Some(_) => return invalid_factory(TERMINAL_VIEW, "cwd must be text".into()),
    };
    if let Some(name) = args.keys().next() {
        return invalid_factory(TERMINAL_VIEW, format!("unknown terminal argument {name}"));
    }
    let pane = PaneId(cx.layout.next_id());
    let changes = place_at(cx, Pane::new(pane, String::new()), destination);
    if !changes.is_empty() {
        cx.terminals
            .start_shell(pane, cwd, cx.asker.grid(), cx.asker.cell);
    }
    changes
}

/// Put a new pane in the asking window's workspace and return the same placement facts for every
/// kind of content.
pub(super) fn place_new_pane(cx: &mut ServerCx<'_>, pane: Pane, floating: bool) -> Vec<Change> {
    let Ok(destination) = Destination::resolve(cx, None, floating) else {
        return Vec::new();
    };
    place_at(cx, pane, destination)
}

fn place_at(cx: &mut ServerCx<'_>, pane: Pane, destination: Destination) -> Vec<Change> {
    let workspace = match destination {
        Destination::Column { ws, index } => {
            return cx
                .layout
                .add_column_with(ws, index, pane)
                .map(Change::after_adding)
                .unwrap_or_default();
        }
        Destination::Row { ws, column, index } => {
            return cx
                .layout
                .insert_pane_in_column(ws, column, index, pane, cx.asker.area.size.h)
                .map(Change::after_adding)
                .unwrap_or_default();
        }
        Destination::Floating { ws } => ws,
    };
    let Some(rect) = cx
        .layout
        .workspaces
        .get(workspace)
        .map(|workspace| workspace.float_rect_in(cx.asker.area))
    else {
        return Vec::new();
    };
    cx.layout
        .add_floating(workspace, pane)
        .map(|pane| {
            vec![Change::Floated {
                pane,
                workspace,
                rect,
            }]
        })
        .unwrap_or_default()
}

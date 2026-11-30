//! Resolve the shared layout destination before a pane acquires resources.

use heca_core::layout::{ColumnId, PaneId, WorkspaceId};
use heca_view::{PropMap, PropValue};

use crate::server::ServerCx;

pub(super) enum Destination {
    Column {
        ws: usize,
        index: usize,
    },
    Row {
        ws: usize,
        column: usize,
        index: usize,
    },
    Floating {
        ws: usize,
    },
}

impl Destination {
    pub(super) fn resolve(
        cx: &ServerCx<'_>,
        input: Option<&str>,
        floating: bool,
    ) -> Result<Self, String> {
        let mut fields = input
            .map(crate::actions::parse_widget_args)
            .transpose()?
            .unwrap_or_default();
        let workspace = number(&mut fields, "workspace")?;
        let column = number(&mut fields, "column")?;
        let index = number(&mut fields, "index")?
            .map(usize::try_from)
            .transpose()
            .map_err(|_| "index is too large")?;
        let beside = number(&mut fields, "beside")?;
        let side = fields
            .remove("side")
            .map(|value| match value {
                PropValue::Text(side) if side == "left" => Ok(false),
                PropValue::Text(side) if side == "right" => Ok(true),
                _ => Err("side must be left or right"),
            })
            .transpose()?;
        if let Some(name) = fields.keys().next() {
            return Err(format!("unknown placement field {name}"));
        }
        if floating && (column.is_some() || index.is_some() || beside.is_some() || side.is_some())
            || beside.is_some() && (column.is_some() || index.is_some())
            || side.is_some() && beside.is_none()
        {
            return Err("conflicting placement arguments".into());
        }
        let requested_ws = workspace
            .map(|id| {
                cx.layout
                    .workspaces
                    .iter()
                    .position(|w| w.id == WorkspaceId(id))
                    .ok_or("unknown workspace")
            })
            .transpose()?;
        if let Some(pane) = beside {
            let (ws, col, _) = cx
                .layout
                .pane_location(PaneId(pane))
                .ok_or("unknown or floating anchor pane")?;
            if requested_ws.is_some_and(|requested| requested != ws) {
                return Err("anchor pane belongs to another workspace".into());
            }
            return Ok(Self::Column {
                ws,
                index: col + usize::from(side.unwrap_or(true)),
            });
        }
        let ws = requested_ws.unwrap_or(cx.asker.workspace);
        let columns = &cx
            .layout
            .workspaces
            .get(ws)
            .ok_or("unknown workspace")?
            .scrolling
            .columns;
        if floating {
            return Ok(Self::Floating { ws });
        }
        if let Some(column) = column {
            let column = columns
                .iter()
                .position(|candidate| candidate.id == ColumnId(column))
                .ok_or("unknown column in workspace")?;
            let size = columns[column].panes.len();
            let index = checked_index(index, size, size)?;
            return Ok(Self::Row { ws, column, index });
        }
        let fallback = if ws == cx.asker.workspace {
            cx.asker.column.saturating_add(1).min(columns.len())
        } else {
            columns.len()
        };
        Ok(Self::Column {
            ws,
            index: checked_index(index, fallback, columns.len())?,
        })
    }
}

fn checked_index(index: Option<usize>, fallback: usize, len: usize) -> Result<usize, String> {
    let index = index.unwrap_or(fallback);
    if index > len {
        return Err(format!("insertion index {index} exceeds {len}"));
    }
    Ok(index)
}

fn number(fields: &mut PropMap, name: &str) -> Result<Option<u64>, String> {
    fields
        .remove(name)
        .map(|value| {
            if let PropValue::Int(number) = value
                && let Ok(number) = u64::try_from(number)
            {
                return Ok(number);
            }
            Err(format!("{name} must be a non-negative integer"))
        })
        .transpose()
}

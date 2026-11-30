//! **What the server tells a window changed** — plain data a window drains and reacts to.
//!
//! The server never reaches into a window. It reports what happened to the state it owns, and the
//! window does what only a window can: redraw, rebuild what it drew, re-flow. A [`Change`] says
//! *what* changed, never what to do about it — the same rule events follow everywhere else.

/// Something that changed in the state every window shares.
///
/// `PartialEq` but not `Eq`: [`Floated`](Self::Floated) carries a [`Rectangle`](heca_core::layout::Rectangle) of logical pixels
/// (`f64`), which is `PartialEq` only.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Change {
    /// The notifications on show, or when they expire, are different.
    NotificationsChanged,
    /// The arrangement of panes or columns is different: a column was resized, a pane was moved.
    LayoutChanged,
    /// The column at `column` in the workspace at `workspace` was zoomed or restored.
    ColumnZoomed { workspace: usize, column: usize },
    /// A pane now sits in column `column` of workspace `workspace` (numbered as they are now).
    PaneMoved {
        pane: heca_core::layout::PaneId,
        workspace: usize,
        column: usize,
    },
    /// A new pane now sits in column `column` of workspace `workspace`, its program running.
    PaneAdded {
        pane: heca_core::layout::PaneId,
        workspace: usize,
        column: usize,
    },
    /// A pane now floats in workspace `workspace`. `rect` is where the window that asked drew it,
    /// in that window's area; the window places and focuses it, and any other window falls back to
    /// its own centred default. Floating content is the same in every window; where it is drawn and
    /// which window has it active are per window (F012, decision 463ccd07).
    Floated {
        pane: heca_core::layout::PaneId,
        workspace: usize,
        rect: heca_core::layout::Rectangle,
    },
    /// The pane is gone from the layout, and whatever ran in it has ended.
    PaneRemoved { pane: heca_core::layout::PaneId },
    /// The columns or panes of workspace `workspace` changed, as `effects` say: each window shows
    /// it for itself. Several effects are one change (a move is a removal and an insertion).
    Arranged {
        workspace: usize,
        effects: Vec<heca_core::layout::SpaceEffect>,
    },
    /// A column now sits at index `column` of workspace `workspace` (numbered as they are now).
    ColumnMoved { workspace: usize, column: usize },
    /// A workspace now sits at `index`, after the last.
    WorkspaceAdded { index: usize },
    /// The workspace that was at `index` is gone; every later one is one lower.
    WorkspaceRemoved { index: usize },
    /// A pane, column or workspace has a different name.
    NamesChanged,
    /// A named terminal's user label changed, independently of its program's OSC title.
    TerminalTitleChanged {
        owner: crate::app::backend_store::TerminalOwner,
        title: Option<String>,
    },
    /// The server did not do what was asked, and why. Not a change to anything: a window says it
    /// in its own words.
    Refused(Refusal),
}

/// Why the server did not do what it was asked — plain data; the words are the window's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Refusal {
    /// The terminal targeted by the request has already been removed.
    TerminalUnavailable,
    /// The pane factory is unavailable or its supplied arguments were rejected.
    InvalidPaneFactory,
    /// The placement refers to a missing or incompatible layout position.
    InvalidPanePlacement,
    /// The pane is already the only one in its column, so taking it out would change nothing.
    OnlyPaneInColumn,
}

impl Change {
    /// What a change to the arrangement says: the workspace it emptied and removed first, if any,
    /// then what changed in each workspace that is left, for every window to show for itself.
    pub(crate) fn after_arranging(arranged: heca_core::layout::Arranged) -> Vec<Self> {
        let removed = arranged
            .removed_workspace
            .map(|index| Self::WorkspaceRemoved { index });
        let arranged = arranged
            .effects
            .into_iter()
            .map(|(workspace, effects)| Self::Arranged { workspace, effects });
        removed.into_iter().chain(arranged).collect()
    }

    /// What a removal says: each pane that went, then what taking them out did.
    pub(crate) fn after_removal(removed: heca_core::layout::Removed) -> Vec<Self> {
        let panes = removed
            .panes
            .into_iter()
            .map(|pane| Self::PaneRemoved { pane });
        panes
            .chain(Self::after_arranging(removed.arranged))
            .collect()
    }

    /// What making a pane says: what making it did, then where it is.
    pub(crate) fn after_adding(added: heca_core::layout::Added) -> Vec<Self> {
        let made = Self::PaneAdded {
            pane: added.pane,
            workspace: added.workspace,
            column: added.column,
        };
        Self::after_arranging(added.arranged)
            .into_iter()
            .chain([made])
            .collect()
    }

    /// What a move that landed says: what it did to get there, then where it landed.
    pub(crate) fn after_move(moved: heca_core::layout::Moved, landed: Self) -> Vec<Self> {
        Self::after_arranging(moved.arranged)
            .into_iter()
            .chain([landed])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, Refusal};
    use heca_core::layout::{
        ColumnEffect, PaneEffect, PaneId, Point, Rectangle, Size, SpaceEffect,
    };

    /// Serialize, deserialize, and assert the change is unchanged — the connection
    /// carries `Change`s (F012, P099/T543), so each variant must survive the trip.
    fn roundtrip(change: Change) {
        let json = serde_json::to_string(&change).expect("serialize");
        let back: Change = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(change, back, "Change changed across a serde round-trip");
    }

    #[test]
    fn every_change_variant_round_trips() {
        roundtrip(Change::NotificationsChanged);
        roundtrip(Change::LayoutChanged);
        roundtrip(Change::ColumnZoomed {
            workspace: 1,
            column: 2,
        });
        roundtrip(Change::PaneMoved {
            pane: PaneId(5),
            workspace: 0,
            column: 3,
        });
        roundtrip(Change::PaneAdded {
            pane: PaneId(6),
            workspace: 1,
            column: 0,
        });
        roundtrip(Change::Floated {
            pane: PaneId(7),
            workspace: 2,
            rect: Rectangle::new(Point::new(10.0, 20.0), Size::new(300.0, 200.0)),
        });
        roundtrip(Change::PaneRemoved { pane: PaneId(8) });
        roundtrip(Change::Arranged {
            workspace: 0,
            effects: vec![
                SpaceEffect::Column(ColumnEffect::Removed { idx: 1 }),
                SpaceEffect::Pane(PaneEffect::Inserted { col: 0, row: 2 }),
            ],
        });
        roundtrip(Change::ColumnMoved {
            workspace: 1,
            column: 0,
        });
        roundtrip(Change::WorkspaceAdded { index: 3 });
        roundtrip(Change::WorkspaceRemoved { index: 2 });
        roundtrip(Change::NamesChanged);
        roundtrip(Change::Refused(Refusal::OnlyPaneInColumn));
    }
}

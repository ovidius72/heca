//! **The panes of this workspace, as dots** — one dot per tiled pane, in the order the workspace
//! arranges them (columns left to right, the panes of a column top to bottom).
//!
//! The pane that has the keyboard is the accent dot; the others are muted. A run of dots that is
//! **wholly on screen** is framed, so the bar shows at a glance which panes are in the viewport and
//! which are scrolled away. It mirrors the layout; it invents none.
//!
//! What it shows is `cx.state().pane_dots()`, a value the window keeps up to date, so a pane being
//! added, closed, focused or scrolled changes the dots in place with nothing rebuilt.

use super::super::item::BarItem;
use crate::chrome::{PaneDotGroup, WidgetModel};
use crate::providers::ChromeCtx;
use heca_grid_ui::builders::{IdentityExt, LayoutExt, MapChildren, Parent};
use heca_grid_ui::style::Spacing;
use heca_grid_ui::widgets::{DotStatus, Flex, StatusDot, Surface};

pub(super) struct PaneDots {
    id: String,
}

impl PaneDots {
    pub(super) fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

/// One column's dots. Framed when the column is on screen; the space the frame takes is there
/// either way, so a column scrolling in or out never shifts its neighbours.
fn column(group: &PaneDotGroup) -> Surface {
    Surface::row()
        .outlined(group.in_view)
        .padding(Spacing::Xs)
        .gap(Spacing::Xs)
        .align("center")
        .child(
            group
                .dots
                .iter()
                .map(|&active| match active {
                    true => StatusDot::new(DotStatus::Active),
                    false => StatusDot::new(DotStatus::Offline),
                })
                .collect::<Vec<_>>(),
        )
}

impl BarItem for PaneDots {
    fn id(&self) -> &str {
        &self.id
    }

    fn build(&self, cx: &ChromeCtx<'_>) -> WidgetModel {
        Flex::row()
            .gap(Spacing::Xs)
            .align("center")
            .child(cx.state().pane_dots().map(column))
            .key(&self.id)
            .into()
    }
}

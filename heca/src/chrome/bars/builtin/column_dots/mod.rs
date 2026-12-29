//! **The columns of this workspace, as dots** — one dot per column, in the order the workspace
//! arranges them, left to right.
//!
//! The frame is the viewport and it stays where it is, in the middle: the dots move through it as
//! the workspace scrolls, and a column half in view has its dot half in the frame. The column that
//! has the keyboard is the accent dot; the ones in view are muted, the ones scrolled away dimmer. It
//! mirrors the layout; it invents none.
//!
//! What it shows is `cx.state().column_dots()`, a value the window keeps up to date, so a column
//! being added, closed, focused or scrolled changes the dots in place with nothing rebuilt.

use super::super::item::BarItem;
use crate::chrome::WidgetModel;
use crate::providers::ChromeCtx;
use heca_grid_ui::DotStrip;
use heca_grid_ui::builders::{IdentityExt, TooltipExt};

pub(super) struct ColumnDots {
    id: String,
}

impl ColumnDots {
    pub(super) fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

impl BarItem for ColumnDots {
    fn id(&self) -> &str {
        &self.id
    }

    fn build(&self, cx: &ChromeCtx<'_>) -> WidgetModel {
        DotStrip::new()
            .state(cx.state().column_dots())
            .tooltip(
                "The columns of this workspace: the lit one has the keyboard, the framed ones are on screen",
            )
            .key(&self.id)
            .into()
    }
}

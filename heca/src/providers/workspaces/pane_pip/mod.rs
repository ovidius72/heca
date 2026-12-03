//! **A pane's status pip** — the dot that says whether the program under the pane is alive, and
//! how it is doing, following the pane.
//!
//! ```ignore
//! Flex::row().child(PanePip::new(head)).child(line)
//! ```

use heca_grid_ui::component::{Component, View};
use heca_grid_ui::widgets::StatusDot;

use crate::chrome::panes::pane_items::RowHead;

/// The pip of the pane whose parts `head` works out.
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(crate) struct PanePip {
    head: RowHead,
}

impl View for PanePip {
    fn render(&self) -> impl Component + 'static {
        let head = self.head;
        StatusDot::new(heca_grid_ui::DotStatus::default()).status(move || head.get().status)
    }
}

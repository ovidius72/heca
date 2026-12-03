//! **A pane's title line** in the workspaces dock: its status pip, the program's icon, the pane's
//! name — it cuts rather than spilling — and the dimmed `(process)` of a renamed pane, each
//! following the pane.
//!
//! ```ignore
//! PaneTitle::new(head)
//! ```

use heca_grid_ui::builders::{LayoutExt, Parent, PresenceExt};
use heca_grid_ui::component::{Component, View};
use heca_grid_ui::style::{Spacing, WidgetSize};
use heca_grid_ui::widgets::{Flex, Glyph, Icon, Label};

use super::pane_pip::PanePip;
use crate::chrome::panes::pane_items::RowHead;

/// The title line of the pane whose parts `head` works out.
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(crate) struct PaneTitle {
    head: RowHead,
}

impl View for PaneTitle {
    fn render(&self) -> impl Component + 'static {
        let head = self.head;
        Flex::row()
            .align("center")
            .gap(Spacing::S2)
            .child(PanePip::new(head))
            .child(Icon::new(Glyph::Terminal).glyph(move || head.get().icon))
            .child(
                Flex::row()
                    .align("center")
                    .gap(Spacing::S2)
                    .flex(1.0)
                    .child(
                        crate::components::PaneName::new("")
                            .build()
                            .text(move || head.get().title),
                    )
                    // Smaller than the name and in the foreground colour (`muted` is unreadable on
                    // a selected row): the size and the parentheses make it read as secondary.
                    .child(
                        Label::new(move || head.get().hint.unwrap_or_default())
                            .size(WidgetSize::Caption)
                            .hidden(move || head.get().hint.is_none()),
                    ),
            )
    }
}

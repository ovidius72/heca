//! A repeating attention request and its acknowledgement, as in the workspaces dock.

use super::super::*;
use heca_grid_ui::{FlashHandle, component::View};

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(crate) struct RowAttention {
    attention: FlashHandle,
}

impl View for RowAttention {
    fn render(&self) -> impl Component {
        let attention = self.attention;
        Grid::new()
            .template_area(["pane pulse clear"])
            .template_column("1fr auto auto")
            .align("center")
            .gap(Spacing::S3)
            .padding(Spacing::S3)
            .child(
                Row::new()
                    .variant(RowVariant::Tinted)
                    .flash(attention)
                    .child(Label::new("Row attention"))
                    .area("pane"),
            )
            .child(
                Button::secondary("Pulse")
                    .on_click(move |_| attention.repeat(Tone::Warning))
                    .area("pulse"),
            )
            .child(
                Button::secondary("Clear")
                    .on_click(move |_| attention.clear())
                    .area("clear"),
            )
    }
}

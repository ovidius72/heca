//! The text of an agent's lines: a pane name's look, at the small size.

use crate::components::PaneName;
use heca_grid_ui::style::FontWeight;
use heca_grid_ui::widgets::Label;

/// A line of an agent's text at `weight`.
pub(super) fn text(weight: FontWeight) -> Label {
    PaneName::new("")
        .weight(weight)
        .font_size(heca_grid_ui::style::TextSize::Sm)
        .build()
}

//! **An overlay** — a surface over the window, opened and closed by name
//! (`toggle_layer name=starter.panel`, which `starter.toggle_panel` sends). Escape closes it, and it
//! takes the keyboard while it is open.

use heca_grid_ui::builders::{LayoutExt, Parent};
use heca_grid_ui::style::Spacing;
use heca_grid_ui::widgets::{Flex, Label, Overlay};

pub fn register(starter: &heca::Extension) {
    starter.layer("panel").view(|_cx| {
        Overlay::new()
            .panel(
                Flex::column()
                    .gap(Spacing::S2)
                    .padding(Spacing::S4)
                    .child(Label::new("The starter's overlay"))
                    .child(Label::new("Escape closes it.")),
            )
            .default_open(false)
    });
}

use heca_grid_ui::builders::Parent;
use heca_grid_ui::widgets::{Flex, Label, Overlay};

pub(super) fn view(_cx: &heca::LayerCx<'_>) -> Overlay {
    Overlay::new()
        .panel(Flex::column().child(Label::new("A note")))
        .default_open(false)
}

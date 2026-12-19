use super::*;
use heca_grid_ui::component::View;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct MetricCard {
    title: String,
    value: String,
}

impl View for MetricCard {
    fn render(&self) -> impl Component {
        Surface::new()
            .outlined(true)
            .background(heca_grid_ui::style::Fill::theme("surface"))
            .child(Card::new(self.title.clone()).child(
                Label::new(self.value.clone()).font_size(heca_grid_ui::style::TextSize::Xl3),
            ))
    }
}

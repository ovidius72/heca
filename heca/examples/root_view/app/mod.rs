use heca_grid_ui::component::View;
use heca_grid_ui::prelude::*;
use heca_reactive::signal;

#[derive(PartialEq)]
#[heca_grid_ui::view(root)]
pub(super) struct App {}

impl View for App {
    fn render(&self) -> impl Component {
        let caption = signal(String::from("Ready"));
        Flex::column()
            .child(Input::new().value(caption))
            .child(Label::new(caption))
    }
}

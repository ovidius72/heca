//! A native application with its own view instead of the workspace. The program does not drive
//! frames, route input, or present the GPU surface.
use heca::{Root, RootConfig};
use heca_grid_ui::component::View;
use heca_grid_ui::prelude::*;
use heca_reactive::signal;

#[derive(PartialEq)]
#[heca_grid_ui::view(root)]
struct App {}

impl View for App {
    fn render(&self) -> impl Component + 'static {
        let caption = signal(String::from("Ready"));
        Flex::column()
            .child(Input::new().value(caption))
            .child(Label::new(caption))
    }
}

fn main() {
    let demo = heca::extension("demo");
    let root = Root::new("Root example").config(RootConfig::new().extension_defaults(
        &demo,
        "[extensions.demo]\nenabled = true",
        "",
    ));
    root.render(App::new());
}

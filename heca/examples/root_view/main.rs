//! A native application with its own view instead of the workspace. The program does not drive
//! frames, route input, or present the GPU surface.
use heca::{Root, RootConfig};
mod app;
use app::App;

fn main() {
    let demo = heca::extension("demo");
    let root = Root::new("Root example").config(RootConfig::new().extension_defaults(
        &demo,
        "[extensions.demo]\nenabled = true",
        "",
    ));
    root.render(App::new());
}

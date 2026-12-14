//! The `heca` program: everything lives in the library, so another crate can build its own
//! program on the same app and add to it before calling [`heca::Root::render`].

fn main() {
    heca::Root::new("heca").render(heca::WorkspaceApp::new());
}

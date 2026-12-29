//! **A program built on heca** — the whole of what another crate writes to add its own dock, action
//! and overlay to heca. Run it with `cargo run -p heca --example extend_heca`.
//!
//! This says who it is (`demo`), adds its contributions and renders the standard workspace.
//!
//! - a **dock** in the right sidebar — placed by you like any dock: move it, hide it, and your
//!   choice wins over the line below. It holds a **terminal**, `demo.terminal("shell")`: type in it,
//!   scroll it; hide the dock and show it again and it is the same shell, still running;
//! - an **action**, `demo.add`, reachable from the palette, a key binding, a menu and RPC;
//! - an **overlay**, `demo.detail`, opened with `toggle_layer name=demo.detail` from any of them.

mod detail;
mod notes;

use heca::{ActionCategory, regions};
use heca_grid_ui::Handled;
use heca_grid_ui::widgets::Glyph;
use notes::Notes;

fn main() {
    let demo = heca::extension("demo");

    // The dock. A default: where you put it, and whether it shows, is yours to decide (`[docks]`).
    // A recipe, so heca can make it again when a reload brings it back from "none".
    regions("sidebar.right").append({
        let demo = demo.clone();
        move || Notes::new("notes", demo.clone())
    });

    // The action. It belongs to no dock, so it is declared here; the handler can only read the app
    // and ask for other actions, which go out the same door a key press does.
    demo.action("add")
        .label("Add note")
        .description("Open the notes overlay to write a new note.")
        .icon(Glyph::Plus)
        .category(ActionCategory::Chrome)
        .run(|cx, _| {
            cx.dispatch("toggle_layer", name_arg("demo.detail"));
            Handled::Yes
        });

    // A button in every pane header that runs `demo.add`: its icon, words and tooltip come from the
    // action. Shown by default; your own `title_actions` list decides once you write one.
    demo.pane_button("add");

    // A chip in every pane header: the text is worked out from facts about the pane and again only
    // when they change. Shown by default; your own `title_segments` list decides once you write one.
    demo.pane_chip("cwd_name", |facts| {
        let dir = folder_name(facts)?;
        Some(heca::PaneChip::new(Glyph::Folder, format!("in {dir}")))
    });

    // A line under every pane's name in the sidebar. Shown by default; your own
    // `[appearance.sidebar] pane_lines` list decides once you write one.
    demo.pane_line("folder", |facts| {
        let dir = folder_name(facts)?;
        Some(heca::PaneLine::new(Glyph::Folder, format!("demo: {dir}")))
    });

    // The overlay. Built again each time it is opened, so what it shows is current.
    demo.layer("detail").view(detail::view);

    heca::Root::new("My Workspace").render(heca::WorkspaceApp::new());
}

fn folder_name(facts: &heca::PaneFacts) -> Option<std::borrow::Cow<'_, str>> {
    Some(facts.cwd.as_deref()?.file_name()?.to_string_lossy())
}

/// `name=<layer>` — the argument `toggle_layer` takes.
fn name_arg(name: &str) -> heca::PropMap {
    let mut args = heca::PropMap::new();
    args.insert("name".into(), heca::PropValue::Text(name.into()));
    args
}

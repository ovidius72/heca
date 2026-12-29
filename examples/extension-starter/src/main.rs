//! **A barebone extension** — a program built on heca that adds one thing of each kind, every one
//! through the door heca already has for it. Copy this folder, rename `starter`, and delete what you
//! do not need.
//!
//! Run it with `cargo run -p heca-extension-starter`. What it adds, and where it shows:
//!
//! | what | where | file |
//! |---|---|---|
//! | a dock, placed twice | the left and the right sidebar | `dock/mod.rs` |
//! | a bar item each | the top bar and the bottom bar | `bar/mod.rs` |
//! | an overlay | over the window, opened by an action | `overlay/mod.rs` |
//! | actions | the palette, a key, a button, a script | `actions.rs` |
//! | a button, a chip and a line for every pane | the pane header and the sidebar card | `panes.rs` |
//! | its default keys and settings | heca's merge of defaults and the user's files | `config/` |
//!
//! Nothing here is special to the starter: heca's own docks, bars and overlays are added the same way.

mod actions;
mod bar;
mod dock;
mod overlay;
mod panes;

fn main() {
    // **Who it is.** Every name it registers is under this one (`starter.panel`, `starter.notes`…),
    // and its default keys and settings sit between heca's defaults and the user's own files, so
    // the user changes them the same way as heca's.
    let starter = heca::extension("starter");
    let root = heca::Root::new("Starter").config(heca::RootConfig::new().extension_defaults(
        &starter,
        include_str!("../config/config.default.toml"),
        include_str!("../config/keybindings.default.toml"),
    ));

    actions::register(&starter);
    dock::register(&starter);
    bar::register();
    overlay::register(&starter);
    panes::register(&starter);

    // The same call plain heca makes: everything above was queued and is applied as heca starts.
    root.render(heca::WorkspaceApp::new());
}

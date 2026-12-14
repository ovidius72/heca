//! **The showcase's command palette** — a fuzzy launcher over a few commands that just print.
//! Type to filter (smart-case), ↑/↓ or Ctrl+J/K to move, Enter to run, Esc to close.
//!
//! ```ignore
//! ScrollRegion::new().child(page).child(Launcher::new(palette_open))
//! ```
//!
//! Written anywhere in the tree: a palette is a layer on the window wherever it is declared.

use super::super::*;
use heca_grid_ui::component::View;

/// The palette, open while `open` is — the page's value, written back when it closes.
#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(crate) struct Launcher {
    open: Signal<bool>,
}

impl View for Launcher {
    fn render(&self) -> impl Component + 'static {
        CommandPalette::new()
            .placeholder("Type a command…   (↑/↓ · Ctrl+J/K · Enter)")
            .commands(vec![
                Command::new("Split pane right", || println!("[showcase] split right"))
                    .description("New column to the right of the active pane.")
                    .icon(Glyph::Sidebar)
                    .keys([
                        KeyCap::Text(PREFIX_SYMBOL.into()),
                        KeyCap::Nf(NfGlyph::Enter),
                    ]),
                Command::new("Close pane", || println!("[showcase] close pane"))
                    .description("Close the focused pane.")
                    .icon(Glyph::Close)
                    .keys([KeyCap::Text(PREFIX_SYMBOL.into()), KeyCap::Text("x".into())]),
                Command::new("Toggle sidebar", || println!("[showcase] toggle sidebar"))
                    .description("Show or hide the sidebar region.")
                    .icon(Glyph::Sidebar)
                    .keys([
                        KeyCap::Text(PREFIX_SYMBOL.into()),
                        KeyCap::Nf(NfGlyph::Shift),
                        KeyCap::Text("b".into()),
                    ])
                    .keys([KeyCap::Text(PREFIX_SYMBOL.into()), KeyCap::Text("b".into())]),
                Command::new("New terminal", || println!("[showcase] new terminal"))
                    .description("Spawn a shell in a new pane.")
                    .icon(Glyph::Terminal),
                Command::new("Search files", || println!("[showcase] search files"))
                    .description("Fuzzy-find a file in the project.")
                    .icon(Glyph::Search)
                    .keys([KeyCap::Nf(NfGlyph::Control), KeyCap::Text("p".into())]),
                Command::new("Git: commit", || println!("[showcase] git commit"))
                    .description("Commit the staged changes.")
                    .icon(Glyph::GitCommit),
                Command::new("Settings", || println!("[showcase] settings"))
                    .description("Open the configuration file.")
                    .icon(Glyph::Gear)
                    .keys([KeyCap::Nf(NfGlyph::Command), KeyCap::Text(",".into())]),
            ])
            .open(self.open)
    }
}

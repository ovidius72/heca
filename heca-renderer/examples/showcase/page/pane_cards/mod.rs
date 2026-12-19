//! The PANES dock: the dock owns selection, each row owns its click and drag.

use super::*;
mod pane_card;
use heca_grid_ui::component::View;
use pane_card::{PaneCard, PaneCardProps, Repository};

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct PaneCards {
    attention: FlashHandle,
}

impl View for PaneCards {
    fn render(&self) -> impl Component {
        let selected = signal(None);
        let branch = "feature/pane-runtime";
        DockFrame::new("PANES")
            .key("dock:panes")
            .drop_target()
            .child(
                PaneCard::new("Neovim", Glyph::FileCode, DotStatus::Online, selected)
                    .repository(Repository {
                        branch,
                        changes: &[
                            (Glyph::Plus, Tone::Success, "+2"),
                            (Glyph::Warning, Tone::Warning, "~3"),
                        ],
                    })
                    .flash(self.attention),
            )
            .child(
                PaneCard::new("Yazi", Glyph::FolderOpen, DotStatus::Offline, selected).repository(
                    Repository {
                        branch,
                        changes: &[],
                    },
                ),
            )
            .child(PaneCard::new(
                "build",
                Glyph::Terminal,
                DotStatus::Error,
                selected,
            ))
    }
}

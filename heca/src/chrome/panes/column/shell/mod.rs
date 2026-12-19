//! A column names its pick and holds the pane seats supplied by the workspace.

use heca_core::layout::{ColumnId, PaneId};
use heca_grid_ui::{Flex, HintExt, IdentityExt, Parent, builders::IntoChildren};
use heca_reactive::{ReadSignal, SignalGet};

pub(crate) struct ColumnShell {
    pub(crate) id: ColumnId,
    pub(crate) target: Option<ReadSignal<Option<PaneId>>>,
}

impl ColumnShell {
    pub(crate) fn build(self, children: impl IntoChildren) -> Flex {
        Flex::column()
            .key(crate::chrome::column_key(self.id))
            .on_hint(self.target.map(move |target| {
                move || {
                    if let Some(id) = target.get_untracked() {
                        heca_grid_ui::intent::send(crate::chrome::panes::pane::shell::focus_pane(
                            id,
                        ));
                    }
                }
            }))
            .hint_scope([crate::chrome::COLUMN_PICK_SCOPE])
            .hint_tone(heca_grid_ui::Tone::Success)
            .hint_placement(heca_grid_ui::widgets::HintPlacement::Center)
            .child(children)
    }
}

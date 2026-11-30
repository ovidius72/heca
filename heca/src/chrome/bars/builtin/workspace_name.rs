//! **The name of the workspace this window shows** — the sidebar's name for it, so the two can never
//! disagree. It is the session's own answer (`Workspace::label`), mirrored into the store, shown as a
//! chip with the workspace's icon.

use super::super::item::BarItem;
use crate::chrome::WidgetModel;
use crate::providers::ChromeCtx;
use heca_grid_ui::builders::{IdentityExt, TooltipExt};
use heca_grid_ui::reactive::SignalGet as _;
use heca_grid_ui::widgets::{Glyph, Icon, Label, Tag};

pub(super) struct WorkspaceName {
    id: String,
}

impl WorkspaceName {
    pub(super) fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

impl BarItem for WorkspaceName {
    fn id(&self) -> &str {
        &self.id
    }

    fn build(&self, cx: &ChromeCtx<'_>) -> WidgetModel {
        let name = cx.state().active_workspace_name();
        Tag::from_label(Label::new("").text(move || name.get().unwrap_or_default()))
            .leading(Icon::new(Glyph::FrameCorners))
            .tooltip("The workspace this window shows")
            .key(&self.id)
            .into()
    }
}

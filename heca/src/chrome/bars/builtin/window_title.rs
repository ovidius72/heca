//! **This window's name** — the session folder, numbered from the second window on, and, while the
//! window follows another, the one it mirrors.
//!
//! One segmented chip built like the pane header's info bar: `[ ⬚ ~ #2 │ → ~ ]`.

use super::super::item::BarItem;
use crate::chrome::WidgetModel;
use crate::providers::ChromeCtx;
use heca_grid_ui::builders::{IdentityExt, TooltipExt};
use heca_grid_ui::widgets::{Glyph, Icon, Label, Tag, TagSegment};
use heca_reactive::SignalGet as _;

pub(super) struct WindowTitle {
    id: String,
}

impl WindowTitle {
    pub(super) fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

impl BarItem for WindowTitle {
    fn id(&self) -> &str {
        &self.id
    }

    fn build(&self, cx: &ChromeCtx<'_>) -> WidgetModel {
        let state = cx.state();
        let chip = Tag::of(
            TagSegment::new(Label::new(state.window_title()))
                .leading(Icon::new(Glyph::Cards).tooltip("This window")),
        )
        .key(&self.id);
        // Following ends or starts rarely, and the chrome is rebuilt when it does, so the leader's
        // name is read when the chip is built.
        match state.window_follow().get_untracked() {
            Some(leader) => chip.segment(
                TagSegment::new(Label::new(leader))
                    .leading(Icon::new(Glyph::ArrowRight).tooltip("The window this one follows")),
            ),
            None => chip,
        }
        .into()
    }
}

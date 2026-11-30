//! **The status line** — the panes, the focused pane and the mode, as the divided segments of the
//! pane header's info bar (`build_pane_info_bar`) rather than one run of text.
//!
//! What each segment says is one rule, `chrome_status_segments`; the chip only shows them. The line
//! has the same three parts at all times, so the chip is built once and each label follows its part.

use super::super::item::BarItem;
use crate::chrome::WidgetModel;
use crate::providers::ChromeCtx;
use heca_grid_ui::builders::IdentityExt;
use heca_grid_ui::reactive::SignalGet as _;
use heca_grid_ui::widgets::{Label, Tag};

/// How many parts the status line has — what `chrome_status_segments` returns, always.
const PARTS: usize = 3;

pub(super) struct StatusLine {
    id: String,
}

impl StatusLine {
    pub(super) fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

impl BarItem for StatusLine {
    fn id(&self) -> &str {
        &self.id
    }

    fn build(&self, cx: &ChromeCtx<'_>) -> WidgetModel {
        let segments = cx.state().status_segments();
        let part = move |index: usize| {
            Label::new("").text(move || segments.get().get(index).cloned().unwrap_or_default())
        };
        (1..PARTS)
            .fold(Tag::from_label(part(0)), |chip, index| {
                chip.segment_label(part(index))
            })
            .key(&self.id)
            .into()
    }
}

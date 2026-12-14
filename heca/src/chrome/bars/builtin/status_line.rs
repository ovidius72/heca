//! **The status line** — the panes, the focused pane and the mode, as the divided, iconed segments
//! of the pane header's info bar (`build_pane_info_bar`) rather than one run of text.
//!
//! What each segment says is one rule, `chrome_status_segments`; the chip only shows them. The line
//! has the same three parts at all times, so the chip is built once and each label follows its part.

use super::super::item::BarItem;
use crate::chrome::WidgetModel;
use crate::providers::ChromeCtx;
use heca_grid_ui::Tone;
use heca_grid_ui::builders::{IdentityExt, ToneExt, TooltipExt};
use heca_grid_ui::widgets::{Glyph, Icon, Label, Tag, TagSegment};
use heca_reactive::{Signal, SignalGet as _};

pub(super) struct StatusLine {
    id: String,
}

impl StatusLine {
    pub(super) fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

/// One part of the line: its words follow the `index`th segment, with an icon of its own and, when
/// it has one, a tone. Returned as the pair a [`Tag`] segment is made of.
fn part(
    segments: Signal<Vec<String>>,
    index: usize,
    glyph: Glyph,
    tone: Option<Tone>,
    meaning: &'static str,
) -> (Label, Icon) {
    let label = Label::new(move || segments.get().get(index).cloned().unwrap_or_default());
    // The icon says nothing by itself, so it explains what its part is.
    let icon = Icon::new(glyph).tooltip(meaning);
    match tone {
        Some(tone) => (label.content_tone(tone), icon.content_tone(tone)),
        None => (label, icon),
    }
}

impl BarItem for StatusLine {
    fn id(&self) -> &str {
        &self.id
    }

    fn build(&self, cx: &ChromeCtx<'_>) -> WidgetModel {
        let segments = cx.state().status_segments();
        // How many panes, which one has the keyboard, and what the keyboard is doing.
        let (panes, panes_icon) = part(
            segments,
            0,
            Glyph::Cards,
            Some(Tone::Muted),
            "Panes in this workspace",
        );
        let (focus, focus_icon) = part(segments, 1, Glyph::Terminal, None, "The focused pane");
        let (mode, mode_icon) = part(
            segments,
            2,
            Glyph::Lightning,
            Some(Tone::Accent),
            "What the keyboard is doing",
        );
        Tag::of(TagSegment::new(panes).leading(panes_icon))
            .segment(TagSegment::new(focus).leading(focus_icon))
            .segment(TagSegment::new(mode).leading(mode_icon))
            .key(&self.id)
            .into()
    }
}

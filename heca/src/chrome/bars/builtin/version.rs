//! **heca's own version** — the number it was built as, at the bottom bar's right edge, as a quiet
//! chip like the ones the pane header and the status line wear.

use super::super::item::BarItem;
use crate::chrome::WidgetModel;
use crate::providers::ChromeCtx;
use heca_grid_ui::Tone;
use heca_grid_ui::builders::{IdentityExt, ToneExt, TooltipExt};
use heca_grid_ui::widgets::{Glyph, Icon, Label, Tag, TagSegment};

pub(super) struct Version {
    id: String,
}

impl Version {
    pub(super) fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

impl BarItem for Version {
    fn id(&self) -> &str {
        &self.id
    }

    fn build(&self, _cx: &ChromeCtx<'_>) -> WidgetModel {
        Tag::of(TagSegment::new(
            Label::new(env!("CARGO_PKG_VERSION")).content_tone(Tone::Muted),
        ))
        .leading(Icon::new(Glyph::Info).content_tone(Tone::Muted))
        .tooltip("The version of heca")
        .key(&self.id)
        .into()
    }
}

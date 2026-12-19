//! **`EdgeHint` — "more below that wants you"**: pinned in a [`ScrollRegion`], it shows how many of
//! the region's rows that want attention (a repeating [flash](crate::FlashHandle)) are scrolled out
//! of sight above and below — a caret and the count — and a click brings the nearest one into view
//! and activates it, as picking it with a letter would.
//!
//! ```ignore
//! ScrollRegion::new()
//!     .child(rows)                      // rows that flash with `repeat` while they want attention
//!     .pinned(EdgeHint::new())          // stays on the edges, above the content
//! ```
//!
//! Nothing is declared on the rows: wanting attention *is* a repeating flash. The pinned child
//! receives [`PinnedScroll`], follows its facts and sends a reveal request only on a press.

use crate::FlashHandle;
use crate::component::{Base, Component};
use crate::prelude::*;
use crate::style::Length;
use crate::widgets::{Button, Flex, Glyph, Grid, Label, PinnedScroll};
use heca_reactive::{Signal, SignalGet, signal};

/// What a [`ScrollRegion`] publishes for its pinned widgets, when a count or nearest tone changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScrollFacts {
    /// Rows wanting attention scrolled out of sight above.
    pub attention_above: usize,
    /// Rows wanting attention scrolled out of sight below.
    pub attention_below: usize,
    /// The tone the nearest of those above asks in — what a hint flashes with.
    pub tone_above: Option<Tone>,
    /// The tone the nearest of those below asks in.
    pub tone_below: Option<Tone>,
}

/// Which way a pinned widget asks its region to reveal the nearest row wanting attention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealEdge {
    Above,
    Below,
}

impl RevealEdge {
    fn count(self, facts: ScrollFacts) -> usize {
        match self {
            Self::Above => facts.attention_above,
            Self::Below => facts.attention_below,
        }
    }

    fn tone(self, facts: ScrollFacts) -> Option<Tone> {
        match self {
            Self::Above => facts.tone_above,
            Self::Below => facts.tone_below,
        }
    }
}

/// **The two edge pills**: how many rows wanting attention a [`ScrollRegion`]
/// it is pinned in has out of sight above and below, and a click that reveals the nearest.
pub struct EdgeHint {
    base: Base,
}

/// The pills' places: the top and the bottom rows of the hint's grid, the free row between them.
const ABOVE_AREA: &str = "above";
const BELOW_AREA: &str = "below";

impl EdgeHint {
    /// Two edge pills, empty until placed with [`ScrollRegion::pinned`].
    pub fn new() -> Self {
        let mut base = Base::new();
        base.surface = true;
        let pin = base.scoped(|| signal(None::<PinnedScroll>));
        base.pinned_to = Some(pin);
        let above = Self::pill(&mut base, pin, RevealEdge::Above, Glyph::CaretUp);
        let below = Self::pill(&mut base, pin, RevealEdge::Below, Glyph::CaretDown);
        let base = base.child(
            Grid::new()
                .template_row("auto 1fr auto")
                .template_area([ABOVE_AREA, ".", BELOW_AREA])
                .width(Length::FULL)
                .height(Length::FULL)
                .padding(Spacing::S1)
                .child([above.area(ABOVE_AREA), below.area(BELOW_AREA)]),
        );
        Self { base }
    }

    fn pill(
        base: &mut Base,
        pin: Signal<Option<PinnedScroll>>,
        edge: RevealEdge,
        glyph: Glyph,
    ) -> Flex {
        let facts = move || pin.get().map(PinnedScroll::facts).unwrap_or_default();
        let flash = base.scoped(FlashHandle::new);
        base.on_change(
            move || edge.tone(facts()),
            move |_: &mut Self, tone| match tone {
                Some(tone) => flash.repeat(tone),
                None => flash.clear(),
            },
        )
        .before_measure();
        Flex::row().justify("center").child(
            Button::new()
                .size(WidgetSize::Small)
                .icon(glyph)
                .flash(flash)
                .child(Label::new(move || edge.count(facts()).to_string()))
                .on_click(move |_| {
                    if let Some(region) = pin.get_untracked() {
                        region.reveal(edge);
                    }
                })
                .hidden(move || edge.count(facts()) == 0),
        )
    }
}

impl Default for EdgeHint {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for EdgeHint {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

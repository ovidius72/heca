use super::{EdgeHint, RevealEdge};
use crate::FlashHandle;
use crate::component::Base;
use crate::prelude::*;
use crate::widgets::{Button, Flex, Glyph, Label, PinnedScroll};
use heca_reactive::{Signal, SignalGet};

impl EdgeHint {
    pub(super) fn pill(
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

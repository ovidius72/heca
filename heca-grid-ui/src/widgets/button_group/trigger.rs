//! The ⋮ a [`ButtonGroup`](super::ButtonGroup) opens the buttons that did not fit from.

use super::{OVERFLOW_AREA, OVERFLOW_LABEL, never_gives_way};
use crate::builders::{EventExt, PlaceExt as _, PresenceExt as _, TooltipExt as _};
use crate::widgets::{Button, Glyph};

/// **The ⋮, built once — at construction, before anything is laid out.**
///
/// ⚠️ Not created while deciding what fits: that happens *inside* the layout walk, so a widget
/// added there has no bounds yet and the frame that paints next draws it at the window's origin
/// — a small thing flickering in the corner of the scrolling area whenever the header was
/// rebuilt, which a resize does continuously.
pub(super) fn trigger(
    open: heca_reactive::Signal<Option<crate::component::Event>>,
    variant: heca_reactive::Signal<Option<crate::widgets::ButtonVariant>>,
    hidden: impl Fn() -> bool + 'static,
) -> crate::WidgetModel {
    // ⚠️ **Built once, then shown or hidden.** Making a fresh one each time the arrangement
    // changed put a brand-new widget into the tree with no bounds yet, and the frame that
    // painted next drew it at the window's origin — a small thing flickering in the corner
    // of the scrolling area while a divider was dragged.
    //
    // **A `Button`, and icon-only like its siblings.** It was an `IconButton` — a different
    // control with its own padding — and then a `Button` that still carried the horizontal room
    // a label needs, so it was wider than the buttons beside it and its picker letter was
    // placed as though it were a large target: above the ⋮ while every other letter sat below
    // its button. A group's own affordance has to be one of the things the group arranges, on
    // the same terms. **The group's own affordance is one of the things it arranges, on the
    // same terms** — so it goes through the same rule its children do and never gives way
    // either.
    let trigger = never_gives_way(
        Button::new()
            .icon(Glyph::DotsThreeVertical)
            .icon_only(true)
            .group_variant(variant)
            .tooltip(OVERFLOW_LABEL)
            // Shown while any button is in the menu, which is what it opens.
            .hidden(hidden),
    );
    // **The anchor comes out of the gesture, never chosen by an author** — the event carries
    // where it happened, and the menu reads it from there.
    // A press says where; the group builds the menu there, from the buttons as they are then.
    let trigger = EventExt::on_click(trigger, move |ev: &mut crate::event::EventCx<'_>| {
        heca_reactive::SignalUpdate::set(&open, Some(ev.event().clone()));
    });
    // Nothing is declared about picking it. It is a button: a letter reaches it for that
    // reason alone, and picking it runs this same click.
    crate::WidgetModel::new(trigger.area(OVERFLOW_AREA))
}

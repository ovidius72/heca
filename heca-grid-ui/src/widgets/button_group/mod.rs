//! [`ButtonGroup`] — a row of related actions that fits the space it is given.
//!
//! A toolbar is not a `Flex` of buttons, because a `Flex` has no answer for the moment the room
//! runs out. Left alone, a row of icon buttons is squashed to slivers; told not to shrink, it
//! overflows its pane. Neither is a design — both are the layout doing the only thing it was asked.
//!
//! So this widget owns that question. It holds `Button` children and, as the space narrows, gives
//! things up in the order that costs least:
//!
//! 1. **the words** — the buttons become their icons, keeping their labels for the hover bubble;
//! 2. **the buttons themselves** — those that no longer fit move into a menu behind a single
//!    trailing `⋮`, where their labels are read again.
//!
//! **Children are `Button`s, and that is deliberate.** Every `Button` constructor takes its text,
//! so a button in a group cannot be built without words — which is what makes a collapsed row
//! readable, with nothing required of the author and no runtime check to forget. It is the same
//! reason [`Select`](super::Select) types its options to [`Choice`](super::Choice).
//!
//! **A collapsed row presses the button itself** — a real click delivered to it on the next frame,
//! the one path every way of pressing a button goes through. Not a copy of the handler, and not a
//! second handler on the group: the same one, so the visible button and the menu row cannot drift.

use crate::builders::{LayoutExt, PresenceExt as _, StyleExt};
use crate::component::{Base, Component};
use crate::layout::metrics;
use crate::style::SpaceExt as _;
use crate::style::{Align, Direction, Justify};
use crate::widgets::Button;
use crate::widgets::button::ButtonVariant;
use heca_reactive::{Signal, SignalGet as _, SignalUpdate as _, signal};
use std::cell::Cell;

/// The ⋮ that opens the buttons that did not fit, found by name — it comes after them.
pub(super) const OVERFLOW_AREA: &str = "overflow";

/// **How much of each button is shown**, before the group has to give any of them up.
///
/// It governs stages 1 and 2 only. Collapsing into the menu still happens whenever the buttons
/// genuinely do not fit, whichever display is pinned — otherwise pinning [`Full`](Display::Full)
/// would bring back the squashing this widget exists to end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, heca_grid_ui_macros::PropName)]
pub enum Display {
    /// Words while there is room for them, icons once there is not.
    ///
    /// ⚠️ **Not settled.** Taking the words off makes the row narrower, so the row then fits — and
    /// "it fits" is the condition for putting them back. Reading how far the row reached when it
    /// last had its words is meant to close that, and does not yet: at some widths the group still
    /// alternates between the two on successive layouts. Use [`IconOnly`](Self::IconOnly) or
    /// [`Full`](Self::Full) until it does.
    Auto,
    /// Always icons, however much room there is. The labels are still carried — they are what the
    /// hover bubble and the collapsed menu say. **The default**, because it is the one that is
    /// settled.
    #[default]
    IconOnly,
    /// Always words. The group will collapse into the menu sooner, because each button is wider.
    Full,
}

/// Whether `child` is the ⋮ — found by its name, never by its place.
fn is_trigger(child: &crate::WidgetModel) -> bool {
    child.base().grid_area.as_deref() == Some(OVERFLOW_AREA)
}

/// What the ⋮ is called — on hover, and as the title of the menu it opens.
pub(super) const OVERFLOW_LABEL: &str = "More actions";

/// **Nothing this group holds gives way** — every button it arranges, including its own ⋮.
///
/// Shrinking a button has no answer: once it is an icon there is no label left to ellipse, so the
/// layout takes the room out of the box itself and the control becomes a sliver. Giving way is
/// precisely what this widget exists to replace — it hides what does not fit instead.
///
/// ⚠️ **It has to be every child, not just the ones an author adds.** The ⋮ was left shrinkable,
/// and so was the *only* thing in the row that could give: with a title beside the group competing
/// for the room, the layout squeezed the ⋮ rather than pushing a button out of the box — so the
/// group never saw an overflow, never moved anything into the menu, and the ⋮ absorbed the entire
/// shortfall. Measured at four to eight pixels wide beside a twenty-four pixel sibling, and barely
/// clickable. Stated here once so a future child cannot miss it.
pub(super) fn never_gives_way(button: Button) -> Button {
    button.shrink(0.0)
}

mod overflow_menu;
use overflow_menu::overflow_menu;
mod trigger;
use trigger::trigger;

/// A row of related actions that fits the space it is given.
pub struct ButtonGroup {
    base: Base,
    display: Display,
    /// The variant its buttons take unless they name their own — see [`variant`](Self::variant).
    variant: Signal<Option<ButtonVariant>>,
    /// **How many leading buttons are shown.** The rest are in the menu. Each button follows it —
    /// hidden while its place is past it — and so does the ⋮, shown while any is.
    shown: Signal<usize>,
    /// **How wide the row reached when it last had its words** — the right edge the layout gave its
    /// last button, not a width this widget worked out.
    ///
    /// It is what stops the words flickering. Taking them off makes the row narrower, so the row
    /// then fits — and "it fits" is the condition for putting them back, which makes it too wide
    /// again. The question has to be *"is there room for the words"*, and the only honest answer is
    /// how much room they took when they were last shown.
    wanted_with_words: Cell<f64>,
    /// Whether the decision has been put into the tree at least once. Without it a group whose
    /// first decision happens to match its initial state never applies one, and the buttons keep
    /// the words the mode says they should not have.
    applied: Cell<bool>,
    /// **Whether the buttons are showing their words** — each button follows it. Held rather than
    /// recomputed at paint, because the widths measured this pass only mean something alongside
    /// the mode that produced them.
    words: Signal<bool>,
    /// The overflow button's laid-out width at the current font, the group's smallest control.
    overflow_width: Cell<Option<(f32, f64)>>,
    /// **How many buttons it holds** — every child but the ⋮. What each one says and shows is
    /// asked of the button itself (`text_summary`, `glyph_summary`).
    buttons: Signal<usize>,
}

#[heca_grid_ui_macros::props]
impl ButtonGroup {
    /// An empty group.
    pub fn new() -> Self {
        let (shown, buttons, variant) = (signal(usize::MAX), signal(0), signal(None));
        // **Where the ⋮ was opened** and **the collapsed button a menu row chose** — each said by
        // the gesture and acted on by the group, which holds what both need: the buttons as they
        // are then. The menu sits in a layer, so it cannot reach a button itself.
        let (open, chosen) = (signal(None), signal(None));
        // The ⋮ exists from the start, hidden until something needs it — never added mid-layout —
        // and every button a caller adds goes before it.
        let base = Base::new()
            .child(trigger(open, variant, move || shown.get() >= buttons.get()))
            .content_before(OVERFLOW_AREA);
        Self {
            base,
            display: Display::default(),
            variant,
            shown,
            wanted_with_words: Cell::new(0.0),
            applied: Cell::new(false),
            words: signal(true),
            overflow_width: Cell::new(None),
            buttons,
        }
        // **It arranges with a `Flex`, like anything else would.** A widget that sets direction,
        // align and justify on its own base has quietly re-implemented a row — and then owns every
        // question a row already answers (gap tokens, alignment, wrapping). The group's job is
        // deciding *what* is in the row; `Flex` decides where those things sit.
        .direction(Direction::Row)
        .align(Align::Center)
        // **It takes the room that is left, and puts its buttons at the end of it.**
        //
        // Growing is what makes the room a *fact of the parent* rather than a result of the group's
        // own decision: a group that hugs its content is as wide as whatever it decided to show, so
        // asking it how much room there is returns the answer it just produced — hide a button and
        // the room shrinks, which is the reading that hid it.
        //
        // And it costs nothing in a header, because the buttons are aligned to the **end** of that
        // room: a title at the left and the actions hard against the right is what a growing group
        // with `Justify::End` already looks like, without the parent needing `SpaceBetween` to
        // arrange them.
        .grow(1.0)
        // **It stretches to the height it is given and centres its buttons inside that**, rather
        // than being a short box the parent has to place vertically. Placing it was where the
        // trouble was: with a sibling in the row, the group ended up hanging below the strip, and
        // its buttons — and the picker letters stamped over them — went with it. Filling removes
        // the question instead of answering it. **Its buttons sit at the end of that room.** With
        // the room being the group's own box, an end-justified row needs no second box inside it —
        // and a second box was actively harmful: nested inside a grown parent it was placed against
        // a height that was not the one it ended up with, so the whole cluster hung below the strip
        // and took the picker's letters with it
        .justify(Justify::End)
        // **A little air between the buttons, from the theme's rhythm** — the container's own
        // `gap`, like any row's, so the buttons visibly do not touch (a destructive outline sat
        // against its neighbour, and a pixel of air did not read by eye) yet still belong together.
        // A caller changes it the way it changes any gap: `.gap(..)`. It is a step, so it scales
        // with the font and UI zoom; it is not a pixel count written here.
        .gap(crate::style::Space::Step(crate::style::Spacing::S1))
        .on_menu(open, chosen)
    }

    /// **Add an action.** Its text is its label in the menu and its words on hover; its icon, if it
    /// has one, is what it shows once there is no room for words.
    #[heca_grid_ui_macros::host_only("a child — a description adds actions through `children`")]
    pub fn child(mut self, button: Button) -> Self {
        // Its words are what it says on hover once it is showing only its icon — the button does
        // that itself, and stops when the words are back on screen.
        // **The group's variant**, taken by a button that did not name its own — the button keeps
        // that rule (`Button::group_variant`), so a destructive button in a quiet row stays framed.
        let button = never_gives_way(button).group_variant(self.variant);
        let (place, shown, words) = (self.buttons.get_untracked(), self.shown, self.words);
        self.buttons.set(place + 1);
        // **It follows the group's decision**: its words while the group shows words, and hidden —
        // out of the layout, not merely invisible — while its place is past what is shown. Added as
        // any child is: before the ⋮.
        let button = button
            .icon_only(move || !words.get())
            .hidden(move || place >= shown.get());
        self.base.fill_content(None, button);
        self
    }

    /// **The variant the buttons in this group take** — declared once here rather than repeated on
    /// each child, because a group is one control and a row of buttons at different variants is not
    /// something anyone wants by accident.
    ///
    /// **A button that named its own variant keeps it.** The group's variant is what a child gets
    /// when it was left at the default, which is what lets a toolbar be uniformly quiet while its
    /// close button still reads as destructive — without either fact being written twice.
    #[heca_grid_ui_macros::prop]
    pub fn variant(self, variant: ButtonVariant) -> Self {
        // Every button follows it, whenever it was added — **the ⋮ too**: left out, it was a
        // `Primary` button among ghosts, drawing its glyph in the accent, which a pane dims when it
        // is not the active one, and its dots were invisible on every inactive pane.
        self.variant.set(Some(variant));
        self
    }

    /// Whether the buttons show their words (default [`Display::Auto`]).
    #[heca_grid_ui_macros::prop]
    pub fn display(mut self, display: Display) -> Self {
        self.display = display;
        // **Start in the mode that was asked for**, so a group pinned to icons never renders its
        // words even once. Starting in the other one and correcting on the next pass is a visible
        // flash on the first frame, and a second one on every rebuild.
        self.words.set(display != Display::IconOnly);
        self
    }

    /// How many of the children are buttons rather than menu rows, right now.
    pub fn shown_count(&self) -> usize {
        self.shown.get_untracked().min(self.buttons.get_untracked())
    }

    /// Whether anything has been pushed into the menu.
    pub fn is_collapsed(&self) -> bool {
        self.shown_count() < self.buttons.get_untracked()
    }
}

impl Default for ButtonGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for ButtonGroup {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn taffy_style(&self) -> taffy::Style {
        let mut style = self.base.style.layout.to_taffy(self.base.font);
        if let Some((font, width)) = self.overflow_width.get()
            && font == self.base.font
        {
            let minimum = match style.min_size.width.expand() {
                taffy::ExpandedLengthPercentageAuto::Length(minimum) => minimum,
                _ => 0.0,
            };
            style.min_size.width = taffy::LengthPercentageAuto::length(minimum.max(width as f32));
        }
        style
    }

    /// **What fits is what the layout placed inside the box.**
    ///
    /// Nothing here measures a child or works out a budget. The buttons are laid out at their own
    /// size inside a box the parent shrinks, so anything that does not fit is simply *placed past
    /// the edge* — and that is read, not computed. It is the same thing the pane header does for
    /// its own height: ask the finished layout, never arithmetic standing in for it.
    fn on_layout(&mut self) {
        let count = self.buttons.get_untracked();
        if count == 0 {
            return;
        }
        if let Some(trigger) = self.base.child_area(OVERFLOW_AREA)
            && !trigger.base().style.layout.hidden
            && trigger.base().bounds.size.w > 0.0
        {
            // Its box: a frame round it takes no layout space.
            let minimum = (self.base.font, trigger.base().bounds.size.w);
            if self.overflow_width.replace(Some(minimum)) != Some(minimum) {
                // End-aligned children can spill left out of a smaller group and consume the
                // parent's gap. Reserve the trigger's real width before deciding what else fits.
                self.base.mark_needs_layout();
            }
        }
        // The left edge of the box the parent gave this group.
        let left = self.base.bounds.loc.x;
        // Where a button starts: its box, as the layout placed it (a frame takes no space).
        let drawn_from = |c: &crate::WidgetModel| c.base().bounds.loc.x;

        // **Words first, and from the same question**: with words on, does anything land outside?
        // A button with no icon has nothing to fall back to, so its words stay whatever the room.
        // **What does not fit is placed outside the box, and that is what is read.**
        //
        // The buttons sit at the *end* of the room, so anything too wide for it spills off the
        // **left** — the same way an end-aligned row overflows in a browser. Counting them is the
        // whole of the decision: no widths are added up and no budget is worked out.
        let outside = |group: &Self| -> usize {
            group
                .strip()
                .base()
                .children
                .iter()
                .filter(|c| !c.base().style.layout.hidden && c.base().bounds.size.w > 0.0)
                .filter(|c| drawn_from(c) < left - EPS)
                .count()
        };
        // While the words are up, remember how far the row reached — read off the last button the
        // layout placed, so it is the layout's answer and not a sum of parts.
        if self.words.get_untracked() {
            // From where the layout started the row to where it ended it — the span it took, read
            // off both ends. Not the group's own box: end-aligned, the row's right edge is the
            // box's whatever the content, so the box says nothing about what was wanted.
            if let Some((start, end)) = self.shown_span() {
                self.wanted_with_words.set(end - start);
            }
        }

        let words = match self.display {
            Display::Full => true,
            Display::IconOnly => false,
            Display::Auto => {
                if self.buttons().any(|b| b.glyph_summary().is_none()) {
                    // Nothing to fall back to; hiding the words would leave empty boxes.
                    true
                } else if self.words.get_untracked() {
                    outside(self) == 0
                } else {
                    // Back on only when there is room for what they took last time — not merely
                    // because the row fits without them, which it always does.
                    let room = self.base.bounds.size.w;
                    self.wanted_with_words.get() > 0.0 && room >= self.wanted_with_words.get()
                }
            }
        };
        if words != self.words.get_untracked() {
            self.words.set(words);
            self.base.mark_needs_paint();
            // **Ask for the pass this decision needs, and get it before anything is painted.** The
            // engine settles a layout that prompted a change rather than leaving it to the next
            // frame, so what appears is the arrangement decided here — never the one it replaced.
            self.base.mark_needs_layout();
            // The widths have changed, so what fits must be read from the layout that follows —
            // deciding it now would be deciding it from the arrangement being replaced.
            return;
        }

        // **However many are outside, that many give way** — taken from the trailing end, so the
        // row keeps its leading actions and the menu takes the rest. They are all buttons in one
        // row, so dropping the last N frees exactly the room the first N were overflowing by; the
        // count comes from the layout and nothing here adds a width to another.
        let shown_now = self.shown.get_untracked().min(count);
        let over = outside(self);
        let mut fits = shown_now.saturating_sub(over);
        // The ⋮ appears the moment anything is in the menu, and it needs room of its own — so the
        // first time it does, one more gives way to it.
        if over > 0 && shown_now == count {
            fits = fits.saturating_sub(1);
        }
        // **And it takes them back when the room returns.** Giving way was one-way: a group that
        // had collapsed stayed collapsed however wide the pane grew afterwards.
        //
        // One at a time, and only against **visible slack** — the gap the layout left between the
        // group's edge and the first thing in it. Asking for a button back costs more room than
        // giving one up released, so the two thresholds cannot meet and a drag across the boundary
        // cannot strobe.
        if over == 0 && shown_now < count {
            let first = self.shown_span().map_or(left, |(start, _)| start);
            let slack = first - left;
            let widest = self
                .strip()
                .base()
                .children
                .iter()
                .filter(|c| !c.base().style.layout.hidden)
                .map(|c| c.base().bounds.size.w)
                .fold(0.0_f64, f64::max);
            if widest > 0.0
                && slack
                    > widest
                        + f64::from(metrics().button_group.sticky_margin.resolve(self.base.font))
            {
                fits += 1;
            }
        }

        if fits != shown_now || !self.applied.get() {
            self.applied.set(true);
            self.shown.set(fits);
            self.apply_words();
            self.base.mark_needs_paint();
            // The row now holds different buttons, so it must be placed again before it is drawn —
            // the engine settles it in this same pass. Without it the row was painted once with the
            // arrangement this line just replaced, which is the flash a caller kept seeing on every
            // rebuild and could do nothing about.
            self.base.mark_needs_layout();
        }
    }
}

/// Half a pixel: a right edge exactly on the boundary is inside it, and rounding must not read as
/// overflow.
// syntax-ok: a rounding tolerance, not a size
const EPS: f64 = 0.5;

impl ButtonGroup {
    /// The group **is** the strip that arranges the buttons — they are its own children.
    ///
    /// Named `strip` rather than `row`: `row` is CSS's `grid-row` on every widget
    /// ([`Flex::row`](crate::widgets::Flex::row)), and a private accessor should not take a word
    /// the whole library uses.
    fn strip(&self) -> &dyn Component {
        self
    }
    /// **What the ⋮ and its menu ask of the group, acted on the frame after they ask.** Opened: a
    /// menu built from the buttons as they are then — each row's words its button's accessible
    /// name (`Component::text_summary`), the one way any widget says what it says. A row chosen:
    /// that button pressed, as a click on the button itself — the same click the mouse and Enter
    /// deliver, so a collapsed button does exactly what it does on screen.
    fn on_menu(
        mut self,
        open: Signal<Option<crate::component::Event>>,
        chosen: Signal<Option<usize>>,
    ) -> Self {
        self.base.on_change(
            move || open.get(),
            move |group: &mut Self, at| {
                let Some(at) = at else { return };
                open.set(None);
                let rows = group
                    .buttons()
                    .map(|button| {
                        (
                            button.text_summary().unwrap_or_default(),
                            button.glyph_summary(),
                        )
                    })
                    .collect::<Vec<_>>();
                overflow_menu(&rows, group.shown.get_untracked(), chosen).show(&at);
            },
        );
        self.base.on_change(
            move || chosen.get(),
            move |group: &mut Self, index| {
                let Some(at) = index.and_then(|index| group.button_index(index)) else {
                    return;
                };
                chosen.set(None);
                let _ = crate::component::click(group.strip_mut(), &[at]);
            },
        );
        self
    }

    fn strip_mut(&mut self) -> &mut dyn Component {
        self
    }

    /// **The buttons, in the order they were added** — every child but the ⋮.
    fn buttons(&self) -> impl Iterator<Item = &crate::WidgetModel> {
        self.base.children.iter().filter(|c| !is_trigger(c))
    }
    /// Where the `nth` button sits among the children — the path a click to it takes.
    fn button_index(&self, nth: usize) -> Option<usize> {
        self.base
            .children
            .iter()
            .enumerate()
            .filter(|(_, c)| !is_trigger(c))
            .nth(nth)
            .map(|(at, _)| at)
    }
    /// **How far the row the layout drew reaches** — the left edge of its first shown control and
    /// the right edge of its last, read off the boxes it placed, whatever order they were added in.
    fn shown_span(&self) -> Option<(f64, f64)> {
        self.base
            .children
            .iter()
            .map(|c| c.base())
            .filter(|b| !b.style.layout.hidden && b.bounds.size.w > 0.0)
            .map(|b| (b.bounds.loc.x, b.bounds.loc.x + b.bounds.size.w))
            .reduce(|(l0, r0), (l1, r1)| (l0.min(l1), r0.max(r1)))
    }

    /// **Whether the buttons show their words, once some have gone into the menu** — the buttons
    /// and the ⋮ follow `shown` themselves; this is the one part of the decision that depends on it.
    fn apply_words(&mut self) {
        let count = self.buttons.get_untracked();
        let shown = self.shown.get_untracked().min(count);
        let words = match self.display {
            Display::Full => true,
            Display::IconOnly => false,
            // A button with no icon has nothing to fall back to, so words stay: dropping them
            // would leave an empty box.
            Display::Auto => shown == count && self.buttons().all(|b| b.glyph_summary().is_some()),
        };
        if self.words.get_untracked() != words {
            self.words.set(words);
        }
    }
}

impl StyleExt for ButtonGroup {}

//! [`Select`] — a single-select dropdown whose options are [`Choice`](crate::widgets::Choice) children.
//!
//! The first consumer of the overlay layer: while open, its option list paints in the scene's
//! **overlay layer** (on top of everything) and it reports
//! [`overlay_active`](crate::component::Component::overlay_active) so the host routes input to it first — letting it
//! capture clicks on rows that fall outside its own layout bounds.
//!
//! # Composed, not hand-drawn
//! The options are **child components** ([`Choice`](crate::widgets::Choice)), so an option can be anything — a word, an
//! icon + a label, a two-line row with a [`Badge`](super::Badge). `Select` owns only the *chrome*:
//! the trigger box, the chevron, the panel, the keyboard cursor, the scrollbar. Each row draws
//! itself.
//!
//! The trigger shows the chosen option **itself**, icon and all. The option lives in the list — a
//! component is laid out in exactly one place — so the trigger draws an *image* of its content with
//! [`PaintCx::with_translate`](crate::component::PaintCx::with_translate), translated from the list
//! into the trigger. The row's chrome is not echoed: the trigger's own box is its chrome.
//!
//! # Where the rows live
//! The options are the children of a [`ScrollRegion`](super::ScrollRegion) — the control's `list`
//! part — inside a light [`Overlay`](super::Overlay) that stays in the control's own flow
//! ([`in_flow`](super::Overlay::in_flow)) for its width only. That is where the control's width
//! comes from: it is as wide as its widest option. Its height is its own, as a native `<select>`'s
//! is: one line (`1lh`) plus its padding and border, whatever the options hold. The chosen option
//! is drawn in the trigger's value slot, one line tall; an option taller than a line is cut there.
//! The overlay hangs the list from the trigger once layout is final
//! ([`anchored_to`](super::Overlay::anchored_to)) — below, flipped above when there is no room —
//! draws its frame on the overlay layer, and leaves the keyboard with the control. The list shows
//! [`visible_children`](super::ScrollRegion::visible_children) rows and scrolls the rest itself;
//! closed, the overlay keeps its box in the flow.
//!
//! > **bounds === what is drawn === what is clickable.**
//!
//! The row a press picks is the row the library marks hovered — the list never measures where the
//! pointer is, and never does row arithmetic — so what the user clicks and what they see can never
//! disagree, whatever the rows contain and however tall they are.
//!
//! Selecting emits `Action::value("select-change", SignalData::Usize(index))`. Honors
//! [`BaseFields::disabled`](crate::component::Base).
//!
//! **Open-list navigation is host-configured, not hardcoded** (`widget-keys-config`),
//! shared with [`ContextMenu`](super::ContextMenu)/[`CommandPalette`](super::CommandPalette):
//! while open the widget is an overlay and responds to the semantic [`Event::Widget`](crate::component::Event::Widget) intents
//! `MenuUp`/`MenuDown` (move the cursor), `Activate` (commit), `Dismiss` (close) — the host
//! resolves the configurable `[keys.widgets]` keys (defaults ↑/`Ctrl+k`, ↓/`Ctrl+j`, Enter,
//! Esc) into it. Only the **closed** trigger keeps raw activation keys (Enter / Space / ↓ open
//! the list), delivered to the focused widget like a button.

use crate::action::Action;
use crate::builders::LayoutExt;
use crate::component::Base;
use heca_core::layout::Size;
use heca_reactive::{Signal, SignalGet, SignalUpdate};

mod builders;
mod component;

/// The trigger's resting halo radius.
// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.
/// **The open list's halo, as multipliers of the theme's glow** — at the default theme the 16 px,
/// 0.1 halo it has always had (the theme's glow is 10 px at 0.55). Per-widget glow, intended.
/// The open list's halo, as shares of the theme's glow — `widgets.select.list_glow` and
/// `list_glow_strength`.
fn list_glow() -> crate::widgets::PanelGlow {
    let m = &crate::layout::metrics().select;
    crate::widgets::PanelGlow::new(m.list_glow, m.list_glow_strength)
}
/// Max option rows shown at once; longer lists scroll with a scrollbar.
const MAX_VISIBLE: usize = 6;
/// The open list's name among the control's parts.
const LIST_AREA: &str = "list";
/// The trigger's value slot — the box the chosen option is drawn in — among the control's parts.
const VALUE_AREA: &str = "value";

/// A single-select dropdown over [`Choice`](crate::widgets::Choice) options.
///
/// ```ignore
/// // Sugar — plain text options (each becomes a `Choice::labeled(text, text)`).
/// Select::new(["LOW", "MEDIUM", "HIGH"]).selected(1).on_change(|a| { /* … */ })
///
/// // Composed — an option is a value plus any content.
/// Select::empty()
///     .option(Choice::new("low").child(Flex::row()
///         .child(Icon::new(Glyph::Circle))
///         .child(Label::new("LOW"))))
///     .option(Choice::new("high").child(Flex::row()
///         .child(Icon::new(Glyph::Warning))
///         .child(Label::new("HIGH"))))
/// ```
pub struct Select {
    base: Base,
    /// Selected-state signal of each option row, captured when the [`Choice`](crate::widgets::Choice) is added (the rows
    /// are `crate::WidgetModel` afterwards, so their type — and this signal — is out of reach).
    /// Keeping the signals is what lets the control flip a row's selection **in place**, with no
    /// rebuild.
    option_states: Vec<Signal<bool>>,
    /// Selected index, exposed reactively via [`state`](Select::state).
    selected: Signal<usize>,
    /// Whether the dropdown is open — what the list's layer follows.
    open: Signal<bool>,
    /// Cursor-state signal of each option row, captured like `option_states`: the control moves one
    /// cursor over its options, and the option under it draws it.
    option_cursors: Vec<Signal<bool>>,
    /// The cursor row while open (keyboard/hover).
    highlight: usize,
    /// Whether the keyboard moved the cursor last — only then does the list scroll to it (what the
    /// pointer is on is already in view).
    by_keyboard: Signal<bool>,
    /// Rows shown at once while open — capped to what fits in the viewport. The list's
    /// [`visible_children`](crate::widgets::ScrollRegion::visible_children).
    vis_rows: Signal<usize>,
    /// **Where the trigger is on screen**, handed to the list's layer once layout is final, so
    /// the list hangs from it — below, flipped above when there is no room — wherever the control
    /// was scrolled to.
    trigger: Signal<heca_core::layout::Rectangle>,
    /// Each row's **measured** height, captured post-layout (`on_layout`) while the bounds are
    /// still at their natural, engine-computed values. How many rows fit when the list opens is
    /// worked out from these, so a two-line option counts as the room it takes.
    natural_h: Vec<f64>,
    /// How many options it has — what its least width follows (an empty select still has one).
    options: Signal<usize>,
    on_change: Option<Box<dyn Fn(Action)>>,
}

impl Select {
    /// The open list — a [`ScrollRegion`](crate::widgets::ScrollRegion) holding the options as a
    /// column the engine lays out — found by name.
    fn list(&self) -> Option<&Base> {
        crate::component::area(self, LIST_AREA).map(|c| c.base())
    }

    fn list_mut(&mut self) -> Option<&mut crate::WidgetModel> {
        crate::component::area_slot(&mut self.base, LIST_AREA)
    }

    /// Whether the list is open.
    fn is_open(&self) -> bool {
        self.open.get_untracked()
    }

    /// The option rows, in order.
    fn rows(&self) -> &[crate::WidgetModel] {
        self.list().map_or(&[], |list| list.children.as_slice())
    }

    /// Number of options.
    fn count(&self) -> usize {
        self.rows().len()
    }

    /// Push the selection down into the options: while the list is **open**, exactly one row carries
    /// the selected state, and it tints its own content (accent) through the [`Choice`](crate::widgets::Choice).
    ///
    /// While it is **closed** no option is "selected" in that sense: the chosen one is standing in
    /// the trigger, where the trigger's own box is the chrome — a selection pill drawn *inside* it
    /// would be a box in a box. So it renders in the plain content color, exactly as the trigger's
    /// label always has.
    ///
    /// Cheap and idempotent — it writes only on a real change, so every path that could have moved
    /// the selection (or opened/closed the list) can just call it.
    fn sync_option_states(&self) {
        let selected = self.selected.get_untracked();
        let set = |signal: &Signal<bool>, want: bool| {
            if signal.get_untracked() != want {
                signal.set(want);
            }
        };
        let open = self.is_open();
        for (i, state) in self.option_states.iter().enumerate() {
            set(state, open && i == selected);
        }
        for (i, cursor) in self.option_cursors.iter().enumerate() {
            set(cursor, open && i == self.highlight);
        }
    }
}

impl LayoutExt for Select {}

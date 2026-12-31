//! [`KeyHint`] — a **generic keyboard-hint overlay** for any actionable component.
//!
//! Many chrome interactions are *keyboard-centric picks*: a prefix (move / swap /
//! focus-select, a jump mode, a command palette) lights up **letters over the
//! things you can act on**, and you press the letter to choose one. That overlay
//! is the same everywhere — a glowing keycap drawn on top of a target — so it
//! lives here as a reusable wrapper rather than being baked into any one widget
//! (rail icon cells, content-area panes, list rows, palette items all reuse it).
//!
//! `KeyHint` has **no box of its own** (`display: contents`): it isn't focusable, what it holds
//! is laid out in its parent, and it routes events/ticks straight through (the default
//! [`Component`] container behaviour), so the wrapped widgets stay clickable/focusable exactly as
//! before.
//! It only *carries a letter*: while the host-owned [`Signal<Option<String>>`] it is bound to
//! ([`hint`](KeyHint::hint)) is `Some`, the framework draws that text as a keycap where its
//! [`hint_position`](crate::builders::HintExt::hint_position) says — over what it holds, or
//! beside it; when `None`, nothing extra is drawn. Because the signal is written by the **host**,
//! mouse, keyboard, and RPC all drive it identically (the chrome plan's read-via-signals /
//! write-via-actions rule) — matching `heca`'s existing `candidates` flow.
//!
//! The keycap drawing lives in [`keycap`], and where a letter lands over a target — plus the
//! universal [`paint_hint_label`] painter called for every widget — in [`placement`].

use crate::builders::{Parent, StyleExt};
use crate::component::{Base, Component};
use heca_reactive::Signal;

mod keycap;
mod placement;

pub use keycap::{
    KeyCap, KeycapVariant, keycap_size, keycap_size_nf, paint_keycap, paint_keycap_nf,
};
pub(crate) use placement::paint_hint_label;
pub use placement::{HintPosition, HintStyle};

/// A wrapper with no box of its own that carries a hint letter on behalf of a **region** — a group
/// of widgets, or something that is not a widget you can put a builder on.
///
/// It no longer *draws* the letter: [`paint_child`](crate::paint_child) does that for
/// every widget carrying one, so a widget can be pickable on its own and this is a decorator you
/// reach for when there is nothing to hang the declaration on.
pub struct KeyHint {
    base: Base,
}

impl Default for KeyHint {
    fn default() -> Self {
        Self::new()
    }
}

#[heca_grid_ui_macros::props]
impl KeyHint {
    // `on_hint` and the cap's knobs (`hint_position`, `hint_outside`, `hint_offset`, `hint_size`,
    // `hint_color`) are **not here**: they are on every widget, this one included, through
    // [`HintExt`](crate::builders::HintExt) — one spelling, one writer per field. A
    // `KeyHint::new().child(row).on_hint(…)` call works as it always did, and a widget that can
    // carry the declaration itself is not wrapped to say what a pick does to it.
    //
    // Having `on_hint` here put the two facts about a target on two different nodes: a row named
    // itself and the wrapper around it carried the pick, while a mounted dock named itself outside
    // and declared the pick within. Which one was on top depended on how the tree was built, so the
    // code matching a letter to an action had to search both up and down — and searching one way
    // only is why sidebar letters kept failing with no error.

    /// Create a hint region. Attach its content with `.child(..)`.
    pub fn new() -> Self {
        Self {
            base: Base::new().contents(),
        }
    }

    /// Bind the **host-owned** hint signal. The app sets `Some(letter)` when a
    /// pick/jump mode opens (from key **or** RPC) and clears it on exit.
    #[heca_grid_ui_macros::host_only("bound to a live host signal, which static data cannot drive")]
    pub fn hint(mut self, hint: Signal<Option<String>>) -> Self {
        self.base.hint_label = hint;
        self
    }
}

impl Component for KeyHint {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl StyleExt for KeyHint {}
impl Parent for KeyHint {}

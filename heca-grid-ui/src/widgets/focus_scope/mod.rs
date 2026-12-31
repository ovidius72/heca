//! [`FocusScope`] — a **keyboard focus scope** for a whole component subtree: it outlines itself
//! while the keyboard is anywhere inside it.
//!
//! Every focusable *control* in the library already draws its own ring ([`Button`](super::Button),
//! [`Row`](super::Row), [`IconButton`](super::IconButton) …): they own their focus, so they own the
//! affordance. What has no owner is the case where the thing that holds keyboard focus is **a whole
//! area** rather than a control — a sidebar container that the scroll keys act on, a panel a mode
//! is aimed at. The focus is not any single widget's: it belongs to the subtree.
//!
//! So `FocusScope` is a wrapper with no box of its own (`display: contents`) that asks the tree one
//! question, the one CSS calls `:focus-within` ([`contains_keyboard`](crate::contains_keyboard)):
//! *is the keyboard anywhere in me?* While it is, it draws the theme's focus ring around the area
//! its children cover
//! — [`PaintCx::focus_ring`], the `focus_ring` colour (or the accent shifted toward `foreground`)
//! at `focus_border_width`, offset outside the bounds like a CSS `outline`. A theme that turns
//! focus outlines off (`show_focus_border = false`) turns this one off too, deliberately: the
//! affordance is the theme's call, not each caller's.
//!
//! **There is no flag to set.** The ring reads the tree, and the tree is where keyboard focus
//! lives, so the ring cannot say "the keys come here" while the keys go elsewhere. A host moves the
//! keyboard into a region the way it moves it anywhere (`focus_scope`, a press, Tab) and the ring
//! follows. It is not focusable itself, and pointer events, ticks, layout and paint pass straight
//! through, so the wrapped subtree behaves exactly as it did unwrapped.
//!
//! **The pointer is never gated.** Clicking, dragging, hovering and the wheel reach the scope
//! exactly as before. (`tests/pointer_delivery.rs` holds this to the whole pointer set.)
//!
//! ```ignore
//! // Wrap an area; it outlines itself whenever the keyboard is inside it.
//! let framed = FocusScope::new().child(my_container);
//! ```

use crate::builders::{Parent, StyleExt};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};

/// A wrapper with no box of its own (`display: contents`) that outlines what it holds while the
/// keyboard is anywhere inside it.
pub struct FocusScope {
    base: Base,
    /// Outline colour override; otherwise the theme's effective focus ring.
    color: Option<Color>,
}

impl Default for FocusScope {
    fn default() -> Self {
        Self::new()
    }
}

#[heca_grid_ui_macros::props]
impl FocusScope {
    /// Outline the subtree attached with `.child(..)` while the keyboard is anywhere inside.
    pub fn new() -> Self {
        let mut base = Base::container()
            .contents()
            .radius(heca_theme::RadiusToken::CONTROL);
        // CSS `:focus-within`: the ring is drawn again whenever the keyboard moves, and asks at
        // paint whether it is inside (the library follows it).
        base.repaint_on(crate::focus::keyboard_moved());
        Self { base, color: None }
    }

    /// Override the outline colour (default: the theme's effective focus ring). Lets a host mark a
    /// different *kind* of focus distinctly while keeping `FocusScope` itself target-agnostic.
    #[heca_grid_ui_macros::prop]
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }

    /// **Keep the keyboard here, never on a control inside** — for an area with its own cursor,
    /// whose keys (`Enter`, `j`/`k`) act on that cursor. Clicking a row still clicks it; the keys
    /// that follow still come to the area.
    #[heca_grid_ui_macros::prop]
    pub fn keeps_keyboard(mut self, keeps: bool) -> Self {
        self.base.keeps_keyboard = keeps;
        self
    }
}

impl Component for FocusScope {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// The ring, over the wrapped child.
    fn paint_over(&self, cx: &mut PaintCx) {
        if !crate::focus::contains_keyboard(self) {
            return;
        }
        // Whether focus outlines are drawn at all is the theme's decision, exactly as it is for
        // every control's ring — so a theme cannot end up with rings on its buttons and none here,
        // or the other way round.
        if !cx.theme().colors.show_focus_border {
            return;
        }
        let ring = self
            .color
            .unwrap_or_else(|| cx.theme().colors.effective_focus_ring());
        cx.focus_ring(self.base.bounds, ring, self.base.corner(cx.theme()));
    }
}

impl StyleExt for FocusScope {}
impl Parent for FocusScope {}

#[cfg(test)]
mod tests;

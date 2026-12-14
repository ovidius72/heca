//! Identity, input eligibility and keyboard focus.

use super::*;

impl Base {
    /// **One Tab stop for the whole control** — focus never descends into what it composes (a
    /// row's label and slots), declared once on the control's own base.
    ///
    /// ```ignore
    /// let base = Base::new().focus_barrier(true).child([leading, label, trailing]);
    /// ```
    pub fn focus_barrier(mut self, on: bool) -> Self {
        self.focus_barrier = on;
        self
    }

    /// **Whether the keyboard stops on it** — HTML `tabindex="0"`: Tab and a click give it the
    /// keyboard while it is enabled. A control that listens to a click is one already (the click
    /// door says so); a widget that takes the keyboard of its own — a text field, a tab strip, a
    /// terminal, a button with nothing wired to it yet, as a `<button>` is — declares it here.
    ///
    /// ```ignore
    /// let base = Base::new().tab_stop(true);
    /// ```
    pub fn tab_stop(mut self, stop: bool) -> Self {
        self.set_tab_stop(stop);
        self
    }

    /// The one writer of whether the keyboard stops on it: [`tab_stop`](Self::tab_stop), and the
    /// click door for a control that listens to a click.
    pub(crate) fn set_tab_stop(&mut self, stop: bool) {
        self.focusable = stop;
    }

    /// **Whether it is ringed while the keyboard has it** — CSS `:focus-visible`'s outline, on by
    /// default for every focusable widget. `false` is CSS `outline: none`, for a surface that shows
    /// where the keyboard is its own way (a dialog, a terminal, a grid with a cursor).
    ///
    /// ```ignore
    /// let base = Base::new().focus_ring(false);
    /// ```
    pub fn focus_ring(mut self, ring: bool) -> Self {
        self.focus_ring = ring;
        self
    }

    /// **It is a control** — a button, a row, a switch: one keyboard stop and one click target as
    /// soon as something listens to its click, with a control's hover and press layer. Declared
    /// once, in the control's constructor.
    ///
    /// ```ignore
    /// let base = Base::new().control(true);
    /// ```
    pub fn control(mut self, control: bool) -> Self {
        self.control = control;
        self
    }

    /// **Whether the control takes the press for its whole box** (`true` by default) — `false` for
    /// a control that holds controls of its own, so their press stays theirs.
    ///
    /// ```ignore
    /// let base = Base::new().control(true).whole_press(false);   // a card with its own buttons
    /// ```
    pub fn whole_press(mut self, whole: bool) -> Self {
        self.whole_press = whole;
        self
    }

    /// Whether it declared itself a [`control`](Self::control).
    pub fn is_control(&self) -> bool {
        self.control
    }

    /// Whether, as a control, it takes the press for its whole box.
    pub fn takes_whole_press(&self) -> bool {
        self.control && self.whole_press
    }

    /// **Whether a use reaches it** — HTML's rule that a disabled element is not used: no click of
    /// any button, no run of them, no press from a key or a pick letter. The one place the rule is
    /// written; every door that uses a widget asks it.
    ///
    /// It is not "is there anything to press": that is
    /// [`activatable`](crate::component::BaseFields::activatable), asked
    /// beside it only where a press is made up (a key or a pick pressing a control). Kept apart on
    /// purpose — a control that listens only to a right or a triple click is never activatable, yet
    /// an enabled one is used.
    pub fn usable(&self) -> bool {
        !self.disabled.get_untracked()
    }

    /// **Does this widget declare anything the pointer could mean on it?** A handler, a focus
    /// stop, a drag or drop role, a cursor, a tooltip, a menu, a hint, or something painted (fill,
    /// border, glow). A box with none of these is layout only: where no child is, nothing is under
    /// the pointer but whatever is behind it.
    pub fn answers_pointer(&self) -> bool {
        let v = &self.style.visual;
        self.handlers.is_some()
            || self.focusable
            || self.draggable
            || self.drop_target
            || self.cursor.is_some()
            || self.tooltip.is_some()
            || self.context_menu.is_some()
            || self.hint.is_some()
            || v.fill.is_some()
            || v.border.is_some()
            || v.glow.is_some()
    }

    /// **The name this widget declares itself by** — its
    /// [`key`](crate::component::BaseFields::key), or its
    /// [`scope_key`](crate::component::BaseFields::scope_key) when it names a region rather than a
    /// row.
    ///
    /// The two fields stay separate for the reasons given on each: one says *which row*, the other
    /// *which region containing rows*, and only the first is a steppable cursor stop. But both are
    /// a name the widget chose about itself, so **everything that names a widget asks here** and
    /// they cannot disagree.
    ///
    /// This exists because they did disagree. [`nav::identity_of`](crate::nav::identity_of) read
    /// only `key`, so a dock — which declares itself with `scope_key` — contributed nothing to its
    /// children's names. Two docks holding the same rows produced two sets of identical identities,
    /// and anything keyed on identity silently addressed the wrong one: a remembered hint letter
    /// bounced between the two copies on every opening, and each dock's own name fell back to its
    /// decorative drag grip and shifted whenever a row was added.
    pub fn identity(&self) -> Option<&str> {
        self.key.as_deref().or(self.scope_key.as_deref())
    }

    /// **Does this widget answer to `name`?** Either declaration counts, so a container can be
    /// addressed by the region name it published without also inventing a row key.
    ///
    /// The lookup twin of [`identity`](Self::identity): that one asks what a widget is *called*,
    /// this one asks whether a given name reaches it. Both live here so no caller writes the
    /// `key`-or-`scope_key` test by hand and drifts from the other.
    pub fn answers_to(&self, name: &str) -> bool {
        self.key.as_deref() == Some(name) || self.scope_key.as_deref() == Some(name)
    }

    /// Whether the pointer is over this widget **or a descendant** — the CSS `:hover` rule.
    ///
    /// Read this instead of testing `bounds.contains(pos)`: the router already resolved which
    /// widget the pointer is over, including which one is on top and what is clipped away, and a
    /// private copy of the test cannot know either.
    pub fn hovered(&self) -> bool {
        self.pointer.is_hovered()
    }

    /// Whether the keyboard **focus ring** should draw: focused AND the focus is
    /// keyboard-driven ([`focus_visible`](crate::component::BaseFields::focus_visible)) — CSS
    /// `:focus-visible` semantics. A mouse click focuses a widget (so Enter/Space
    /// work, the caret shows, …) but sets `focus_visible = false`, so pointer
    /// users are not ringed; Tab/arrow navigation sets it `true` and the ring
    /// appears. Every widget gates its ring paint on this single definition
    /// (plus the theme's `show_focus_border` and its own disabled check).
    pub fn shows_focus_ring(&self) -> bool {
        self.focused_by_keyboard()
    }

    /// **Did this widget's focus arrive from the keyboard?** — `focused && focus_visible`, CSS
    /// `:focus-visible` semantics, and the one definition of that question.
    ///
    /// Two things read it, for the same reason, and neither should re-derive it:
    ///
    /// - [`shows_focus_ring`](Self::shows_focus_ring) — a click focuses without ringing.
    /// - [`wants_visible`](Self::wants_visible) — **pointing at something never scrolls it.**
    ///   A reveal exists to bring into view what the user cannot see, which is the keyboard's
    ///   case; what the mouse is on is visible by definition, and scrolling it moves it out from
    ///   under the pointer that asked. Clicking a row inside a scrolled region used to focus it,
    ///   which asked for a reveal, which centred it — so the first click only scrolled and the
    ///   second one did what you meant.
    pub fn focused_by_keyboard(&self) -> bool {
        self.focused.get_untracked() && self.focus_visible.get_untracked()
    }
}

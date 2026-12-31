//! Visibility, reveal requests and the lifetime of an open surface.

use super::*;

#[derive(PartialEq)]
struct OnClose;

impl Base {
    /// **Kept in view while `cursor` is true**, as well as while the keyboard has it — CSS
    /// `scrollIntoView` for the item a list's cursor is on, or the field a caret is in. The
    /// scrolling region around it follows.
    ///
    /// ```ignore
    /// let base = Base::new().reveal_while(nav);
    /// ```
    pub fn reveal_while(mut self, cursor: Signal<bool>) -> Self {
        self.reveal_while = Some(cursor);
        self
    }

    /// **Whether it asks to be kept in view now** — the keyboard on it, or its
    /// [`reveal_while`](Self::reveal_while) cursor, and its
    /// [`reveal_when`](crate::builders::FocusExt::reveal_when) allowing it. An open layer is never
    /// looked into for this: what a dialog holds is brought into view by its own scrolling.
    pub fn wants_visible(&self) -> bool {
        let cursor =
            self.focused_by_keyboard() || self.reveal_while.is_some_and(|on| on.get_untracked());
        let gate = self.reveal_gate.or(self.reveal_allowed);
        cursor && gate.is_none_or(|on| on.get_untracked())
    }

    /// **Show or hide this widget — the one way to do it.**
    ///
    /// `hidden` is the engine's `display: none`: the widget leaves the layout entirely, and
    /// everything after it moves. So flipping it is a **layout** change, not a paint one, and this
    /// asks for the pass that re-places the siblings — which is why nothing should ever write
    /// `style.layout.hidden` directly. Writing it by hand is how a dock's rows ended up painted on
    /// top of each other and a sidebar row stayed collapsed with its content already arrived: the
    /// value was right and nobody had moved anything.
    ///
    /// **It only asks when the value actually changes.** That is what makes it safe to call from
    /// `remeasure`, which runs *inside* the layout pass: re-applying the same state there marks
    /// nothing, so a widget that syncs itself every pass cannot request one every pass.
    /// **Bring `hidden` in line with the value it follows**, if it was given a changing one
    /// ([`hidden`](crate::builders::PresenceExt::hidden)). Run by the layout pass on every node, so
    /// the frame in which the value changed also lays the widget in or out.
    pub(crate) fn apply_hidden_value(&mut self) {
        let authored = self.hidden_value.as_ref().map(|hidden| hidden.now());
        // `:empty` is asked after the children that follow a value are in step, so a list that
        // just emptied takes its holder out on the same pass.
        if self.hidden_while_empty {
            self.set_hidden(authored.unwrap_or(false) || self.holds_nothing());
        } else if let Some(hidden) = authored {
            self.set_hidden(hidden);
        }
    }

    /// **Whether it holds nothing to show**: no children, or only parts that are themselves
    /// empty while empty — a row whose one part is a slot nobody filled is as empty as a row with
    /// no part at all. Read off the tree as it stands, so it is right on the pass that asks.
    fn holds_nothing(&self) -> bool {
        self.children.iter().all(|child| {
            let part = child.base();
            part.hidden_while_empty && part.holds_nothing()
        })
    }

    /// **Out of the layout while it holds no children** — what
    /// [`hidden_while_empty`](crate::builders::PresenceExt::hidden_while_empty) says, for a node
    /// already built and boxed (a description's prop).
    pub fn set_hidden_while_empty(&mut self, on: bool) {
        self.hidden_while_empty = on;
        self.mark_needs_layout();
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        if self.style.layout.hidden != hidden {
            self.style.layout.hidden = hidden;
            // **Coming back, it has no box yet.** A hidden widget is `display: none`, so the layout
            // gives it a zero rect at the origin; revealing it does not undo that, and the bounds
            // it still carries say it is a nothing in the window's top-left corner. Most of a
            // widget draws from those bounds and so draws nothing — but an icon is a glyph at the
            // font's size, drawn wherever its box says it is, so a revealed button put its icon in
            // the corner of the screen for the frame before the next layout reached it. During a
            // drag that is continuous, and it is red when the button is a destructive one.
            //
            // Clearing the layout node says the truth — nothing has placed this yet — and
            // [`paint_child`](crate::paint_child) already declines to draw what has never been
            // placed. The layout this same call asks for supplies the box, and it draws from then
            // on. One rule, rather than every widget learning to distrust its own bounds.
            if !hidden {
                self.node = None;
            }
            self.mark_needs_layout();
        }
    }

    /// **Declare it in or out of the layout while it is being built** — the
    /// [`hidden`](crate::builders::PresenceExt::hidden) builder. Building asks for nothing: the
    /// widget is laid out with its tree, so a widget that was never placed asks for no frame. One
    /// already placed is changed as [`set_hidden`](Self::set_hidden) changes it.
    pub(crate) fn declare_hidden(&mut self, hidden: bool) {
        if self.node.is_some() {
            self.set_hidden(hidden);
        } else if self.style.layout.hidden != hidden {
            self.style.layout.hidden = hidden;
            self.needs_layout.set(true);
        }
    }

    /// Whether this widget is out of the layout entirely (`display: none`).
    pub fn is_hidden(&self) -> bool {
        self.style.layout.hidden
    }

    /// Before placement, an ancestor may already be hidden by this frame's input.
    pub(crate) fn hidden_before_layout(&self) -> bool {
        self.is_hidden()
            || self
                .hidden_value
                .as_ref()
                .is_some_and(|hidden| hidden.now_untracked())
    }

    /// Hidden, or with no box of its own and every child out of the layout.
    pub(crate) fn hidden_in_layout(&self) -> bool {
        self.is_hidden()
            || (self.is_contents()
                && !self.children.is_empty()
                && self
                    .children
                    .iter()
                    .all(|child| child.base().hidden_in_layout()))
    }

    /// What the open flag said since the last frame, taken so it is acted on once.
    pub(crate) fn take_open_due(&self) -> Option<bool> {
        self.open_due.as_ref().and_then(|due| due.take())
    }

    pub(crate) fn set_on_close(&mut self, on_close: impl Fn() + 'static) {
        self.stop_following(&OnClose);
        self.on_close = Some(std::rc::Rc::new(on_close));
        self.on_close_wired = false;
    }

    /// Start listening after the first tick, or replace the listener after its source changes.
    pub(super) fn wire_on_close(&mut self, previous_open: Option<bool>) {
        let Some(on_close) = self.on_close.clone() else {
            return;
        };
        self.on_close_wired = true;
        let open = self.open;
        self.follow_as(OnClose, move || {
            heca_reactive::create_effect(move |was: Option<bool>| {
                let now = heca_reactive::SignalGet::get(&open);
                if was.or(previous_open) == Some(true) && !now {
                    heca_reactive::untrack(|| on_close());
                }
                now
            });
        });
    }

    /// Advance this widget's presentation while shown, and finish an outstanding exit even if
    /// the widget has been hidden. The frame walk also checks the visibility of its ancestors.
    ///
    /// An exit holds the surface on screen while it plays: [`Component::close`] leaves `visible`
    /// **true** so the frames can be drawn, and something has to take it down when the gesture
    /// ends. Nothing did. A surface with an exit animation therefore stayed `visible` forever after
    /// its first close — inert and invisible to the eye, but still up as far as every walk over the
    /// tree was concerned.
    ///
    /// What that cost: the exposé's cards kept being offered letters by `prefix+/` after it had
    /// been opened once and closed — a full-window target sitting over everything you could
    /// actually see.
    ///
    /// It lives beside `close` because it is the other half of that rule, and splitting them is
    /// how they came to disagree: two widgets had hand-written `presence.tick` and neither ended
    /// the exit, which is a rule in two call sites and therefore in the wrong place.
    pub fn tick_presence(&mut self, dt: f32) -> bool {
        self.tick_presence_shown(dt, self.visible.get_untracked() && !self.is_hidden())
    }

    pub(crate) fn tick_presence_shown(&mut self, dt: f32, shown: bool) -> bool {
        // A widget that follows a host signal for focus catches up here, once a frame, for every
        // widget — see [`Base::follow_focus`].
        self.sync_focus_follow();
        if !self.on_close_wired {
            self.wire_on_close(None);
        }
        // Background work this widget shows has finished ([`layout_wake`](Self::layout_wake)).
        if self
            .arrived
            .as_ref()
            .is_some_and(|arrived| arrived.swap(false, std::sync::atomic::Ordering::AcqRel))
        {
            self.mark_needs_layout();
        }
        let previous_frame = self.presence.frame();
        // A hidden subtree has no presentation work. An outstanding exit must still finish
        // so its owner can unmount it, even if an ancestor disappeared in the meantime.
        let animating = (shown || self.presence.is_leaving()) && self.presence.tick(dt);
        // **Exactly the frame an exit ends.** Asked of the presence rather than inferred from
        // "not open and not leaving", which is also true of a widget that was never up — and which
        // hid the whole tree on the first tick when it was tried that way.
        let finished_exit = self.presence.take_finished_exit();
        if previous_frame != self.presence.frame() || finished_exit {
            // A moving surface must invalidate itself even when another widget already
            // supplied a smaller damage region. Include the final frame that removes it.
            self.mark_needs_paint();
        }
        if finished_exit {
            heca_reactive::SignalUpdate::set(&self.visible, false);
        }
        animating
    }
}

//! Shared opening, closing, focus placement and animation lifecycle.

use super::*;

impl Overlay {
    /// Reconcile presentation for both a followed open value and the runtime's surface bridge.
    pub(super) fn change_open(&mut self, open: bool) {
        let was_open = self.base.presence.is_open();
        self.base.open.set(open);
        self.base.presence.follow(open);
        if open && !was_open {
            self.base.visible.set(true);
            self.base.mark_needs_paint();
            self.queue_default_focus();
        } else if !open && was_open {
            self.base.lifetime.pending_surface_focus = false;
            if !self.base.presence.is_leaving() {
                self.base.mark_needs_paint();
            }
        }
    }

    pub(super) fn settle_placement(&mut self) {
        if !std::mem::replace(&mut self.base.lifetime.placed_surface, true) {
            // The first measured and mounted tree reconciles open before it is drawn.
            let open = self.base.take_open_due().unwrap_or_else(|| self.is_open());
            if !open {
                // A surface closed before it was ever drawn has no picture to animate out.
                self.base.presence.assume_open(false);
            } else if !self.base.presence.is_open() {
                self.change_open(true);
            } else if !self.base.lifetime.placed_surface_focus {
                self.queue_default_focus();
            }
        }
        if self.base.lifetime.pending_surface_focus
            && self.base.lifetime.surface_parent_shown
            && self.is_shown()
        {
            self.place_default_focus();
        }
    }

    fn queue_default_focus(&mut self) {
        if self.keyboard && self.default_focus.is_some() {
            self.base.lifetime.pending_surface_focus = true;
            if self.base.lifetime.placed_surface
                && self.base.lifetime.surface_parent_shown
                && self.is_shown()
                && !self.base.hidden_before_layout()
            {
                self.place_default_focus();
            }
        }
    }

    /// Put the keyboard where [`default_focus`](Overlay::default_focus) said, if that control is
    /// there. Goes **through the focus manager**, which is the point: writing the control's
    /// `focused` signal by hand leaves the manager's own position unset, so the next Tab is spent
    /// moving to the first control instead of the next one and the first press appears to do
    /// nothing.
    pub(super) fn place_default_focus(&mut self) {
        self.base.lifetime.pending_surface_focus = false;
        self.base.lifetime.placed_surface_focus = true;
        if !self.keyboard {
            return;
        }
        let Some(name) = self.default_focus.as_deref() else {
            return;
        };
        if let Some(panel) = self.base.child_in_area(super::PANEL_AREA) {
            self.focus.focus_named(panel.as_mut(), name);
        }
    }

    pub(super) fn is_open(&self) -> bool {
        self.base.open.get_untracked()
    }

    /// **Is there still something to draw?** Open, or dismissed and still playing its exit.
    ///
    /// The distinction that makes an animated dismissal possible at all: input follows
    /// [`is_open`](Self::is_open) — a dissolving surface holds nothing, or the map would refuse
    /// every act on the pane it exists to let you choose — while *painting* follows this.
    pub(super) fn is_present(&self) -> bool {
        self.is_open() || self.base.presence.is_leaving()
    }
}

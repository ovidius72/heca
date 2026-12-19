//! Optional semantic feedback on any component.

use crate::{Component, FlashHandle};

/// Bind visual feedback without adding painting, timers or event forwarding to a component.
pub trait FlashExt: Component + Sized {
    /// Bind an idle or shared flash handle. The theme controls its pulses and light strength.
    /// Takes a handle or an `Option` of one: `None` binds nothing, so a part that flashes only
    /// sometimes (a row with a pane to watch) is written in one line.
    ///
    /// Binding does not start or replay a request. [`FlashHandle::clear`] removes only the
    /// feedback, not an arrival or exit declared with [`PresenceExt::animation`](crate::PresenceExt::animation).
    fn flash(mut self, handle: impl Into<Option<FlashHandle>>) -> Self {
        let handle = handle.into();
        if self.base().flash != handle {
            self.base_mut().flash = handle;
            if self.base().node.is_some() {
                self.base().mark_needs_layout();
            }
        }
        self
    }
}

impl<T: Component + Sized> FlashExt for T {}

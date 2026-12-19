//! A live window-space box for geometry consumers. Unlike an offset box it includes scrolling,
//! and unlike painted visibility it still describes a box outside its parent's clip.

use super::Component;
use crate::Rectangle;
use heca_reactive::{ReadSignal, Signal, SignalGet, SignalUpdate};
use std::cell::Cell;

thread_local! { static ASSIGNING: Cell<bool> = const { Cell::new(false) }; }

/// Layout resets children's positions before parents reapply scroll and placement. Do not
/// publish those intermediate shifts; the layout walk publishes the final boxes together.
pub(crate) fn assigning(f: impl FnOnce()) {
    struct Restore<'a>(&'a Cell<bool>, bool);
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            self.0.set(self.1);
        }
    }
    ASSIGNING.with(|state| {
        let _restore = Restore(state, state.replace(true));
        f();
    });
}

pub(crate) fn observe(node: &mut dyn Component) -> ReadSignal<Option<Rectangle>> {
    let shown = node.is_shown();
    node.base_mut().observe_window_box(shown)
}

pub(super) fn shifted(node: &dyn Component) {
    if let Some(box_) = node.base().observed_box.get()
        && !ASSIGNING.get()
    {
        box_.set(node.is_shown().then_some(node.base().bounds));
    }
}

#[derive(Default)]
pub(crate) struct BoxChanges(Vec<(Signal<Option<Rectangle>>, Option<Rectangle>)>);

impl BoxChanges {
    pub(crate) fn record(&mut self, node: &dyn Component) {
        if let Some(&out) = node.base().observed_box.get() {
            let rect = node.is_shown().then_some(node.base().bounds);
            if out.get_untracked() != rect {
                self.0.push((out, rect));
            }
        }
    }

    pub(crate) fn publish(self) {
        if !self.0.is_empty() {
            heca_reactive::batch(|| {
                for (out, rect) in self.0 {
                    out.set(rect);
                }
            });
        }
    }
}

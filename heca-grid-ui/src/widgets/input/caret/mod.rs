//! The caret of an [`Input`](super::Input): shown while the field holds the keyboard and nothing is
//! selected.

use super::content::View;
use crate::component::{Base, Component, PaintCx};
use heca_reactive::SignalGet as _;
use std::{cell::RefCell, rc::Rc};

pub(super) struct Caret {
    base: Base,
    view: Rc<RefCell<View>>,
}
impl Caret {
    /// A caret drawn from the field's shared `view`.
    pub(super) fn new(view: Rc<RefCell<View>>) -> Self {
        // In view while the field holds the keyboard, as the field's own focus ring would be.
        let focused = view.borrow().focused;
        Self {
            base: Base::new().reveal_while(focused),
            view,
        }
    }
}

impl Component for Caret {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn paint(&self, cx: &mut PaintCx) {
        let view = self.view.borrow();
        if view.focused.get_untracked() && view.caret.get() > 0.5 && view.selection().is_none() {
            cx.fill(self.base.bounds, cx.accent());
        }
    }
}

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
        Self {
            base: Base::new(),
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
    fn wants_visible(&self) -> bool {
        self.view.borrow().focused.get_untracked()
    }
    fn paint(&self, cx: &mut PaintCx) {
        let view = self.view.borrow();
        if view.focused.get_untracked() && view.caret.get_untracked() && view.selection().is_none()
        {
            cx.rect(self.base.bounds, cx.accent(), None, 0.0, None);
        }
    }
}

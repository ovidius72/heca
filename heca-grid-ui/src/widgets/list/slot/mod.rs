//! The frame round each item a [`List`](super::List) builds, which reports its height so the list's
//! estimate follows what is really on screen.

use std::cell::RefCell;
use std::rc::Rc;

use crate::builders::LayoutExt as _;
use crate::component::{Base, Component};
use crate::style::Direction;

/// Heights in display order. Only the built window is sampled. Reuse its
/// storage across layouts, independently of the size of the data source.
pub(super) type Measured = Rc<RefCell<Vec<f64>>>;

/// **One built item** — what [`render_item`](super::List::render_item) returned, in the row the
/// list selects. After every layout it adds its height to the list's measure.
pub(super) struct Slot {
    base: Base,
    measured: Measured,
}

impl Slot {
    pub(super) fn new(row: impl crate::builders::IntoComponent, measured: Measured) -> Self {
        Self {
            base: Base::container().child(row.into_component()),
            measured,
        }
        .direction(Direction::Column)
        .shrink(0.0)
    }
}

impl Component for Slot {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn on_layout(&mut self) {
        self.measured.borrow_mut().push(self.base.bounds.size.h);
    }
}

use super::*;
use crate::builders::{DragExt, IdentityExt};
use crate::widgets::{Flex, Surface};
use heca_core::layout::{Point, Rectangle, Size};

/// Force bounds on a widget for hit-testing (layout doesn't run in unit tests).
fn at(mut w: impl Component, x: f64, y: f64, w_: f64, h_: f64) -> crate::WidgetModel {
    w.base_mut().bounds = Rectangle::new(Point::new(x, y), Size::new(w_, h_));
    crate::WidgetModel::new(w)
}

mod actions;
mod insertion;
mod targets;

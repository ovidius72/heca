//! The component model: the [`Component`] trait, the shared [`Base`] struct
//! every widget embeds, and the [`PaintCx`] painting context.
//!
//! "Extends a base" is expressed in idiomatic Rust as **composition**: a widget
//! embeds a [`Base`] (style, bounds, children, visibility signal) and implements
//! [`Component`]. Shared chrome (background, border, glow, corner brackets) lives
//! once on [`PaintCx`], so every component reuses it (DRY).

mod base;
mod behavior;
mod dispatch;
pub(crate) mod followers;
#[cfg(test)]
mod followers_tests;
mod model;
mod paint_cx;
mod paint_walk;
mod reaction;
mod stacking;
#[cfg(test)]
mod stacking_tests;
#[cfg(test)]
mod state_layer_tests;
#[cfg(test)]
mod tests;
mod tree;
mod view;
#[cfg(test)]
mod view_tests;
pub(crate) mod wrapped_surface;

pub use base::{Base, BaseFields, PressStrength};
pub use behavior::{Component, FrameWalk, is_one_click_target};
pub use dispatch::*;
pub use model::WidgetModel;
pub(crate) mod outline;
pub use outline::{Edge, Outline, frame_reach};
pub use paint_cx::PaintCx;
pub use paint_walk::*;
pub use reaction::AsAny;
pub(crate) use reaction::{Reaction, keep_due};
pub(crate) use stacking::is_fixed;
pub use stacking::{is_in_flow, is_positioned, stacking_order};
pub use tree::*;
pub use view::{Mounted, View};

/// **The whole plane** — a rect past any window, for an answer that must not be bounded: a scrim
/// before the window's size is known, an axis a widget leaves open.
pub(crate) fn plane() -> heca_core::layout::Rectangle {
    // syntax-ok: not a size anyone sees — a reach past any window
    const REACH: f64 = 1.0e9;
    heca_core::layout::Rectangle::new(
        heca_core::layout::Point::new(-REACH, -REACH),
        heca_core::layout::Size::new(2.0 * REACH, 2.0 * REACH),
    )
}

use crate::color::Color;
use crate::drag::DropSide;
use crate::hint::DeclaredAction;
use crate::scene::{
    Border, BracketCmd, DrawCommand, FontRole, Glow, HostCmd, HostDraw, RectCmd, ScanlineCmd,
    Scene, Shadow, TextAlign, TextCmd, TextStyle,
};
use crate::style::Style;
use crate::theme::Theme;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, signal};
use std::cell::{Cell, RefCell};

/// The event vocabulary lives in [`crate::event`]; it is re-exported here because every widget
/// already imports its events from `component`, and moving a type is not a reason to touch fifty
/// files.
pub use crate::event::{
    DragEvent, Event, EventCx, EventKind, GridKey, Handled, Handlers, Modifiers, PointerButton,
    PointerEvent, RawPointer, RawPointerKind, WidgetIntent,
};

mod frame;
pub use frame::{FrameWake, frame_served, frame_waker, install_frame_request, request_frame};
pub(crate) use frame::{observe_frame, set_frame_waker};

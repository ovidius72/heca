//! The component model: the [`Component`] trait, the shared [`Base`] struct
//! every widget embeds, and the [`PaintCx`] painting context.
//!
//! "Extends a base" is expressed in idiomatic Rust as **composition**: a widget
//! embeds a [`Base`] (style, bounds, children, visibility signal) and implements
//! [`Component`]. Shared chrome (background, border, glow, corner brackets) lives
//! once on [`PaintCx`], so every component reuses it (DRY).

mod base;
mod behavior;
mod content_style;
pub use content_style::ContentStyle;
mod dispatch;
pub(crate) mod edge;
pub(crate) mod followers;
#[cfg(test)]
mod followers_tests;
#[doc(hidden)]
pub mod intrinsic;
pub(crate) mod lifecycle;
mod model;
mod mount_effects;
pub use mount_effects::{Initial, MountEffects};
pub(crate) mod observed_box;
mod parentage;
pub use parentage::{ComponentInstance, TreeEvent};
mod paint_cx;
mod paint_transform;
pub(crate) use paint_transform::PaintTransform;
mod paint_walk;
pub(crate) mod reaction;
pub(crate) mod retained_owner;
pub use retained_owner::{OwnerPlacements, RetainedOwner};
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

pub(crate) use base::{AccessibleName, OneSlot, OwnDisplay};
pub use base::{Base, BaseFields, PressStrength};
pub(crate) use behavior::FramePass;
pub use behavior::{Component, FrameWalk, is_one_click_target};
pub use dispatch::*;
pub use model::WidgetModel;
pub(crate) mod outline;
pub use outline::{Edge, Outline, frame_reach};
pub use paint_cx::PaintCx;
pub use paint_walk::*;
pub use reaction::AsAny;
pub(crate) use reaction::{Reaction, has_before_measure_work, keep_due, run_before_measure};
pub use stacking::{is_in_flow, is_positioned, stacking_order};
pub use tree::*;
pub use view::{Mounted, ParentView, View};
pub(crate) use view::{RenderScope, ViewPhase};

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
pub(crate) use frame::{FollowerWindow, FrameObservers, observe_frame, set_frame_waker};
pub use frame::{FrameWake, frame_served, frame_waker, install_frame_request, request_frame};

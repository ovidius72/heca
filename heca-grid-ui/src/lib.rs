//! # heca-grid-ui
//!
//! A GPU-free, signal-driven, composable component library that gives heca a
//! *Tron/Grid* visual identity. It is a **component framework**, not a theme.
//!
//! ## Architecture
//! - **GPU-free.** Components emit a [`Scene`] (a list of [`DrawCommand`]s); the
//!   renderer rasterizes it. This crate never depends on `wgpu`/`winit`, so it
//!   stays headless and unit-testable. (Same boundary as `heca-core`.)
//! - **Composition over inheritance.** Every widget embeds a [`Base`] and
//!   implements [`Component`] — "extends base" the idiomatic-Rust way.
//! - **Reactive.** Every property takes a fixed value or a live one from [`heca_reactive`];
//!   the widget follows it in place.
//! - **Flex layout.** Widget layout via `taffy`, through [`Style`] (component
//!   layout only — not the window-manager layout, which lives in `heca-core`).
//!
//! ```
//! use heca_grid_ui::prelude::*;
//!
//! let ui = Flex::row()
//!     .gap(Spacing::S2)
//!     .padding(Spacing::S3)
//!     .child(Label::new("STATUS"))
//!     .child(Label::new("ONLINE"));
//! ```

// So the generated `impl ::heca_grid_ui::SetProp` from `#[props]` resolves inside this crate too,
// not only in downstream ones. Without it the macro would need a different path when used here.
extern crate self as heca_grid_ui;

pub mod animation;
pub mod builders;
/// The library's clock: what time it is, for every widget that moves with time. See [`clock`].
pub mod clock;
pub mod color;
pub mod component;
pub mod cursor;
pub mod drag;
pub mod event;
mod flash;
pub mod focus;
pub mod font;
pub mod hint;
pub mod intent;
pub mod keymap;
pub mod layout;
pub mod menu;
pub mod nav;
pub mod order;
pub mod pointer;
pub mod reconcile;
pub mod runtime;
pub mod scene;
pub mod search;
pub mod style;
pub mod theme;
pub mod tone;
pub use flash::FlashHandle;
pub mod widgets;
mod window;
pub use window::WindowContext;

/// Geometry primitives, re-exported from `heca-core` so consumers of the public
/// API (which uses `Rectangle`/`Size`) need no direct `heca-core` dependency.
pub use heca_core::layout::{Point, Rectangle, Size};

pub use animation::{
    Animate, Animated, Animation, AnimationFrame, Cycle, Cycling, Easing, Fade, Interpolate,
    Presence, Sequence, Slide, SlideFrom, Steps, Transition, Zoom, ZoomFade, smoothstep,
};
pub use builders::{
    BoundChildren, DragExt, EventExt, FlashExt, FocusExt, HintExt, IdentityExt, IntoLive,
    LayoutExt, MapChildren, MenuExt, Parent, PlaceExt, PresenceExt, StyleExt, ToneExt, TooltipExt,
};
pub use color::Color;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub use component::{
    Base, Component, Edge, Event, FrameWake, FrameWalk, GridKey, Handled, Modifiers, Outline,
    PaintCx, PressStrength, WidgetIntent, WidgetModel, area, area_slot, asks_for_layout, click,
    collect_damage, deliver, dispatch, frame_reach, frame_served, frame_waker, holds_keyboard,
    install_frame_request, is_one_click_target, nearest_on_path, node_at, node_at_mut,
    nodes_on_path, overlay_occluded_at, paint_child, paint_widget, place_floating, request_frame,
    shift_subtree, take_needs_layout, unmount_child,
};
pub use cursor::{Cursor, cursor_at};
pub use drag::{DropAction, DropHit, DropSide, Flow, resolve_at, source_at};
pub use event::typed_text;
pub use event::{
    DragEvent, EventCx, EventKind, Handlers, PointerButton, PointerEvent, RawPointer,
    RawPointerKind, WheelTurn,
};
pub use focus::{
    FocusManager, KeyboardArea, KeyboardOwner, contains_keyboard, focus_component_by_id,
    focus_scope, focus_widget_by_id, keyboard_area, keyboard_holder, keyboard_owner, page_scope,
    release_scope, replace_child, settle_focus,
};
/// Report a defect — see [`heca_defect`]: stops a debug build, logs `heca: …` in release.
pub use heca_defect::defect;
pub use hint::{
    DeclaredAction, Hint, SurfaceHints, clear_hints, collect_actions, collect_hints,
    collect_hints_by_surface, collect_hints_by_surface_scoped, collect_hints_scoped, fire_action,
    fire_hint, hint_intent, hint_targets_of, offer_hint, offer_hint_by_key, select_key_in_scope,
    set_selected_by_key, set_text_by_key,
};
pub use keymap::{KeyChord, KeyPress, Keymap};
pub use layout::LayoutEngine;
pub use menu::{has_menu_sink, install_menu_sink, open_for_keyboard};
pub use nav::{
    child_name, collect_keys, identity_of, key_at, node_with_key, node_with_key_mut, path_with_key,
};
pub use pointer::{
    EdgeScroll, PointerState, clear_hover, dragged_kind, dragging, edge_scroll, hit_test,
    pointer_held,
};
pub use scene::{
    BackdropAt, BaseRun, DrawCommand, Escape, FontRole, HostWork, ImageAt, Scene, SceneDamage,
    SurfaceAt, TextStyle,
};
pub mod prop;
/// Implement only the phases the widget or view needs, in an inherent `impl`. `on_mount(&self)`
/// may borrow the window's context and return an owned resource. `on_appear`, `on_disappear`
/// and `on_unmount` take `&self` and return `()`. Removal calls unmount before dropping the
/// resource, then disposes reactive values created by `on_mount`. **The component declares
/// the hooks; only the runtime invokes them.** A parent
/// places the component without calling its hooks or attaching lifecycle handlers.
///
/// ```
/// use heca_grid_ui::{Component, Label, component::View};
/// #[heca_grid_ui::view]
/// #[derive(PartialEq)]
/// struct Preview { title: String }
/// #[heca_grid_ui::lifecycle]
/// impl Preview {
///     fn on_appear(&self) { println!("showing {}", self.title); }
/// }
/// impl View for Preview {
///     fn render(&self) -> impl Component { Label::new(self.title.clone()) }
/// }
/// let _preview = Preview::new("Build");
/// ```
///
/// Even code in the widget's own module cannot invoke the declaration as a method:
///
/// ```compile_fail,E0599
/// #[heca_grid_ui::view(root)]
/// #[derive(PartialEq)]
/// struct Preview {}
/// #[heca_grid_ui::lifecycle]
/// impl Preview { fn on_appear(&self) {} }
/// let preview = Preview {};
/// preview.on_appear();
/// ```
///
/// One hook cannot manually trigger another:
///
/// ```compile_fail,E0599
/// #[heca_grid_ui::view(root)]
/// #[derive(PartialEq)]
/// struct Preview {}
/// #[heca_grid_ui::lifecycle]
/// impl Preview {
///     fn on_mount(&self) { self.on_appear(); }
///     fn on_appear(&self) {}
/// }
/// ```
///
/// Placing a child does not grant the right to attach a lifecycle listener:
///
/// ```compile_fail,E0599
/// use heca_grid_ui::prelude::*;
/// let child = Label::new("Preview").on_mount(|_| {});
/// ```
///
/// Renaming a use-site callback does not change who owns it. A parent cannot attach
/// an instance-owned reaction to its child using either of these forms (D23/C9):
///
/// ```compile_fail,E0599
/// use heca_grid_ui::prelude::*;
/// let source = heca_reactive::signal(false);
/// let child = Label::new("Preview").watch(source, |_: bool| {});
/// ```
///
/// ```compile_fail,E0599
/// use heca_grid_ui::prelude::*;
/// let source = heca_reactive::signal(false);
/// let child = Label::new("Preview").on_change(source, |_: bool| {});
/// ```
///
/// An unknown hook is not ignored:
///
/// ```compile_fail
/// #[heca_grid_ui::view(root)]
/// #[derive(PartialEq)]
/// struct Preview {}
/// #[heca_grid_ui::lifecycle]
/// impl Preview { fn on_destroy(&self) {} }
/// ```
///
/// Only `on_mount` may return a resource:
///
/// ```compile_fail
/// #[heca_grid_ui::view(root)]
/// #[derive(PartialEq)]
/// struct Preview {}
/// #[heca_grid_ui::lifecycle]
/// impl Preview { fn on_disappear(&self) -> String { String::new() } }
/// ```
pub use heca_grid_ui_macros::lifecycle;
#[doc(hidden)]
pub use heca_grid_ui_macros::provider;
/// Marks a native widget's `impl Component` as the owner of its intrinsic lifecycle. Optional
/// for widgets without such hooks. Works with generics; the macro supplies `Drop` to call the
/// final hooks before any fields are destroyed. A view's `#[view]` already provides its bridge.
pub use heca_grid_ui_macros::widget;
#[doc(hidden)]
pub use heca_grid_ui_macros::{__View, Describe};
pub use heca_grid_ui_macros::{PropName, prop, props, view};
/// A theme measure named by its field, checked by the compiler — see [`heca_theme::measure!`].
pub use heca_theme::{MeasureName, Radius, RadiusToken, measure};
pub use prop::{FromProp, PropInput, PropName, SetProp};
pub use style::{
    Align, Direction, Display, Fill, FontWeight, GridCell, Justify, Layout, Length, LetterSpacing,
    LineHeight, Overflow, Spacing, Style, TextTransform, ThemeFill, Track, Visual, WidgetSize,
};
pub use theme::{FrameStyle, GlowLevel, Intensity, Motion, Speed, Theme, Timing};
pub use tone::Tone;
pub use widgets::{
    ActiveMarker, Alert, AlertVariant, Avatar, Badge, BadgeButton, BadgeVariant, Button,
    ButtonVariant, Caption, Card, Checkbox, Choice, ChromeRegion, Command, CommandPalette,
    CursorLook, Dialog, DockFrame, DockFrameVariant, DotStatus, DotStrip, DotStripState, Elapsed,
    ElapsedFormat, Ellipsis, Flex, FocusScope, Gauge, Glyph, Grid, HintPosition, Icon, IconButton,
    Image, ImageFit, ImageState, Input, ItemGroup, KeyCap, KeyHint, KeyHintGroup, Keycap,
    KeycapVariant, Label, LabelSide, LandingSlot, Line, MarkerGroup, MessageList, NfGlyph, NfIcon,
    Orientation, Overlay, OverlayPosition, Pane, Panel, ProgressBar, RailCell, RegionMode,
    Resizable, RevealAlign, Row, RowVariant, ScrollBar, ScrollInfo, ScrollRegion, ScrollbarGutter,
    Select, Separator, Spinner, Splitter, StatusDot, Surface, Svg, Tabs, Tag, TagSegment, Toast,
    ToastAction, ToastClock, ToastPosition, ToastSeverity, ToastSpec, ToastStack, Toggle, Tooltip,
    TooltipSide, TreeLayout, Visibility, keycap_size, keycap_size_nf, paint_keycap,
    paint_keycap_nf,
};

/// Common imports for building UIs.
pub mod prelude {
    pub use crate::FlashHandle;
    pub use crate::animation::{
        Animate, Animated, Animation, AnimationFrame, Cycle, Cycling, Easing, Fade, Interpolate,
        Sequence, Slide, SlideFrom, Steps, Transition, Zoom, ZoomFade,
    };
    pub use crate::builders::{
        BoundChildren, DragExt, EventExt, FlashExt, FocusExt, HintExt, IdentityExt, IntoLive,
        LayoutExt, MapChildren, MenuExt, Parent, PlaceExt, PresenceExt, StyleExt, ToneExt,
        TooltipExt,
    };
    pub use crate::color::Color;
    pub use crate::component::{
        Component, Event, GridKey, Handled, Modifiers, WidgetIntent, WidgetModel,
    };
    pub use crate::event::{DragEvent, EventCx, EventKind, PointerButton, PointerEvent};
    pub use crate::focus::FocusManager;
    pub use crate::hint::{
        Hint, SurfaceHints, clear_hints, collect_actions, collect_hints, collect_hints_by_surface,
        fire_action, fire_hint, hint_intent, hint_targets_of, offer_hint, offer_hint_by_key,
    };
    pub use crate::keymap::{KeyChord, Keymap};
    pub use crate::nav::{child_name, collect_keys, identity_of, key_at, node_with_key};
    pub use crate::scene::{TextAlign, TextStyle};
    pub use crate::style::{
        Align, Direction, Display, Fill, FontWeight, GridCell, Justify, Length, LetterSpacing,
        LineHeight, SpaceExt as _, Spacing, TextTransform, ThemeFill, Track, WidgetSize,
    };
    pub use crate::theme::{FrameStyle, GlowLevel, Intensity, Motion, Speed, Theme, Timing};
    pub use crate::tone::Tone;
    pub use crate::widgets::{
        ActiveMarker, Alert, AlertVariant, Avatar, Badge, BadgeButton, BadgeVariant, Button,
        ButtonGroup, ButtonVariant, Caption, Card, Checkbox, Choice, ChromeRegion, Command,
        CommandPalette, ContextMenu, Dialog, DockFrame, DockFrameVariant, DotStatus, DotStrip,
        DotStripState, Elapsed, ElapsedFormat, Ellipsis, Flex, FocusScope, Gauge, Glyph, Grid,
        HintPosition, Icon, IconButton, Input, ItemGroup, KeyHint, KeyHintGroup, Keycap, Label,
        LabelSide, LandingSlot, Line, MarkerGroup, MenuEntry, MenuItem, MessageList, NfGlyph,
        NfIcon, Orientation, Pane, ProgressBar, RailCell, RegionMode, Resizable, RevealAlign, Row,
        RowVariant, ScrollBar, ScrollInfo, ScrollRegion, ScrollbarGutter, Select, Separator,
        Spinner, StatusDot, Surface, Tabs, Tag, TagSegment, Toast, ToastAction, ToastPosition,
        ToastSeverity, ToastSpec, ToastStack, Toggle, Tooltip, TooltipSide, TreeLayout, Visibility,
    };
}

/// Shared local image sources, asynchronous decoding and vector rasterisation.
pub mod image;

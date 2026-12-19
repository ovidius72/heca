//! Built-in widgets. To compose them into a reusable component, declare its properties with
//! [`#[view]`](macro@crate::view) and implement [`View`](crate::component::View):
//! `fn render(&self) -> impl Component`. Place it with `.child(MyView::new(..))`; the runtime
//! calls `render`. Neither the return type nor the caller needs a box or a lifetime annotation.
//!
//! A **native widget** embeds [`Base`](crate::Base) and implements [`Component`](crate::Component).
//! When the type itself needs lifecycle hooks, mark that impl with [`#[widget]`](macro@crate::widget).
//! The constructor remains yours; implement [`Parent`](crate::builders::Parent) if it takes children:
//!
//! ```
//! use heca_grid_ui::{Base, Component, Label, builders::Parent};
//!
//! struct Trace {
//!     base: Base,
//!     name: String,
//! }
//! impl Trace {
//!     fn new(name: impl Into<String>) -> Self {
//!         Self { base: Base::container(), name: name.into() }
//!     }
//! }
//! #[heca_grid_ui::widget]
//! impl Component for Trace {
//!     fn base(&self) -> &Base { &self.base }
//!     fn base_mut(&mut self) -> &mut Base { &mut self.base }
//! }
//! impl Parent for Trace {}
//!
//! #[heca_grid_ui::lifecycle]
//! impl Trace {
//!     fn on_appear(&self) { println!("{} is visible", self.name); }
//! }
//!
//! let _panel = Trace::new("Preview").child(Label::new("Ready"));
//! ```
//!
//! Only `Trace` declares what it does on appearance; only the runtime invokes that hook.
//! A parent places `Trace` without attaching an appearance listener to it or to its label.

mod active_marker;
mod alert;
mod avatar;
mod badge;
mod badge_button;
mod button;
mod button_group;
mod card;
mod card_grid;
mod checkbox;
mod choice;
mod chrome_region;
mod command_palette;
mod context_menu;
mod dialog;
mod dock_frame;
mod dot_strip;
mod elapsed;
mod flex;
mod focus_scope;
mod gauge;
mod grid;
mod icon;
mod icon_button;
mod image;
mod input;
mod item_group;
pub(crate) mod key_hint;
mod key_hint_group;
mod keycap;
mod keyed;
mod label;
mod landing_slot;
mod line;
mod list;
mod marker_group;
mod message_list;
mod nf_icon;
mod options;
pub mod overlay;
mod pane;
mod panel;
mod progress;
mod rail_cell;
mod resizable;
mod row;
mod scroll_bar;
mod scroll_region;
mod select;
mod separator;
mod spinner;
mod splitter;
mod status_dot;
mod surface;
mod svg;
mod tabs;
mod tag;
mod toast;
mod toggle;
pub mod tooltip;
mod tree_layout;
mod visibility;

pub use active_marker::ActiveMarker;
pub use alert::{Alert, AlertVariant};
pub use badge::{Badge, BadgeVariant};
pub use badge_button::BadgeButton;
pub use button::{Button, ButtonVariant};
pub use button_group::{ButtonGroup, Display};
pub use card::Card;
pub use card_grid::{CardGrid, GridCell};
pub use checkbox::{Checkbox, LabelSide};
pub use choice::Choice;
pub use chrome_region::{ChromeRegion, RegionMode};
pub use command_palette::{Command, CommandPalette};
pub use context_menu::{ContextMenu, Menu, MenuAnchor, MenuEntry, MenuItem};
pub use dialog::{DIALOG_BTN_GAP, DIALOG_GAP, DIALOG_PAD, Dialog};
pub use dock_frame::{DockFrame, DockFrameVariant};
pub use flex::Flex;
pub use focus_scope::FocusScope;
pub use gauge::Gauge;
pub use grid::Grid;
pub use icon::{Glyph, Icon};
pub use icon_button::IconButton;
pub use image::{Image, ImageFit, ImageState};
pub use input::Input;
pub use item_group::ItemGroup;
pub use key_hint::{
    HintPlacement, HintStyle, KeyCap, KeyHint, KeycapVariant, keycap_size, keycap_size_nf,
    paint_keycap, paint_keycap_nf,
};
pub use key_hint_group::{DEFAULT_LETTERS, KeyHintGroup};
pub use keycap::Keycap;
pub use keyed::Keyed;
pub use label::{Ellipsis, Label};
pub use list::List;
pub use svg::Svg;
mod caption;
pub use caption::Caption;
pub use elapsed::{Elapsed, ElapsedFormat};
pub use landing_slot::{EdgeLine, LandingSlot};
pub use line::Line;
pub use marker_group::MarkerGroup;
pub use message_list::MessageList;
pub use nf_icon::{NfGlyph, NfIcon};
pub use overlay::{
    AnchorSide, BesideSide, Overlay, OverlayPosition, PanelChrome, PanelElevation, PanelGlow,
    PanelLook, paint_panel_chrome, place_anchored, place_anchored_on, place_at_point, place_beside,
};
pub use pane::Pane;
pub use panel::Panel;
pub use progress::ProgressBar;
pub use rail_cell::RailCell;
pub use resizable::Resizable;
pub use row::{CursorLook, Row, RowVariant};
pub use scroll_bar::ScrollBar;
pub use scroll_region::{IntoPinned, PinnedScroll, RevealAlign, ScrollInfo, ScrollRegion};
mod edge_hint;
pub use avatar::Avatar;
pub use dot_strip::{DotStrip, DotStripState};
pub use edge_hint::{EdgeHint, RevealEdge, ScrollFacts};
pub use select::Select;
pub use separator::{Orientation, Separator};
pub use spinner::Spinner;
pub use splitter::Splitter;
pub use status_dot::{DotStatus, StatusDot};
pub use surface::Surface;
pub use tabs::Tabs;
pub use tag::{Tag, TagSegment};
pub use toast::{
    Toast, ToastAction, ToastClock, ToastPosition, ToastSeverity, ToastSpec, ToastStack,
};
pub use toggle::Toggle;
pub use tooltip::{Tip, Tooltip, TooltipSide};
pub use tree_layout::TreeLayout;
pub use visibility::Visibility;

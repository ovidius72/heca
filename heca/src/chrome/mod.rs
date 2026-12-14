//! **The chrome** — everything the app draws around and over the panes: sidebars, bars, pane
//! headers, docks, overlays, the palette, menus and pick letters.
//!
//! This file only lists the parts and what they export. The `use` lines at the bottom are shared by
//! the child modules, which take them with `use super::*`.

pub(crate) mod bars;
pub(crate) mod docks;
pub(crate) mod hint;
pub(crate) mod input;
pub(crate) mod panes;
mod state;
pub(crate) mod surfaces;
pub(crate) mod window;

// ── bars ──
pub(crate) use bars::register_defaults as register_bar_defaults;
pub use bars::{
    BarEdit, BarHandle, BarHost, BarId, BarItem, BarPlacement, BarSide, IntoBarItems, PlaceBarItem,
    PlacedBarItem, bars,
};

// ── docks ──
pub use docks::contribution::{
    BuildCx, ContainerContribution, ContainerId, ContextMenuContribution, Contribution, RegionSet,
    WidgetModel,
};
pub(crate) use docks::drop::dock_drop_action;
pub(crate) use docks::focus::{dock_candidates, navigable_dock, placement_for, region_on_screen};
pub use docks::host::ChromeHost;
pub use docks::regions::{PlaceDock, RegionMap, regions, shown_from_settings};
pub(crate) use docks::startup_queue::StartupQueue;

// ── input ──
pub(crate) use input::dispatch::{
    cancel_every_tree, deliver, dispatch_surface_pointer, drag_in_flight, drain_pending_drops,
    drain_pending_menus, next_redraw_across_trees, open_declared_menu_for_focus,
};
pub(crate) use input::drag::{ChromeDragItem, DragItemRegistry};
pub(crate) use input::emitter::layer_emitter;
pub use input::emitter::{ChromeIntentEmitter, fires, picks};
pub(crate) use input::identity::warn_author;
pub(crate) use input::names::{
    COLUMN_PICK_SCOPE, DOCK_DRAG_KIND, DOCK_PICK_SCOPE, PANE_DRAG_KIND, WORKSPACE_DRAG_KIND,
    column_key, dock_header_key, pane_control_key, pane_id_of_key, pane_key, row_key, row_of_key,
    slot_key, slot_of_key,
};

// ── panes ──
pub(crate) use panes::pane_header::{
    ActionShortcuts, HeaderEnv, PaneHeader, action_tooltip, give_header_facts, home_relative_path,
    pane_header_inputs, pane_info_view,
};
pub(crate) use panes::pane_items::{PaneButtons, PaneChips, PaneFacts, PaneRowLines};
pub(crate) use panes::workspace::{clear_workspace, seat_workspace};

// ── hint ──
// The hint half of the chrome — declarations, the visibility rule, and who is lettering what.
pub(crate) use hint::{
    HintTarget, active_hint_targets, clear_hint_letters, fire_hint, fire_widget_action,
    target_identity,
};

// ── state ──
pub use state::events::{
    ChromeEvent, ChromeEventBus, ChromeSubscription, RegionId, SidebarSelection,
};
pub use state::{PanePresentation, PaneRuntimeStore, SharedChromeState, WorkspacesContainerState};

// ── surfaces ──
pub use surfaces::context_menu::MenuBuild;
pub(crate) use surfaces::context_menu::{ContextMenuRegistry, ContextPath, DropdownItem};
pub(crate) use surfaces::expose::{
    register as register_expose, register_cursor_action as register_expose_cursor,
};
pub(crate) use surfaces::glue::{rebuild_named_layer, register_named_layer};
pub(crate) use surfaces::layers::{HOST_OWNER, LayerId, LayerKind, LayerRegistry, surface_key_of};
pub(crate) use surfaces::notifications::{
    mount_notification_stack, surface_key as notification_surface_key,
};
// The overlay stack. `OverlayId` is public because `WmAction` carries it.
pub use surfaces::overlay::OverlayId;
pub(crate) use surfaces::overlay::{
    ModalAction, ModalResult, ModalSpec, OverlayHost, collect_form as collect_overlay_form,
    content_covered, discard_overlays, open_modal, resolve as resolve_overlay, top_modal,
};
pub use surfaces::palette::{IntoPaletteItems, PaletteItem, PaletteList, PaletteRow};
pub(crate) use surfaces::palette::{
    MODE_NOTIFICATION, OpenPalette, ask_action_arguments, open_command_palette,
    open_session_folder, palette_arguments_given,
};

// ── window ──
pub(crate) use window::empty_seat::empty_seat;
#[cfg(test)]
pub(crate) use window::pane_area::PANES_AREA;
pub(crate) use window::pane_area::panes_box_in;
pub(crate) use window::retained::{ChromeShape, RetainedChrome};
pub(crate) use window::scene::build_chrome_root;
#[cfg(test)]
pub(crate) use window::scene::paint_chrome_root;
pub(crate) use window::signals::{ChromeSignals, sync_chrome_signals, sync_chrome_state};
pub(crate) use window::theme::{
    SidebarLook, chrome_colors, chrome_gui_theme, chrome_status_segments,
};
pub(crate) use window::window_root::{
    CHROME_KEY, new_window_root, place_surface, remove_surface, seat_chrome, seat_in_window,
    surface_node, surface_node_mut, surface_slot,
};

// The described-UI vocabulary lives in `heca-view` so a plugin can depend on it; re-exported so
// the app has one path to it.
pub(crate) use heca_view::{Intent, PropMap, PropValue};
// Turns a described tree into widgets; it lives below this crate so the showcase can use it too.
pub(crate) use heca_view_realize::{FormBindings, IntentEmitter};
pub(crate) use window::realize::realize;

#[cfg(test)]
use heca_core::layout::types::Point;
#[cfg(test)]
use heca_core::layout::types::Size;

use heca_config::programs::{ProgramIcon, ProgramsConfig};
use heca_core::layout::PaneId;
#[cfg(test)]
use heca_core::runtime::PaneRuntime;
use heca_core::runtime::ProcessStatus;
#[cfg(test)]
use heca_grid_ui::Scene;
use heca_grid_ui::builders::{EventExt, HintExt, IdentityExt, LayoutExt, Parent, StyleExt};
use heca_grid_ui::style::{Length, Spacing, WidgetSize};
use heca_grid_ui::theme::Theme as GuiTheme;
use heca_grid_ui::widgets::{
    Flex, FocusScope, Glyph, HintPlacement, Icon, Label, Pane, Surface, Tag, TooltipSide,
};
use heca_grid_ui::{Color, Component, Event};
use heca_reactive::SignalGet;

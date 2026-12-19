//! Grid UI showcase — runnable visual proof of the component library.
//!
//! Builds a retained `heca-grid-ui` component tree (HUD cards + interactive
//! buttons), lays it out each frame, paints it into a `Scene`, and renders via
//! the GPU backend (SDF glow + corner brackets + scanline) on the dark Grid
//! theme. Buttons respond to pointer hover and click.
//!
//! Run: `cargo run -p heca-renderer --example showcase`

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

use heca_grid_ui::prelude::*;
use heca_grid_ui::runtime::{WindowFrame, WindowTree};
use heca_grid_ui::scene::{DrawCommand, ScanlineCmd};
use heca_grid_ui::widgets::{ContextMenu, KeyCap, Menu, NfGlyph, NfIcon, Overlay};
use heca_grid_ui::{
    Component, Event, PaintCx, Panel, Point, RawPointer, RawPointerKind, Rectangle, Scene, Size,
};
use heca_renderer::grid::GridRenderer;
use heca_renderer::scene::enqueue_scene;
use heca_renderer::text::TextRenderer;
use heca_view::build;
use heca_view::{Intent, PropValue, ViewGlyph};
use heca_view_realize::{FormBindings, IntentEmitter, realize};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};

/// Map a winit logical key onto the renderer-agnostic `GridKey`.
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

/// Build the retained UI tree. `Flex` is layout-only; `Card`/`Button` are the styled surfaces. Live
/// theme controls, backed by signals so a `Select` change is picked up by the next frame's
/// `build_scene` (which reads `self.theme`). Demonstrates that border width, radius and glow are
/// all configurable at runtime, not hardcoded. Intensity options in the order shown by the
/// INTENSITY select.
const INTENSITY_OPTS: [Intensity; 4] = [
    Intensity::Off,
    Intensity::Low,
    Intensity::Medium,
    Intensity::Heavy,
];

/// Overlay-panel frame options, in the order shown by the OVERLAY FRAME select.
/// This mirrors the app's `[appearance] overlay_border_style` setting — which the
/// showcase cannot read (it builds its own `Theme` and never loads `config.toml`),
/// so the control writes the same `theme.colors.overlay_frame` token the config
/// path writes in the real app.
const OVERLAY_FRAME_OPTS: [FrameStyle; 3] = [
    FrameStyle::Bracketed,
    FrameStyle::Bordered,
    FrameStyle::None,
];

/// Size-select options, in dropdown order.
const SIZE_OPTS: [WidgetSize; 4] = [
    WidgetSize::Normal,
    WidgetSize::Small,
    WidgetSize::Large,
    WidgetSize::Header,
];

/// UI zoom as a **continuous** level in `[ZOOM_MIN, ZOOM_MAX]` (the 0–5 dial). The
/// factor is geometric — `ZOOM_RATIO^(level - ZOOM_DEFAULT)` — so level 2 == `1.0×`
/// and fractional levels (2.5, 3.2 …) interpolate smoothly. Multiplies the
/// logical→physical scale, scaling the WHOLE UI uniformly (a global zoom, distinct
/// from the per-widget `WidgetSize`). Driven by the SIZE-row select, `Ctrl +`/`-`/`0`,
/// and `Ctrl` + mouse-wheel.
// syntax-ok: the showcase window's zoom dial (whole-window scale), not a widget's measure
const ZOOM_RATIO: f32 = 1.15;
/// Neutral (`1.0×`) level — the dial is centered here.
// syntax-ok: a position on the dial above
const ZOOM_DEFAULT: f32 = 2.0;
const ZOOM_MIN: f32 = 0.0;
// syntax-ok: a position on the dial above
const ZOOM_MAX: f32 = 5.0;
/// Level change per keypress / wheel notch.
// syntax-ok: a step on the dial above
const ZOOM_STEP: f32 = 0.25;

const APP_TITLE: &str = "heca-grid-ui showcase";

/// How the keybinding "prefix" is *displayed* (the config/parse token stays "prefix").
/// Single source of truth — change it here, not at each call site.
const PREFIX_SYMBOL: &str = "λ";

/// Render a keybinding string for **display**: the `prefix` token becomes
/// [`PREFIX_SYMBOL`]. Pass the real combo (the config/parse form, e.g. `"prefix+f"`)
/// — the stored binding is unchanged; only the rendered text substitutes the symbol.
fn display_shortcut(combo: &str) -> String {
    // The prefix is a *sequence* (press prefix, then the key), so join it with a
    // space — not "+", which would imply a simultaneous chord. Modifier chords
    // inside the key (e.g. "Shift+c") keep their own "+".
    match combo.strip_prefix("prefix+") {
        Some(rest) => format!("{PREFIX_SYMBOL} {rest}"),
        None => combo.to_string(),
    }
}

/// Theme names loadable via `heca_theme::load_theme`, in cycle order.
const THEME_NAMES: [&str; 3] = ["grid_tron", "mocha", "latte"];

/// Map a `heca_theme::Theme` onto a grid-ui `Theme`.
///
/// Font family/size come from the default [`heca_config::font::FontConfig`] —
/// fonts are decoupled from the color theme (see `compositor-04c`).
fn heca_theme_to_grid_ui(ht: &heca_theme::Theme) -> Theme {
    let font_config = heca_config::font::FontConfig::default();
    Theme {
        colors: ht.clone(),
        font_family: font_config.family.ui_normal().to_string(),
        // The picker's own colour — one, whatever a letter sits on.
        hint_color: ht.accent,
    }
    .with_font_size(font_config.size.ui)
}

fn load_grid_theme(name: &str) -> Theme {
    heca_theme_to_grid_ui(&heca_theme::load_theme(name))
}

#[derive(Clone, Copy, PartialEq)]
struct ThemeCtl {
    glow: Signal<GlowLevel>,
    radius: Signal<f32>,
    border: Signal<f32>,
    font: Signal<f32>,
    intensity: Signal<Intensity>,
    /// Frame drawn around overlay panels (dialog / dropdown / menu / palette) —
    /// the showcase stand-in for `[appearance] overlay_border_style`.
    overlay_frame: Signal<FrameStyle>,
    /// Global widget size variant, applied to the whole tree (demo of `WidgetSize`).
    size: Signal<WidgetSize>,
    /// Global UI zoom level (continuous, `ZOOM_MIN..=ZOOM_MAX`).
    zoom: Signal<f32>,
    /// Selected theme index into [`THEME_NAMES`].
    theme_idx: Signal<usize>,
}

impl ThemeCtl {
    fn for_theme(theme: &Theme) -> Self {
        Self {
            glow: signal(theme.colors.glow_size),
            radius: signal(theme.border_radius()),
            border: signal(theme.border_width()),
            font: signal(theme.font_size()),
            intensity: signal(theme.colors.intensity),
            overlay_frame: signal(theme.colors.overlay_frame),
            size: signal(WidgetSize::Normal),
            zoom: signal(ZOOM_DEFAULT),
            theme_idx: signal(0),
        }
    }
}

/// Window content and the values updated by the showcase shortcuts.
struct BuiltUi {
    /// The page tree: a whole-window two-axis `ScrollRegion` whose single child is the demo column.
    ui: page::Page,
    /// Where the reader is on the page, across and down (content px).
    scroll: (Signal<f32>, Signal<f32>),
    /// Sidebar display mode (G5); `[` toggles full width ⇄ icon rail.
    sidebar_mode: Signal<RegionMode>,
    rail: page::DemoRail,
    /// A pane's "needs attention" flash; `n` fires it (flash + host beep).
    attention: heca_grid_ui::FlashHandle,
    /// Command-palette open state; `Ctrl+K` opens it.
    palette_open: Signal<bool>,
    /// Context-menu open state + anchor; right-click opens it at the cursor.
    menu_open: Signal<bool>,
    menu_anchor: Signal<Point>,
    /// Host-owned toast render list; `t` pushes one, the stack reports dismiss.
    toasts: Signal<Vec<ToastSpec>>,
}

struct GpuState {
    window: Arc<Window>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    grid: GridRenderer,
    text: TextRenderer,
    ui_images: heca_renderer::ui_image::UiImages,
    compositor: heca_renderer::composite::Compositor,
    scale_factor: f64,
    theme: Theme,
    /// The page tree: a whole-window two-axis `ScrollRegion` wrapping the demo column.
    ui: page::Page,
    /// Where the reader is on the page, across and down (content px).
    scroll: (Signal<f32>, Signal<f32>),
    /// Host-owned sidebar display mode (G5); `[` toggles expanded ⇄ icon rail.
    sidebar_mode: Signal<RegionMode>,
    /// Workspaces-rail pick state: `p` lights the keycaps, a letter selects, Esc cancels.
    rail: page::DemoRail,
    rail_pick: bool,
    /// Toggles the centered clip-viewport demo (task B); `c` flips it.
    clip_demo: bool,
    /// A pane's "needs attention" request; `n` fires the pulse + a host beep.
    attention: heca_grid_ui::FlashHandle,
    /// Command-palette open state; `Ctrl+K` opens it.
    palette_open: Signal<bool>,
    /// Context-menu open state + anchor; right-click opens it at the cursor.
    menu_open: Signal<bool>,
    menu_anchor: Signal<Point>,
    /// Host-owned toast render list; `t` pushes one.
    toasts: Signal<Vec<ToastSpec>>,
    /// Whether Ctrl is currently held (for chord shortcuts like Ctrl+K).
    ctrl: bool,
    alt: bool,
    /// Whether the Cmd/Super (meta) key is held.
    meta: bool,
    /// tmux-style prefix is armed (the next key is a heca command, not the app's).
    prefix_pending: bool,
    /// In the dedicated zoom mode (entered via `prefix +`); `j`/`k` zoom, Esc exits.
    zoom_mode: bool,
    /// Last-applied theme index — when `ctl.theme_idx` differs, load a new theme.
    current_theme_idx: usize,
    ctl: ThemeCtl,
    cursor: Point,
    last_frame: Instant,
    /// Seconds until the next scheduled frame: `Some(0.0)` ≈ continuous animation
    /// (capped to ~30fps), `Some(t)` a timed wake (e.g. caret blink), `None` idle.
    next_frame_in: Option<f32>,
    /// **A frame asked for and held back by the frame cap**, drawn when the cap's timer fires —
    /// never dropped, whether or not anything is animating.
    deferred_frame: bool,
    /// When set, the next frame repaints in full (an input event / resize / layout
    /// or scroll change can alter unknown regions). Cleared after the frame; pure
    /// animation frames instead repaint just the widgets that flagged themselves.
    force_full: bool,
    /// The size variant last applied to the whole tree (the global SIZE control).

    /// The zoom level last applied (relayout when it changes).
    applied_zoom: f32,
    focus: FocusManager,
    shift: bool,
    /// The widget keymap (`widget-keys-config`) — this demo host uses the built-in defaults;
    /// the heca app builds its own from `[keys.widgets]`.
    keymap: Keymap,
}

#[derive(Default)]
struct App {
    state: Option<GpuState>,
}

mod app;
mod gpu;
mod page;
mod scene;
use page::build_ui;
use scene::decorate_scene;

fn main() {
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::default();
    event_loop.run_app(&mut app).expect("run");
}

#[cfg(test)]
mod sweeps;

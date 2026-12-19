//! The window's state: [`AppState`] itself.

use super::*;

#[derive(Clone, Copy)]
pub(crate) enum ReloadReason {
    Explicit,
    Session,
}

impl ReloadReason {
    /// A session switch keeps presentation state when its effective config and theme are equal.
    pub(crate) fn requires_apply(
        self,
        current: &heca_config::loader::AppConfig,
        next: &heca_config::loader::AppConfig,
    ) -> bool {
        matches!(self, Self::Explicit)
            || current.config != next.config
            || current.theme != next.theme
    }
}

/// **A menu a widget asked to open, waiting for the host to mount it.**
///
/// The menu itself, where it goes, and **who it is about** — the declaring widget's own identity,
/// carried through so the host's providers can build its entries without a hit test of their own.
/// `None` when the declarer publishes no identity, which is a contribution: entries that act on app
/// state rather than on a particular thing.
pub type PendingMenu = (
    heca_grid_ui::widgets::ContextMenu,
    heca_grid_ui::widgets::MenuAnchor,
    Option<String>,
);

/// Central application runtime state.
///
/// Holds the winit window, GPU resources, session layout, backends,
/// input mode, sidebar model, theme, and all per-frame bookkeeping.
///
/// # Invariants
///
/// - `focused_pane` always matches the session's active pane ID (kept in sync
///   by `sync_focus` after every mutation).
/// - `backends` contains an entry for every pane in the session that has a
///   backend. Removing a pane from the session must also remove its backend
///   via `BackendStore::remove_for_pane`.
/// - `input_mode` is `Normal` unless an explicit mode transition happened
///   (prefix key, sidebar entry, rename, etc.). Mode transitions always go
///   through the input dispatch, never by direct field mutation.
/// - the workspaces model is rebuilt via `sync_from_session()` after any layout
///   or focus change that affects the sidebar projection.
pub struct AppState {
    pub window: Arc<Window>,
    pub event_proxy: crate::app::events::WindowProxy,
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface_config: wgpu::SurfaceConfiguration,
    pub primitive_renderer: PrimitiveRenderer,
    pub text_renderer: TextRenderer,
    /// Inline terminal-image renderer (Sixel / iTerm2 / Kitty graphics).
    pub image_renderer: ImageRenderer,
    /// Shared vector UI asset cache and compositor.
    pub ui_images: heca_renderer::ui_image::UiImages,
    pub grid_renderer: GridRenderer,
    pub compositor: Compositor,
    pub terminal_layers: HashMap<crate::chrome::panes::terminal::TerminalId, RetainedTerminalLayer>,
    pub terminal_layer_scratch: RetainedTerminalScratch,
    /// In-app frosted-blur primitive (shared, compositor-owned).
    /// Produces a blurred copy of the scene texture once per frame, then many
    /// `Backdrop::draw` calls stamp it into pane surface rects.
    pub blur: Blur,
    /// Backdrop sampler (shared, stateless pipeline). Draws blurred scene regions
    /// into arbitrary on-screen rects with alpha blending.
    pub backdrop: Backdrop,
    /// z=0 heca-owned frosted gradient background layer (the bottom-most layer
    /// panes composite translucently over). Cached; recomputes only on resize
    /// or gradient/blur param change. See `heca-renderer/src/background.rs`.
    pub background: BackgroundLayer,
    /// The connection and data used by this window. Terminal views own no processes. The state
    /// every window shares — terminal processes, the notification store and its timers, git facts,
    /// the program catalog — lives on the server this reaches, never in the window (see
    /// [`crate::server`]).
    pub client: crate::client::ClientState,
    /// The workspaces, columns and panes — the content every window on this session shares.
    pub session: Session,
    /// What **this window** sees of the session: the workspace shown, the scroll of each
    /// workspace, the window's size. Reach both through [`layout`](Self::layout) and
    /// [`layout_mut`](Self::layout_mut).
    pub(crate) view: WindowViews,
    /// The other windows on this session, as the server last reported them — the list the follow
    /// picker chooses a target from.
    pub(crate) windows: Vec<crate::server::sessions::WindowInfo>,
    /// The last view this window reported while followed, so an unchanged view is not re-sent.
    pub(crate) last_reported_view: Option<heca_core::layout::ViewSnapshot>,
    /// The last presence (shown workspace, focused pane) this window reported, so a `--events`
    /// subscriber hears about a change once and nothing when nothing moved.
    pub(crate) last_presence: Option<(usize, Option<heca_core::layout::PaneId>)>,
    pub(crate) session_dialog: Option<crate::chrome::OverlayId>,
    pub theme: Theme,
    /// Appearance contract (transparency/blur/vibrancy) — read-only, copied from config.
    pub appearance: AppearanceConfig,
    /// The settings this window works by, read from the configuration in one place.
    pub settings: super::settings::WindowSettings,
    /// What the user has searched for and chosen — the command palette's memory, ranked into its
    /// order and recalled by its history keys.
    ///
    /// **Host-owned**, because the palette is rebuilt from scratch every time it opens (see
    /// `chrome::surfaces::palette::open_command_palette`) and a memory that died with the widget would
    /// remember nothing.
    pub search_store: std::rc::Rc<std::cell::RefCell<heca_grid_ui::search::SearchStore>>,
    /// The store revision last written to disk, so a save happens exactly when something new was
    /// recorded — see [`crate::search_state::persist_if_changed`].
    pub search_saved_revision: u64,
    /// What this instance last agreed the history file said. A save applies **our delta** on top of
    /// whatever is on disk now, so another heca window's runs are merged rather than discarded —
    /// and that delta is only computable against this.
    pub search_baseline: crate::search_state::Baseline,
    /// Structured font configuration (families + sizes), decoupled from the color
    /// theme. Read at the same choke points that previously read `theme.font_*`.
    /// Refreshed on `prefix+Shift+r` reload.
    pub font_config: FontConfig,
    pub terminal_cell_size: (f32, f32),
    /// Whether any visible pane is currently showing an animated inline image
    /// (GIF/APNG). Set each frame by `sync_retained_terminal_layers`; the redraw
    /// loop keeps requesting frames while true so the animation plays.
    pub has_animated_images: bool,
    /// App-wide font-zoom **offset in points**, applied on top of BOTH the
    /// configured chrome/UI font (`font_config.size.ui`) and the terminal font
    /// (`font_config.size.terminal`), so the whole app scales together. Driven by
    /// the app-wide zoom action and `Ctrl`/`Meta`+wheel over
    /// chrome. `0.0` = no zoom. Reset returns it to `0.0`; a config reload leaves
    /// it intact.
    pub app_font_zoom: f32,
    /// **Each terminal's own font zoom**, on top of the global base
    /// (`font_config.size.terminal + app_font_zoom`), and the cell size it measures to — kept by
    /// the terminal's id, so a docked terminal zooms like a pane's. A terminal absent there follows
    /// the global size and `terminal_cell_size`.
    pub(crate) terminal_zoom: crate::app::terminal_zoom::TerminalZoom,
    pub scale_factor: f64,
    /// Lets a terminal's output post one `BackendWake` at a time; reset as that event is handled.
    pub(crate) wake_latch: crate::server::WakeLatch,
    /// A frame was asked for and has not started yet: the frame will reset the wake latch, so a
    /// turn in between must not (it would let every chunk of output wake the loop again).
    pub(crate) frame_asked: bool,
    /// While the window is hidden: when the wake latch was last reset. A hidden window draws no
    /// frames to reset it, so the terminals are read on a slow beat instead of on every chunk of
    /// output ([`HIDDEN_READ_EVERY`](crate::app::lifecycle::HIDDEN_READ_EVERY)).
    pub(crate) hidden_read_at: Option<std::time::Instant>,
    pub needs_redraw: bool,
    /// What the next frame repaints: the whole window, or only what changed.
    pub(crate) repaint: crate::app::frame::Repaint,
    /// **One line of feedback in the bottom bar**, shown until the next keypress.
    ///
    /// What a key did when it could not do the thing you asked — a pick with nothing to offer is
    /// the case it exists for. It goes here rather than into a toast because it is a reply to the
    /// key you just pressed, not an event: the bar is already where the pick's own prompt appears,
    /// so the answer and the question share a surface, and nothing covers the work to say it.
    ///
    /// Cleared by the next key rather than by a timer. A stale line in a status bar costs nothing —
    /// unlike a toast, which is why this is not one — and the next thing you do is what makes it
    /// irrelevant.
    pub status_note: Option<String>,
    pub focused_pane: Option<PaneId>,
    pub input_mode: InputMode,
    /// **The window root — the one retained tree**.
    ///
    /// Everything on screen hangs from here: the chrome subtree is child 0, and a surface — an
    /// overlay, a modal, a toast stack, a plugin's panel — is a positioned child beside it. One root
    /// means one walk for layout, paint, input and hints, which is what lets a surface receive
    /// pointer events by *being placed* rather than by being enrolled somewhere.
    ///
    /// **It is not an `Option`, and the chrome is a child rather than the root itself**, for the
    /// same reason: it has to outlive the chrome. The chrome subtree is discarded and rebuilt
    /// whenever its signature changes — window size, scale, sidebar widths, theme — and
    /// `reload_config` drops the build outright. A surface parented to any of that would be
    /// destroyed by a resize, a sidebar toggle or a theme reload, losing its open state, its
    /// half-played arrival and its focus. Here it survives all of them, and a surface can be placed
    /// before the first chrome has ever been built.
    pub window_root: heca_grid_ui::runtime::WindowTree<heca_grid_ui::Flex>,
    pub(crate) workspace_surface: crate::app::frame::workspace::Controller,
    /// Only the standard workspace projects terminal panes and chrome into their measured slots.
    pub(crate) workspace_ui: bool,
    /// What the last chrome **build** produced — its signature and the handles that came with it.
    /// The tree it built lives in [`window_root`](Self::window_root) as child 0; this is the
    /// bookkeeping about it, so dropping it forces a rebuild without taking any surface with it.
    /// See `chrome::RetainedChrome` (F4.1).
    pub chrome_tree: Option<crate::chrome::RetainedChrome>,
    /// The terminal each pane shows, by pane — the client's view of a running terminal process:
    /// what a window draws, and how much room it was given. Client state, like the retained trees.
    pub(crate) terminals: HashMap<
        crate::chrome::panes::terminal::TerminalId,
        crate::chrome::panes::terminal::Terminal,
    >,
    /// The CPU cost of a frame, averaged and printed when `HECA_FRAME_TIMES` is set.
    pub(crate) frame_times: crate::app::frame_times::FrameTimes,
    /// The buttons whose press a terminal's program has heard and whose release it has not — so a
    /// release is passed on only where its press was.
    pub(crate) terminal_presses: crate::app::terminal_host::HeardPresses,
    /// The part of a wheel turn over each terminal not yet worth a whole notch.
    pub(crate) terminal_wheel: crate::app::terminal_host::WheelRemainders,
    /// Dynamically registered overlay/panel layers (an on-demand exposé, a plugin panel).
    /// The built-in surfaces (panes, sidebar, current overlays) are derived from their own
    /// trees; this holds runtime-added layers that join the same surface stack. See
    /// [`crate::chrome::LayerRegistry`].
    pub layers: crate::chrome::LayerRegistry,
    /// How to build each layer another crate added with an extension's `.layer(..)`, kept so it is built afresh
    /// each time it is asked for. Client state: it is about what a window draws.
    pub(crate) added_layers: crate::entry::AddedLayers,
    /// Every pane header button there is, by name — heca's own and the ones other crates added.
    /// Client state: it is about what a window draws.
    pub(crate) pane_buttons: crate::chrome::PaneButtons,
    /// Every pane header chip there is, by name. Client state, like the buttons.
    pub(crate) pane_chips: crate::chrome::PaneChips,
    /// Every sidebar pane-row line there is, by name. Client state, like the buttons and chips.
    pub(crate) pane_lines: crate::chrome::PaneRowLines,
    /// Host-owned overlay stack: pending modal completions + action metadata keyed by
    /// [`OverlayId`](crate::chrome::OverlayId). The overlays' *visual* trees live in
    /// [`layers`](AppState::layers) (Modal band); this holds only the result callbacks the
    /// overlay-control actions (`SubmitOverlay`/`CloseOverlay`) resolve. See `chrome::surfaces::overlay`.
    pub overlays: crate::chrome::OverlayHost,
    /// Display shortcuts for every bound action, keyed by config name, resolved from
    /// config at load/reload (so tooltips/hints show the user's real, rebindable
    /// keys — never the defaults when overridden). Any chrome button looks its own
    /// shortcut up by the action it triggers; see [`crate::chrome::ActionShortcuts`].
    pub action_shortcuts: crate::chrome::ActionShortcuts,
    /// Runtime catalog of action metadata (labels/icons/…; later confirmation specs), seeded from
    /// the built-in descriptors and — with the plugin action API — extended by plugins. The single
    /// runtime home every UI surface resolves action metadata through (see
    /// [`crate::actions::ActionCatalog`]).
    pub action_catalog: crate::actions::ActionCatalog,
    /// Context-menu registry: the content-pane built-in seeded
    /// at startup; plugins attach via `Contribution::ContextMenu` (context-menu-5). Both the
    /// the shared menu presenter resolves the contributors for each named declaration.
    pub context_menu_registry: crate::chrome::ContextMenuRegistry,
    /// Shared, signal-backed chrome/UI state (read-via-signals / write-via-actions).
    /// Owns region visibility/width (migrated from the old `SidebarState`); collapse,
    /// selection, targeting candidates, and scroll migrate onto it next.
    pub chrome_state: crate::chrome::SharedChromeState,
    /// Host runtime for pluggable chrome regions: owns container
    /// placement/ordering per region and host-level moves.
    pub chrome_host: crate::chrome::ChromeHost,
    /// The items the top and bottom bars hold, and where each one sits. Docks and bar items are
    /// different kinds, so they have different hosts: [`chrome_host`](Self::chrome_host) stays
    /// docks-only.
    pub bars: crate::chrome::BarHost,
    pub mouse: MouseState,
    pub modifiers: ModifiersState,
    /// Host-owned shared selection state, reusable across pane/backend types.
    pub selection: SelectionState,
    /// **When a widget asked to be drawn again**, with no event coming to prompt it.
    ///
    /// Some behaviour is due at a *time*: a tooltip revealing once the pointer has rested, a caret
    /// blinking. A resting pointer produces no events, so the frame that would draw it never
    /// happens on its own. The widget says how long it needs (`FrameWalk::next_redraw`, folded down
    /// a whole tree), the loop sleeps until then, and **this is what makes the loop actually draw
    /// when it gets there** — without it, waking finds every reason-to-draw false and goes straight
    /// back to sleep, which is a tooltip that appears only when you nudge the mouse.
    ///
    /// A deadline the frame loop reads,
    /// never a per-widget timer the host would have to keep in step.
    pub widget_frame_due: Option<std::time::Instant>,
    // (The right-click context menu + the destructive-confirm prompt are now host-owned overlay
    // layers opened by `open_modal` (`chrome::surfaces::overlay`) and the context menu presenter
    // (`chrome::surfaces::context_menu`) — not bespoke fields here.)
    /// Most recently focused pane (for "go back" behavior).
    pub last_focused: Option<PaneId>,
    /// The pane waiting to take the keyboard once its content is mounted.
    pub pane_keyboard_wanted: Option<PaneId>,
    /// The last visited workspace index (for dim highlight in sidebar).
    pub last_visited_ws: Option<heca_core::layout::WorkspaceId>,
    /// Per-workspace last-visited pane IDs (for dim highlight and Prefix+i toggle).
    pub last_visited_pane_per_ws: std::collections::HashMap<heca_core::layout::WorkspaceId, PaneId>,
    /// **Where the exposé's highlight is, per workspace** — the map's own cursor, kept here rather
    /// than inside the widget because the map is rebuilt from scratch every time it opens.
    ///
    /// Two things depend on it, and both are things a freshly built tree cannot know:
    /// - the map opens on the pane you came from, not the first card in the session;
    /// - moving to another workspace and back returns the highlight to where you left it, instead
    ///   of restarting at that row's first pane.
    ///
    /// Deliberately **not** [`last_visited_pane_per_ws`](Self::last_visited_pane_per_ws), which is
    /// where the *app's* focus has been. Moving a highlight around a map is looking, not going: it
    /// must not rewrite the history that `prefix+i` and the sidebar's dim highlight read.
    ///
    /// Kept by workspace **identity**, like its neighbour above, so it stays with its workspace
    /// when the list is reordered or another workspace goes.
    pub expose_cursor_per_ws: std::collections::HashMap<heca_core::layout::WorkspaceId, PaneId>,
    /// **Which row the map's cursor is currently on** — the workspace, not the pane.
    ///
    /// The map is rebuilt whenever the session changes under it, and a rebuild has to put the
    /// cursor back where it was. Its per-workspace memory above cannot answer that on its own: it
    /// is read at the *active* workspace's index, so a rebuild while the cursor sat in another
    /// row moved the highlight to the active row — which reads as the map jumping to a different
    /// workspace the moment you delete a pane.
    ///
    /// Only consulted while the map is **already up**. Opening it fresh still starts at the
    /// workspace you are standing in, which is what the memory above is for.
    pub expose_cursor_ws: Option<heca_core::layout::WorkspaceId>,
    /// **Which targets the host currently has a keycap on**, by the identity they declare.
    ///
    /// The whole of the letter-ownership rule: `chrome::hint` withdraws exactly what it offered and
    /// never clears a label somebody else set, so the universal picker, a surface's own
    /// `KeyHintGroup` and the move/swap/take modes cannot erase one another. It replaced four
    /// per-widget signal lists projected every frame, which wrote `None` over every offered letter
    /// and needed a host-mode check to stop — a check a plugin could never add itself to.
    pub offered_letters: std::cell::RefCell<crate::chrome::hint::OfferedLetters>,
    /// **Which letter each pick target wore last time** — so it wears the same one again.
    ///
    /// Keyed by the target's identity rather than its path, because a path lives one frame. Rebuilt
    /// on every pick from what is actually on screen, so a target that has gone releases its letter
    /// instead of holding one nobody can reach.
    ///
    /// A button that turns into its opposite (expand, then collapse) must keep its letter. The
    /// letter was the target's **index**, so anything appearing earlier in the tree
    /// shifted every letter after it.
    pub remembered_letters: std::collections::HashMap<String, char>,
    /// Whether the places a pane can be put are shown in this window right now — see
    /// [`crate::app::places`].
    pub places_open: bool,
    /// When the user entered Prefix mode (for auto-timeout).
    pub prefix_entered_at: Option<std::time::Instant>,
    /// The prefix key and how long it waits — `[keys] prefix` and `prefix_timeout_ms`.
    pub prefix: PrefixKey,
    /// Widget keymap (`widget-keys-config`): the single host-owned `[keys.widgets]`-derived map
    /// from a key chord to the semantic [`WidgetIntent`](heca_grid_ui::WidgetIntent)s it triggers.
    /// Every interactive widget/overlay (context menu, palette, `Select`, `Tabs`, `Dialog`,
    /// `Input`) consults it via [`Keymap::dispatch`](heca_grid_ui::Keymap::dispatch); consumed
    /// only while such a widget/overlay is focused (never hijacks normal input). Rebuilt on config
    /// reload alongside the keymap.
    pub widget_keymap: heca_grid_ui::Keymap,
    /// **Menus a widget declared and asked for**, waiting to become layers.
    ///
    /// A widget builds its own menu and the framework picks the anchor, but only the host can put
    /// one *above everything* — so `install_menu_sink` drops it here and the event loop drains it.
    /// A queue rather than a direct call because the sink is a plain `Fn` installed once at
    /// startup, and inserting a layer needs `&mut AppState`; and rather than an `AppEvent` because
    /// a menu carries closures and a winit user event must be `Send`.
    pub pending_menus: std::rc::Rc<std::cell::RefCell<Vec<PendingMenu>>>,
    /// **Drops no widget took**, waiting to become moves.
    ///
    /// The twin of [`pending_menus`](Self::pending_menus), for the same reason: a row owns the
    /// gesture and the framework resolves what landed on what, but moving a pane between
    /// workspaces needs `&mut AppState`, which a sink has not. Drained each frame.
    ///
    /// What arrives is two **names** — the host decides what its own names mean, and a name it does
    /// not recognise is simply dropped. That is what lets a plugin's rows use the same gesture.
    pub pending_drops: std::rc::Rc<std::cell::RefCell<Vec<heca_grid_ui::drag::Dropped>>>,
    /// Set to true when the user requests a config reload (e.g. via keybinding).
    /// The app checks this in about_to_wait and rebuilds keymaps/settings.
    pub(crate) pending_reload: Option<ReloadReason>,
    /// Whether the application window is currently focused.
    pub window_focused: bool,
    /// **Nothing of the window is on screen** — covered, minimized or on another desktop. The
    /// system then hands out no surface to draw on, and asking for one waits a whole second each
    /// time, the keyboard included; so nothing is drawn until it shows again.
    pub(crate) window_occluded: bool,
    /// Retire submitted GPU resources even if no more frames are drawn.
    pub(crate) gpu_retirement: crate::app::lifecycle::GpuRetirement,
    /// The title last given to the system's window, so it is set again only when the window's
    /// title ([`ClientState::title`](crate::client::ClientState)) changes.
    pub(crate) system_title: String,
    /// The OS cursor currently set on the window. Tracked so the cursor policy only
    /// calls `Window::set_cursor` when the icon actually changes (cursor-moved fires
    /// very often). See `mouse::update_cursor`.
    pub current_cursor: winit::window::CursorIcon,
    /// **Is the pointer resting on a toast card**, written by
    /// [`ToastStack::hovered`](heca_grid_ui::widgets::ToastStack::hovered).
    ///
    /// A signal rather than a callback because it is a *state*: true for as long as the pointer
    /// stays. The stack reports the fact and nothing more — it has no clock and does not know what
    /// a card's lifetime is; `NotificationRuntime::set_hovered` decides what it costs, which is
    /// that a card being read must not retire under the cursor reaching for its button.
    pub notification_hovered: heca_reactive::Signal<bool>,
    /// **The notifications the server last said are on show** — the projection this window received
    /// ([`crate::notification::NotificationView`]). The source of truth the toast signal is built
    /// from, and what the action relay resolves a pressed key back to its `Intent` through (the
    /// `ToastSpec` keeps no intent). The server owns the real queue, timers and dedup.
    pub(crate) notifications: Vec<crate::notification::ReceivedNotification>,
    /// The hover state last sent to the server, so the window reports a change once rather than
    /// every frame. See [`crate::app::lifecycle`].
    pub(crate) notification_hover_sent: bool,
    /// **How many cards fit the window**, as the stack measured it (`0` until it has), and the
    /// number last sent to the server, which decides how many show.
    pub(crate) notification_room: heca_reactive::Signal<usize>,
    pub(crate) notification_room_sent: usize,
    /// **The cards the toast stack draws** — this window's signal, built from the notification
    /// projection the server sent ([`notifications`](Self::notifications)) by
    /// [`rebuild_toasts`](Self::rebuild_toasts) whenever a fresh projection arrives.
    pub(crate) toasts:
        heca_reactive::Signal<Vec<(heca_grid_ui::ToastSpec, Option<heca_grid_ui::ToastClock>)>>,
    /// The command palette that was opened last, while it is still open — so a fresher palette can
    /// replace it and keep what was typed (`chrome::open_command_palette`).
    pub(crate) open_palette: Option<crate::chrome::OpenPalette>,
    /// **The most lines a notification card's title and body may each take** —
    /// `[settings.notification_system] max_lines`, re-applied on reload. Read by the mounted
    /// `ToastStack` when it builds each card.
    pub notification_max_lines: heca_reactive::Signal<usize>,
    /// Whether the scoped `notification.pick` picker is open. `KeyHintGroup::open` on the
    /// toast surface reads this directly. In addition to global `prefix+/`, not instead.
    pub notification_pick_open: heca_reactive::Signal<bool>,
}

impl AppState {
    pub fn mark_full_redraw(&mut self) {
        self.needs_redraw = true;
    }
}

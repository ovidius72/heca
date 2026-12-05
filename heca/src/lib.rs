mod actions;
pub mod agent;
mod announced;
mod app;
mod app_state;
mod args;
pub mod audio;
mod chrome;
mod client;
mod components;
mod entry;
mod handlers;
mod host;
mod input;
mod keymap;
mod modifier;
mod mouse;
mod notification;
mod project_trust;
mod providers;
mod rpc;
mod search_state;
mod server;
mod shortcut;
mod slow_steps;
mod state_file;

// ── What another crate builds on ─────────────────────────────────────────────────────────────────
// The doors ([`entry`]) and the types their signatures name, and nothing else: everything else in
// the crate stays private, so what is public is what has been chosen to be.
pub use actions::{ActionCategory, ActionMeta};
pub use app::interaction::ActionPolicy;
pub use args::{ArgKind, ArgSpec};
// A dock: `regions(..).append(..)`, the `Provider` it takes, what its body is built from, and how
// its widgets report what the user did (`fires`, `picks`).
pub use chrome::panes::pane_items::{PANE_ARG, PaneChip, PaneFacts, PaneLine};
pub use chrome::panes::terminal::Terminal;
pub use chrome::{
    BuildCx, ChromeEvent, ChromeIntentEmitter, ContainerContribution, ContextMenuContribution,
    Contribution, PlaceDock, RegionId, RegionSet, fires, picks, regions,
};
// A bar item: `bars(..).start/center/end(..)`, the `BarItem` it takes, and the words that place one.
pub use chrome::{
    BarHandle, BarId, BarItem, BarPlacement, BarSide, IntoBarItems, PlaceBarItem, PlacedBarItem,
    bars,
};
pub use chrome::{IntoPaletteItems, PaletteItem, PaletteList, PaletteRow, PaletteRows};
pub use components::FolderLine;
pub use entry::{
    ActionCatalogSnapshot, ActionCx, ActionRequest, ActionResult, Extension, ExtensionConfigError,
    ExternalRequest, LayerBuilder, LayerCx, Permit, ProjectCx, Projection, RequestOutcome,
    RequestRef, Requester, SavedError, Scope, Sender, ServerEvent, Service, ServiceCx,
    ServiceInbox, ServiceRegistration, ServiceResult, ServiceSendError, ServiceState,
    ServiceTicket, SessionChange, SessionEntry, SessionEvent, SessionKey, SessionState, Sessions,
    StartCx, StateEvent, Stop, SubmitError, Update, WorkspaceKey, extension, register_widget,
};
pub use heca_view::{Intent, PropMap, PropValue};
pub use heca_view_realize::WidgetDefinition;
pub use notification::{Notification, NotificationAction};
pub use providers::{ChromeCtx, Provider, ProviderCx, ProviderHandles};
/// Talking to a running heca server from outside it — see [`socket::request`] and [`socket::Attached`].
pub use server::socket::client as socket;

use app::events::handle_window_event;
use app::events::{AppEvent, LoopEvent, WindowKey, WindowProxy};
pub(crate) use app::focus::switch_workspace_tracked;
use app::interaction::dispatch_intent;
use app::lifecycle::handle_about_to_wait;
use app::registry::{build_keymaps, build_registry};
pub(crate) use app::render::update_session_viewport;
pub(crate) use app::selection::{collect_all_pane_candidates, find_pane_location};
use app::startup::init_state as build_initial_state;
use app::terminal_metrics::refresh_terminal_cell_size;
use app_state::AppState;
use heca_config::theme::AppConfig;
pub use heca_core::layout::PaneId;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};

use winit::window::WindowId;

/// A newly spawned pane has **no name** until the user renames it — its display falls back to
/// the running program (a separate chrome segment), never a placeholder. Kept as a function (not
/// an inline `String::new()`) because it is threaded as a `pane_name_fn` pointer into the layout
/// swap/placeholder path.
pub(crate) fn pane_name(_id: PaneId) -> String {
    String::new()
}

/// **Which window `state` is**, and what it installed in the library and for notifications — put
/// back in place whenever its turn comes (see [`HecaApp::activate`]).
struct WindowSeat {
    key: WindowKey,
    library: heca_grid_ui::WindowContext,
    notifications: Option<crate::notification::NotificationSink>,
}

impl WindowSeat {
    /// What the window just built installed.
    fn capture(key: WindowKey) -> Self {
        Self {
            key,
            library: heca_grid_ui::WindowContext::capture(),
            notifications: crate::notification::notification_sink(),
        }
    }
    fn enter(&self) {
        self.library.enter();
        crate::notification::set_notification_sink(self.notifications.clone());
    }
}

/// A window waiting for its turn: its state, and the registry its components' actions joined.
struct ParkedWindow {
    seat: WindowSeat,
    state: Box<AppState>,
    registry: actions::ActionRegistry,
}

/// **The program: its windows, and what they share.**
///
/// **Several windows, one at a time.** `state` and `registry` are the window being handled now —
/// every method below works on "the window", as it did when there was only one — and `parked` holds
/// the others. An event for another window first makes it the one being handled
/// ([`activate`](Self::activate)), which also puts back what that window installed in the library
/// (where a frame request, a menu or an action goes). The key map, the config and the base registry
/// are shared; each window has its own connection to the server, its own view and its own copy of
/// the registry.
struct HecaApp {
    launch_mode: crate::app::cli::LaunchMode,
    startup_error: Option<std::io::Error>,
    state: Option<Box<AppState>>,
    /// Which window `state` is.
    active: Option<WindowSeat>,
    /// The other windows.
    parked: Vec<ParkedWindow>,
    app_config: AppConfig,
    event_proxy: EventLoopProxy<LoopEvent>,
    registry: actions::ActionRegistry,
    /// The built-in registry before any window's components joined it — what a new window starts
    /// its own copy from.
    base_registry: actions::ActionRegistry,
    /// Every resolved keymap layer — flat, per mode, per component kind, plus the mode triggers.
    /// One artefact, one lifetime: built from config at load and rebuilt together on reload.
    keymaps: keymap::Keymaps,
    /// What collided while assembling the app, reported once at startup.
    conflicts: crate::app::conflicts::Conflicts,
}

impl HecaApp {
    fn receive_server(&mut self) {
        let _slow = crate::slow_steps::step("client.receive_server");
        let calls = match self.state.as_mut() {
            Some(state) => match state.client.poll() {
                Ok(update) => state.receive_client(update),
                Err(error) => {
                    state.status_note = Some(format!("Session connection lost: {error}"));
                    crate::handlers::session_unavailable(state, true);
                    state.mark_full_redraw();
                    state.window.request_redraw();
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
        for (request_id, line) in calls {
            let answer = self.run_rpc(&line);
            if let Some(state) = &self.state {
                state.client.reply_rpc(request_id, answer);
            }
        }
    }
    /// Parse and execute an RPC command string.
    ///
    /// **Both vocabularies, one gate**: a named built-in command and the generic
    /// `action <name> [key=value …]` verb both go out as an `Intent` through the same
    /// `dispatch_view_intent` a click, a key and a menu entry use. So a component's or plugin's
    /// declared action is callable at last — and everything a script asks for is judged by the same
    /// policy in the same domain, instead of the old direct `registry.execute`, which was the one
    /// door that skipped the router.
    ///
    /// The reply says what became of it, because a script cannot be told "ok" when nothing ran: an
    /// unknown name, an action the current domain refuses, and one whose component is not mounted
    /// are three different answers.
    pub fn execute_rpc_command(&mut self, cmd: &str) -> Result<(), rpc::RpcError> {
        use crate::app::interaction::{IntentOutcome, InteractionSource, dispatch_view_intent};
        let state = self.state.as_mut().ok_or(rpc::RpcError::NotInitialized)?;
        // One map: the name is looked up in the same catalog every other caller uses.
        let (mut intent, dock) = rpc::parse_rpc(cmd)?.into_intent(&state.action_catalog)?;
        state.client.normalize_server_intent(&mut intent)?;
        // **Which placement, and does it need the keyboard?**
        //
        // `--dock` names the seating outright. Without it, an action a *component* declared
        // still has to land somewhere, and `owning_mount` is the one rule that says where —
        // the same answer a click inside the component and a palette entry get.
        //
        // Either way the call goes through focus-then-act, so a component's
        // `ContainerFocused` verb ("act on the row my cursor is on") is reachable from a
        // script without the script first faking a keypress: the container is focused, as
        // the user would have done, and the action is then judged by the ordinary policy.
        // A built-in has no owner and is dispatched straight, exactly as before.
        let container = dock.or_else(|| {
            state
                .action_catalog
                .find(&intent.action)
                .and_then(|m| m.owner.as_ref())
                .and_then(|_| crate::providers::owning_mount(state, &intent.action))
        });
        let outcome = match container {
            Some(container) => crate::app::interaction::focus_container_then_action(
                state,
                &self.registry,
                InteractionSource::Rpc,
                &container,
                &intent,
            ),
            None => dispatch_view_intent(state, &self.registry, InteractionSource::Rpc, &intent),
        };
        match outcome {
            IntentOutcome::Ran => Ok(()),
            IntentOutcome::Unknown => Err(rpc::RpcError::UnknownCommand(intent.action)),
            IntentOutcome::Blocked => Err(rpc::RpcError::Blocked(intent.action)),
            IntentOutcome::NotRunnable => Err(rpc::RpcError::NotRunnable(intent.action)),
            IntentOutcome::MissingArgs => Err(rpc::RpcError::MissingArgs(intent.action)),
            IntentOutcome::Failed(reason) => Err(rpc::RpcError::Failed(format!(
                "{}: {reason}",
                intent.action
            ))),
        }
    }

    /// Answer an action-metadata **introspection** query (`list-actions` / `describe-action <name>`)
    /// against the runtime catalog, returning JSON. `None` if `cmd` is not an introspection command
    /// — the RPC server then routes it to [`execute_rpc_command`](HecaApp::execute_rpc_command) to run as an
    /// action. A query returns data, never a [`WmAction`](crate::input::WmAction), which is why it is a
    /// separate entry point.
    pub fn query_rpc_command(&self, cmd: &str) -> Option<Result<String, rpc::RpcError>> {
        let state = self.state.as_ref()?;
        rpc::introspect(&state.action_catalog, cmd)
    }

    /// Run one RPC line from the socket and give back the one line to send to the caller. A query
    /// (`list-actions` / `describe-action`) answers with its JSON; anything else runs as an action
    /// and answers `ok` or `error: …`. The caller never gets a silent "did nothing".
    fn run_rpc(&mut self, line: &str) -> String {
        if let Some(result) = self.query_rpc_command(line) {
            return match result {
                Ok(json) => json,
                Err(e) => format!("error: {e}"),
            };
        }
        match self.execute_rpc_command(line) {
            Ok(()) => "ok".to_string(),
            Err(e) => format!("error: {e}"),
        }
    }

    fn new(
        event_proxy: EventLoopProxy<LoopEvent>,
        launch_mode: crate::app::cli::LaunchMode,
    ) -> Self {
        let app_config = AppConfig::load();
        let registry = build_registry();
        // Every collision — a key bound twice, an id declared twice — is collected here and
        // reported **once**, after the components have registered too (see `resumed`).
        let mut conflicts = crate::app::conflicts::Conflicts::default();
        let keymaps = build_keymaps(&app_config.config, &mut conflicts);
        // Which modifier means "swap these two" is a user setting, not a constant compiled into a
        // widget library — and it must not be the key that starts the drag.
        crate::app::conflicts::settle_drag_modifiers(&app_config.config.settings, &mut conflicts);

        Self {
            launch_mode,
            startup_error: None,
            state: None,
            active: None,
            parked: Vec::new(),
            app_config,
            event_proxy,
            base_registry: registry.clone(),
            registry,
            keymaps,
            conflicts,
        }
    }

    /// Reload `config.toml` at runtime (`prefix+Shift+r`).
    ///
    /// Returns `Err` with the parse/load error when the file is bad — the working config is kept
    /// untouched (a bad config must never overwrite settings that work). The caller turns the
    /// result into a notification. The stderr lines stay for a terminal user watching
    /// the process.
    fn reload_config(
        &mut self,
        reason: crate::app_state::ReloadReason,
    ) -> Result<(), heca_config::loader::ConfigError> {
        let Some(state) = self.state.as_mut() else {
            return Ok(());
        };
        {
            let loaded = state
                .client
                .session
                .folder
                .as_deref()
                .map_or_else(AppConfig::try_load, AppConfig::try_load_for);
            let new_config = match loaded {
                Ok(cfg) => cfg,
                Err(e) => {
                    eprintln!("[heca] reload failed: {e}");
                    eprintln!("[heca] fix config.toml and press prefix+Shift+r to retry");
                    return Err(e);
                }
            };
            crate::project_trust::notify_if_untrusted_in(state.client.session.folder.as_deref());
            // The destination server may have older settings even when this window's match.
            state.client.reload();
            if !reason.requires_apply(&self.app_config, &new_config) {
                return Ok(());
            }
            self.app_config = new_config;
            // A reload re-reads the **file**, so the key collisions it found are stale and are
            // re-answered from scratch. The action-id collisions are not: components do not
            // re-register on reload, so those are still exactly as true as they were at startup and
            // would otherwise vanish from the report the moment the user pressed reload.
            let mut conflicts = crate::app::conflicts::Conflicts {
                actions: std::mem::take(&mut self.conflicts.actions),
                ..Default::default()
            };
            self.keymaps = build_keymaps(&self.app_config.config, &mut conflicts);
            // Re-settled from the file, like the keymaps beside it.
            crate::app::conflicts::settle_drag_modifiers(
                &self.app_config.config.settings,
                &mut conflicts,
            );
            self.conflicts = conflicts;
            // The layers were just rebuilt from a file that knows nothing about a plugin mounted
            // afterwards, so a reload would otherwise silently unbind every key it registered.
            crate::providers::bind_provider_keybindings(
                state,
                &mut self.keymaps.components,
                &mut self.keymaps.by_action,
            );
            // After the plugins' keys are back, for the same reason the startup report waits for
            // them: a report taken before everything has bound is not a report.
            self.conflicts.report();
            notify_unread_keys();
            notify_theme_problems(&self.app_config);
            state.theme = self.app_config.theme.clone();
            state.client.programs = std::rc::Rc::new(self.app_config.config.programs.clone());
            // Appearance: opacity re-reads every frame, so updating the snapshot
            // makes `transparency` (the amount) live-reload. The OS vibrancy
            // material is applied once at startup and NOT re-applied here — doing
            // so would stack another container/effect view each reload. Changing
            // `vibrancy` (or toggling transparency on↔off) needs a restart.
            state.appearance = self.app_config.config.appearance.clone();
            crate::chrome::window::theme::apply_widget_settings(&state.appearance);
            state.settings = crate::app_state::WindowSettings::from_config(&self.app_config);
            crate::app::startup::apply_window_min_size(
                state.window.as_ref(),
                &self.app_config.config.settings,
            );
            crate::chrome::panes::pane_items::report_pane_items(state);
            // The layout's own options, by the one mapping startup uses too.
            state
                .session
                .set_options(crate::app::startup::layout_options_from(&self.app_config));
            // Font config (families + sizes) is decoupled from the color theme;
            // reload it so `prefix+Shift+r` picks up `[font]` changes live.
            state.font_config = self.app_config.config.font.clone();
            // Sidebar width is config-driven; re-apply on reload (resets any runtime
            // drag-resize to the configured/clamped value).
            let sidebar_width = self.app_config.config.appearance.effective_sidebar_width();
            state.chrome_state.set_left_size(sidebar_width);
            state.chrome_state.set_right_size(sidebar_width);
            // Where docks go follows `[[docks]]` like everything else: a dock whose entry changed
            // is moved, reordered, taken out or made again.
            state.chrome_host.reload_docks(
                &crate::providers::ChromeCtx::new(&state.chrome_state),
                &self.app_config.config.docks,
            );
            // Where bar items go follows `[[bar_items]]` the same way.
            state.bars.reload(&self.app_config.config.bar_items);
            state
                .text_renderer
                .set_font_family(self.app_config.config.font.family.ui_normal());
            refresh_terminal_cell_size(state);
            // Terminal padding is config's too: re-say it to every running terminal, so
            // `prefix+Shift+r` changes `[appearance.terminal] padding*` live.
            crate::chrome::panes::terminal::apply_configured_padding(state);
            state.terminal_layers.clear();
            // The pane shells and the headers they hold bake the theme, fonts and shortcuts at
            // build, so a reload drops them all and the next frame rebuilds them.
            crate::chrome::clear_workspace(state);
            state.prefix = crate::app_state::PrefixKey::from_config(&self.app_config.config.keys);
            state.widget_keymap =
                crate::app::registry::build_widget_keymap(&self.app_config.config);
            state.action_shortcuts = crate::chrome::ActionShortcuts::from_index(
                &self.keymaps.by_action,
                crate::shortcut::KeyStyle::Compact,
            );
            // A reload puts every region back to what `[settings] show_*` says — the same call
            // startup makes. The viewport re-flow below picks up the new sizes.
            state
                .chrome_state
                .apply_visibility(&crate::chrome::shown_from_settings(
                    &self.app_config.config.settings,
                ));
            // Terminal and notification settings belong to the server, which re-reads the file
            // itself (`ClientMsg::Reload`) — the window hands nothing over. How many lines a card
            // may show is a window-side presentation choice the mounted `ToastStack` reads, so it
            // stays here.
            heca_grid_ui::reactive::SignalUpdate::set(
                &state.notification_max_lines,
                self.app_config
                    .config
                    .settings
                    .notification_system
                    .max_lines
                    .max(1),
            );
            // Layout options and chrome geometry changes must reflow the real viewport
            // path so cached column widths, pane sizes, and working areas stay
            // coherent after reload.
            update_session_viewport(state);
            // Force a full chrome rebuild so STRUCTURAL config (border style, pane
            // info bar, etc.) re-applies — the chrome is otherwise only rebuilt when
            // `chrome_signature` changes, which can miss config edits.
            //
            // This drops the *build*, never the tree: the window root and every surface hanging
            // from it are untouched, so a reload while an overlay is open leaves the overlay
            // exactly where it was. That is the whole reason the chrome is a child of the root
            // rather than the root itself (`docs/surface-compositor.md` § 0.8).
            state.chrome_tree = None;
            state.needs_redraw = true;
            // Reload runs in `about_to_wait`; request an explicit redraw so the
            // reloaded config takes effect immediately instead of on the next input.
            state.window.request_redraw();
        }
        Ok(())
    }

    /// **Make window `key` the one being handled** — park the current one, put `key`'s state and
    /// registry in place, and put back what it installed in the library. False when no window has
    /// that key (it closed).
    fn activate(&mut self, key: WindowKey) -> bool {
        if self.active.as_ref().is_some_and(|seat| seat.key == key) {
            return true;
        }
        let Some(at) = self.parked.iter().position(|w| w.seat.key == key) else {
            return false;
        };
        let incoming = self.parked.swap_remove(at);
        self.park_active();
        incoming.seat.enter();
        self.state = Some(incoming.state);
        self.registry = incoming.registry;
        self.active = Some(incoming.seat);
        true
    }

    /// Put the window being handled with the others, keeping what its last layout left behind.
    fn park_active(&mut self) {
        if let (Some(state), Some(mut seat)) = (self.state.take(), self.active.take()) {
            seat.library.leave();
            let registry = std::mem::replace(&mut self.registry, self.base_registry.clone());
            self.parked.push(ParkedWindow {
                seat,
                state,
                registry,
            });
        }
    }

    /// The window a system window id belongs to.
    fn key_of(&self, id: WindowId) -> Option<WindowKey> {
        let active = self
            .state
            .as_ref()
            .zip(self.active.as_ref())
            .filter(|(state, _)| state.window.id() == id)
            .map(|(_, seat)| seat.key);
        active.or_else(|| {
            self.parked
                .iter()
                .find(|w| w.state.window.id() == id)
                .map(|w| w.seat.key)
        })
    }

    /// Every open window, the one being handled first.
    fn window_keys(&self) -> Vec<WindowKey> {
        self.active
            .iter()
            .map(|seat| seat.key)
            .chain(self.parked.iter().map(|w| w.seat.key))
            .collect()
    }

    /// **Open a window** on the server, attached as `launch` says, and make it the one being handled.
    /// Its components' actions join its own copy of the registry; the first window's collisions are
    /// the ones reported, because every later window has the same components.
    fn open_window(
        &mut self,
        event_loop: &ActiveEventLoop,
        launch: crate::app::cli::LaunchMode,
    ) -> std::io::Result<()> {
        let first = self.state.is_none() && self.parked.is_empty();
        self.park_active();
        let key = WindowKey::next();
        let proxy = WindowProxy::new(self.event_proxy.clone(), key);
        let mut state = pollster::block_on(build_initial_state(
            &self.app_config,
            event_loop,
            proxy,
            launch,
        ))?;
        let mut registry = self.base_registry.clone();
        let mut later = crate::app::conflicts::Conflicts::default();
        let conflicts = if first {
            &mut self.conflicts
        } else {
            &mut later
        };
        // Every mounted component's **declared** actions join the one catalog and registry here
        // — after the host has its providers, before any input can reach them. This is the host
        // half of the declaration: a component never mutates app state, so it cannot register
        // its own.
        crate::providers::register_provider_actions(&mut state, &mut registry, conflicts);
        // What another crate added with an extension's `.action(..)`: the same catalog and registry, so
        // it is reachable from a key, a menu, the palette and RPC like any built-in.
        crate::entry::register_queued_actions(&mut registry, &mut state.action_catalog, conflicts);
        state
            .client
            .install_actions(registry.clone(), state.action_catalog.clone());
        // What another crate added with an extension's `.layer(..)`: registered hidden, under its name,
        // so `toggle_layer` finds it from a key, a menu, the palette and RPC.
        crate::entry::register_queued_layers(&mut state);
        // `notify` is a host action, not a component's, but it takes the same
        // name-keyed door because `WmAction` — a closed enum — cannot express "any plugin can
        // raise a notification". Registered here, once per window, alongside every other declared
        // action.
        let _ =
            crate::notification::register_notify_action(&mut registry, &mut state.action_catalog);
        crate::project_trust::register_trust_action(&mut registry, &mut state.action_catalog);
        let _ = crate::chrome::register_expose_cursor(&mut registry, &mut state.action_catalog);
        if first {
            crate::project_trust::notify_if_untrusted_in(state.client.session.folder.as_deref());
            // What the pane headers are asked to show, now that every action a button names exists:
            // a name nothing provides, and an added item the user's own list leaves out.
            crate::chrome::panes::pane_items::report_pane_items(&state);
        }
        // Then the keys a plugin registered for them. Core components have theirs from the
        // config file already; this is the path for anything that has no entry in it.
        crate::providers::bind_provider_keybindings(
            &state,
            &mut self.keymaps.components,
            &mut self.keymaps.by_action,
        );
        // Only now does every layer exist, so this is the first moment a tooltip can be told
        // the truth about which key runs an action.
        state.action_shortcuts = crate::chrome::ActionShortcuts::from_index(
            &self.keymaps.by_action,
            crate::shortcut::KeyStyle::Compact,
        );
        if first {
            // Everything that can register has now registered — config, built-ins and every
            // mounted component — so this is the first moment the report can be complete.
            self.conflicts.report();
            notify_unread_keys();
            notify_theme_problems(&self.app_config);
        }
        self.active = Some(WindowSeat::capture(key));
        self.state = Some(state);
        self.registry = registry;
        Ok(())
    }

    /// **Another window on the same server**, on `session` (else the most recent running one). The
    /// window that asked stays as it is; the new one has its own view from the start.
    fn open_another_window(&mut self, event_loop: &ActiveEventLoop, session: Option<String>) {
        // Windows hosts its server inside each window's process, with no socket another window could
        // reach: a second window there would be a second, separate server.
        if !cfg!(unix) {
            if let Some(state) = self.state.as_mut() {
                state.status_note = Some(
                    "Another window needs the background server, which this system does not run"
                        .into(),
                );
                state.window.request_redraw();
            }
            return;
        }
        let launch = session.map_or(crate::app::cli::LaunchMode::Attached, |name| {
            crate::app::cli::LaunchMode::Session(name)
        });
        let back = self.active.as_ref().map(|seat| seat.key);
        if let Err(error) = self.open_window(event_loop, launch)
            && let Some(key) = back
            && self.activate(key)
            && let Some(state) = self.state.as_mut()
        {
            state.status_note = Some(format!("Could not open another window: {error}"));
            state.window.request_redraw();
        }
    }

    /// **Close the window being handled** — its connection goes with it, and its session keeps
    /// running. The program ends with its last window.
    fn close_active(&mut self, event_loop: &ActiveEventLoop) {
        self.state = None;
        self.active = None;
        self.registry = self.base_registry.clone();
        match self.parked.first().map(|w| w.seat.key) {
            Some(next) => {
                self.activate(next);
            }
            None => event_loop.exit(),
        }
    }
}

/// Turn a `prefix+Shift+r` outcome into a toast.
///
/// Success: a plain "Configuration reloaded" that auto-dismisses. Failure: a **sticky**
/// "Config reload failed" carrying the parse error and a **Retry** action; `dismiss_after` on
/// Retry so clicking it clears the error and the retried reload raises a fresh card rather than
/// mutating this one in place. Both share `dedup_key` so a fixed-then-reloaded config does not
/// stack toasts.
/// **Keys the user's files set that heca does not read**, as one card at start-up and after each
/// reload — a retired name with the one that replaced it, a misspelling as unknown. The same list
/// `heca --show-config` ends with; nothing is shown when every key was read.
/// **What is wrong with the chosen theme**, as one card at start-up and after each reload — a file
/// that does not parse, an `inherit` naming a theme that does not exist, a chain of themes that comes
/// back on itself. heca then shows a bundled theme instead, so without this card the user would see
/// the wrong colours and no reason.
fn notify_theme_problems(app: &heca_config::loader::AppConfig) {
    use crate::notification::Notification;
    if app.theme_problems.is_empty() {
        return;
    }
    Notification::warning(format!(
        "The theme `{}` could not be read",
        app.config.settings.theme
    ))
    .body(app.theme_problems.join("\n"))
    .dedup_key("config-theme")
    .originator()
    .send();
}

fn notify_unread_keys() {
    use crate::notification::Notification;
    let unread = heca_config::loader::config_sources()
        .map(|found| found.unread)
        .unwrap_or_default();
    if unread.is_empty() {
        return;
    }
    let body = unread
        .iter()
        .map(|(path, key)| {
            format!(
                "{}: {key}",
                path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned()
                )
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    Notification::warning("Some configuration keys are not read")
        .body(body)
        .dedup_key("config-unread")
        .originator()
        .send();
}

fn notify_reload_outcome(outcome: Result<(), heca_config::loader::ConfigError>) {
    use crate::notification::{Notification, NotificationAction};
    match outcome {
        Ok(()) => {
            Notification::success("Configuration reloaded")
                .dedup_key("config-reload")
                .originator()
                .send();
        }
        Err(e) => {
            Notification::danger("Config reload failed")
                .body(e.to_string())
                .dedup_key("config-reload")
                .action(
                    NotificationAction::new("Retry", heca_view::Intent::new("reload_config"))
                        .dismiss_after(true),
                )
                .sticky()
                .originator()
                .send();
        }
    }
}

impl ApplicationHandler<LoopEvent> for HecaApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() && self.parked.is_empty() {
            crate::entry::widgets::freeze();
            if let Err(error) = self.open_window(event_loop, self.launch_mode.clone()) {
                self.startup_error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(key) = self.key_of(window_id) else {
            return;
        };
        self.activate(key);
        let state = match self.state.as_mut() {
            Some(s) => s,
            None => return,
        };

        let _slow = crate::slow_steps::step("client.window_event");
        handle_window_event(&self.registry, &self.keymaps, state, event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Every window's turn: its server updates, its reload, its frame.
        for key in self.window_keys() {
            if self.activate(key) {
                self.window_about_to_wait(event_loop);
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: LoopEvent) {
        match event {
            LoopEvent::NewWindow { session } => self.open_another_window(event_loop, session),
            LoopEvent::Window { window, event } => {
                if self.activate(window) {
                    self.window_event_from_loop(event_loop, event);
                }
            }
        }
    }
}

impl HecaApp {
    /// The end of a turn for the window being handled.
    fn window_about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let _slow = crate::slow_steps::step("client.about_to_wait");
        self.receive_server();
        // Config reload requested via keybinding — do it before borrowing state.
        let reload = self
            .state
            .as_mut()
            .and_then(|state| state.pending_reload.take());
        if let Some(reason) = reload {
            let result = self.reload_config(reason);
            match reason {
                crate::app_state::ReloadReason::Explicit => notify_reload_outcome(result),
                crate::app_state::ReloadReason::Session => {
                    if let Err(error) = result
                        && let Some(state) = &mut self.state
                    {
                        state.status_note = Some(error.to_string());
                    }
                }
            }
        }

        if let Some(ref mut state) = self.state {
            handle_about_to_wait(event_loop, state);
            // After this turn's input and server updates, relay our view if a window follows us,
            // and report where we are looking for the `--events` stream.
            let _s = crate::slow_steps::step("wait.report_view");
            state.report_view_if_followed();
            state.report_presence_if_changed();
        }
    }

    /// One of the window being handled's own events.
    fn window_event_from_loop(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        self.receive_server();
        if matches!(event, AppEvent::CloseWindow) {
            self.close_active(event_loop);
            return;
        }
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match event {
            AppEvent::CloseWindow => {}
            // **Only a wake.** The turn this event brings round ends in `about_to_wait`, which reads
            // the terminals and mirrors the chrome once and asks for a frame if anything changed —
            // doing it here as well read everything twice per wake. The wake latch is reset as the
            // frame starts (or at the end of a turn that asks for none), so a terminal writing
            // without pause wakes the loop at most once per frame.
            AppEvent::BackendWake => {}
            // **A widget asked for a frame** (`request_frame`): what it painted differently is found by
            // comparing scenes, so it is not a mark that repaints the whole window.
            AppEvent::RequestRedraw => {
                crate::app::frame_reasons::report("event RequestRedraw");
                state.window.request_redraw();
            }
            AppEvent::ChromeIntent { source, intent } => {
                let _ = dispatch_intent(state, &self.registry, source, intent);
                state.mark_full_redraw();
                crate::app::frame_reasons::report("event ChromeIntent");
                state.window.request_redraw();
            }
            AppEvent::TerminalInput { terminal, input } => {
                let _slow = crate::slow_steps::step("client.terminal_input");
                // **A frame only when the input changed something on screen** — each handler marks
                // that itself (a selection grew, the history scrolled, the view snapped down). A
                // key's echo and a program's answer to the mouse arrive as output, which asks for
                // its own frame; redrawing the whole window on every key and every pointer move
                // over a terminal was most of the frames drawn while typing.
                let marked_before = std::mem::replace(&mut state.needs_redraw, false);
                crate::app::terminal_host::on_terminal_input(
                    state,
                    &self.registry,
                    terminal,
                    input,
                );
                let changed = state.needs_redraw;
                state.needs_redraw |= marked_before;
                if changed {
                    crate::app::frame_reasons::report("event TerminalInput");
                    state.window.request_redraw();
                }
            }
            AppEvent::RaiseNotification { draft } => {
                // `notification::raise` is the host's clock, on the event loop's own turn, never
                // the caller's — shared with the name-keyed `notify` action.
                crate::notification::raise(state, draft);
                crate::app::frame_reasons::report("event RaiseNotification");
                state.window.request_redraw();
            } // Answered before the state guard above (it must reply even while starting).
        }
    }
}

/// **The program heca runs as** — its name and, optionally, its icon — in THE SYNTAX:
///
/// ```ignore
/// heca::App::new("Heca Pro").icon(include_bytes!("../assets/icon.png")).run();
/// ```
///
/// `heca::run("heca")` is `App::new("heca").run()`. The icon is the window's (Windows, Linux) and
/// the Dock's (macOS) while the program runs; without one, heca's own logo. A user's `icon.png`
/// beside `config.toml` wins over both. The installed app's icon comes from its package.
pub struct App {
    name: String,
    icon: Option<&'static [u8]>,
}

impl App {
    /// A program called `name` — the window's title before a session, and the `{app}` of titles.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            icon: None,
        }
    }

    /// Its icon: an encoded image (PNG), shown for the window and the Dock while it runs.
    pub fn icon(mut self, png: &'static [u8]) -> Self {
        self.icon = Some(png);
        self
    }

    /// Run it — [`run`] with this name and icon.
    pub fn run(self) {
        if let Some(icon) = self.icon {
            crate::entry::app_icon::set(icon);
        }
        run(self.name);
    }
}

/// Run heca: answer a command-line question and return, or open the window and run until it closes.
///
/// The whole of the `heca` program, and the last line of any program built on it — whatever a
/// crate adds first is picked up here.
///
/// `app_name` is the program's own fixed name — `heca::run("heca")`, `heca::run("Heca Pro")`: the
/// window's title before it attaches to a session, and the `{app}` of the title formats.
pub fn run(app_name: impl Into<String>) {
    crate::entry::app_name::set(app_name.into());
    // Where this heca's config and data live is this heca's own setting: no program in a pane, and
    // no heca started inside one, inherits it.
    heca_core::backend::terminal::keep_from_panes(heca_config::state_file::HOST_ONLY_ENV);
    if let Some(result) = heca_core::agent::launcher::run_if_requested() {
        let code = result.unwrap_or_else(|error| {
            // The private entry runs either an agent launch or one of its reports.
            eprintln!("[heca] agent integration: {error}");
            1
        });
        std::process::exit(code);
    }
    // Command-line questions — `--help`, `--show-keys`, `--list-actions`, `--describe-action` —
    // are answered and exited before the window, so a script can ask heca anything without a GPU.
    // One table dispatches and documents them; see `app::cli`.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if crate::app::cli::run_if_requested(&args) {
        return;
    }
    // **The launcher the agents' integrations run now runs this heca** — so a hook installed from a
    // build that has since gone works again the moment any heca opens. See `agent::launcher`.
    if let Err(error) = crate::agent::launcher::refresh() {
        eprintln!("[heca] could not point the agent launcher at this heca: {error}");
    }
    let event_loop = EventLoop::<LoopEvent>::with_user_event()
        .build()
        .expect("Failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let event_proxy = event_loop.create_proxy();
    // Ordinary windows connect to the shared daemon; only standalone hosts it in-process.
    let mut app = HecaApp::new(event_proxy, crate::app::cli::launch_mode(&args));
    event_loop
        .run_app(&mut app)
        .expect("Failed to run event loop");
    if let Some(error) = app.startup_error {
        // Said where it will be seen — also when heca was opened from the Dock, with no terminal.
        crate::app::startup_notice::show("heca could not open", &error.to_string());
        std::process::exit(1);
    }
}

#[cfg(test)]
mod reload_notification_tests {
    use super::notify_reload_outcome;
    use crate::notification::{NotificationDraft, NotificationId, install_notification_sink};
    use heca_config::loader::ConfigError;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Instant;

    fn capture() -> Rc<RefCell<Vec<NotificationDraft>>> {
        let captured: Rc<RefCell<Vec<NotificationDraft>>> = Rc::new(RefCell::new(Vec::new()));
        let sink = captured.clone();
        install_notification_sink(move |d| sink.borrow_mut().push(d));
        captured
    }

    #[test]
    fn a_successful_reload_raises_an_auto_dismissing_confirmation() {
        let seen = capture();
        notify_reload_outcome(Ok(()));
        let drafts = seen.borrow();
        assert_eq!(drafts.len(), 1);
        let n = drafts[0]
            .clone()
            .build(NotificationId::from_raw(1), Instant::now());
        assert_eq!(n.title, "Configuration reloaded");
        assert_eq!(
            n.severity,
            crate::notification::NotificationSeverity::Success
        );
        assert_eq!(n.dedup_key.as_deref(), Some("config-reload"));
        assert!(n.actions.is_empty());
        assert!(n.lifecycle.expires(), "success auto-dismisses");
    }

    #[test]
    fn a_failed_reload_raises_a_sticky_danger_with_retry() {
        let seen = capture();
        notify_reload_outcome(Err(ConfigError::Invalid {
            path: "config.toml".into(),
            message: "expected `=` at line 3".into(),
        }));
        let drafts = seen.borrow();
        assert_eq!(drafts.len(), 1);
        let n = drafts[0]
            .clone()
            .build(NotificationId::from_raw(1), Instant::now());
        assert_eq!(n.title, "Config reload failed");
        assert_eq!(n.severity, crate::notification::NotificationSeverity::Error);
        assert!(n.body.as_deref().unwrap().contains("line 3"));
        assert_eq!(n.dedup_key.as_deref(), Some("config-reload"));
        assert!(!n.lifecycle.expires(), "failure is sticky");
        assert_eq!(n.actions.len(), 1);
        assert_eq!(n.actions[0].intent.action, "reload_config");
        assert!(n.actions[0].dismiss_after, "Retry clears the toast");
    }
}

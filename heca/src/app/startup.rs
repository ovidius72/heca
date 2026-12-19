//! App startup and renderer/session initialization helpers.
//!
//! This module owns first-launch wiring so `main.rs` can focus on lifecycle
//! control flow rather than GPU/window/session bootstrapping details.

use crate::app::terminal_metrics::resolve_terminal_cell_size;
use crate::app_state::{self, AppState, InputMode};
#[cfg(test)]
use crate::pane_name;
use heca_config::theme::AppConfig;
use heca_core::layout::WindowView;
#[cfg(test)]
use heca_core::layout::{Pane as LayoutPane, PaneId, Session};
use heca_grid_ui::install_frame_request;
use heca_renderer::backdrop::Backdrop;
use heca_renderer::background::BackgroundLayer;
use heca_renderer::blur::Blur;
use heca_renderer::composite::Compositor;
use heca_renderer::grid::GridRenderer;
use heca_renderer::primitive::PrimitiveRenderer;
use heca_renderer::text::TextRenderer;
use std::sync::Arc;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

#[cfg(test)]
fn add_initial_pane(session: &mut Session, view: &mut WindowView) -> PaneId {
    let pane_id = PaneId(session.next_id());
    let pane = LayoutPane::new(pane_id, pane_name(pane_id));
    session.through_mut(view).add_pane(pane, None, true);
    pane_id
}

/// The layout's options, read from config — **the one place that mapping lives**.
///
/// Called at startup *and* on every `prefix+Shift+r`, because a setting the user can edit and only
/// the startup path reads is a setting that silently does not reload: `overview_gap` and
/// `overview_zoom_from` were both read once and never again, so changing them and
/// reloading appeared to do nothing at all.
pub(crate) fn layout_options_from(
    app_config: &AppConfig,
) -> heca_core::layout::types::LayoutOptions {
    use heca_core::layout::types::CenterFocusedColumn as C;
    heca_core::layout::types::LayoutOptions {
        gap: app_config.config.appearance.effective_workspace_gap() as f64,
        padding: app_config.config.appearance.workspace.effective_padding(),
        always_center_single_column: app_config.config.settings.always_center_single_column,
        column_focus: match app_config.config.settings.column_focus {
            heca_config::settings::ColumnFocus::Last => heca_core::layout::types::ColumnFocus::Last,
            heca_config::settings::ColumnFocus::Row => heca_core::layout::types::ColumnFocus::Row,
        },
        // Clamped like niri's, so a typo in a config file cannot produce a map at 4000% or 0%.
        overview_zoom_from: app_config
            .config
            .settings
            .overview_zoom_from
            .clamp(0.2, 4.0),
        overview_gap: app_config.config.settings.overview_gap.clamp(0.0, 1.0),
        float_size: app_config.config.settings.float_size.clamp(0.1, 1.0),
        move_slide_reach: app_config.config.settings.move_slide_reach.clamp(0.0, 1.0),
        drop_edge_reach: app_config.config.settings.drop_edge_reach.clamp(0.0, 0.5),
        center_focused_column: match app_config.config.settings.center_focused_column {
            heca_config::settings::CenterFocusedColumn::Never => C::Never,
            heca_config::settings::CenterFocusedColumn::OnOverflow => C::OnOverflow,
            heca_config::settings::CenterFocusedColumn::Always => C::Always,
        },
        ..Default::default()
    }
}

/// **How small the window may be made** — `[settings] window_min_width` / `window_min_height`.
/// The one place it is set: when the window opens and on every config reload.
pub(crate) fn apply_window_min_size(window: &Window, app_config: &AppConfig) {
    window.set_min_inner_size(Some(window_min_size(app_config)));
}

/// **The least size of the window**: what the user set, and never narrower than the panes' least
/// width plus the gap beside each sidebar — so however narrow the window is made, the panes keep
/// one column of room inside it and the sidebars are what gives way. A setting of 0 asks for no
/// minimum of the user's own.
pub(crate) fn window_min_size(app_config: &AppConfig) -> winit::dpi::LogicalSize<f64> {
    let (theme, font) = (&app_config.theme, app_config.config.font.size.ui);
    let (min_width, min_height) = app_config
        .config
        .settings
        .window_min_size()
        .unwrap_or_default();
    let px = |space: heca_grid_ui::style::Space| f64::from(space.resolve_in(font, theme));
    let gap = px(app_config.config.appearance.effective_sidebar_gap());
    // A gap beside each of the two sidebars, shown or squeezed.
    let frame_least = px(heca_core::layout::scrolling::least_column_width()) + gap + gap;
    winit::dpi::LogicalSize::new(f64::from(min_width).max(frame_least), f64::from(min_height))
}

/// Apply OS backdrop blur / vibrancy once after window creation, when enabled.
/// macOS = `NSVisualEffectView`; Windows = acrylic; Linux/other = no-op (the
/// effect is not portably available). Needs a transparent window (F2b) to show.
pub(crate) fn apply_window_vibrancy(
    window: &Window,
    appearance: &heca_config::appearance::AppearanceConfig,
) {
    let Some(vibrancy) = appearance.os_vibrancy() else {
        return;
    };
    #[cfg(target_os = "macos")]
    apply_macos_vibrancy(window, vibrancy);
    #[cfg(target_os = "windows")]
    {
        let _ = (
            vibrancy,
            window_vibrancy::apply_acrylic(window, Some((18, 18, 18, 125))),
        );
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (window, vibrancy); // no portable backdrop blur on Linux/other
    }
}

/// macOS backdrop blur done right. window-vibrancy adds the `NSVisualEffectView`
/// as a subview of winit's content view, which draws *over* wgpu's metal layer
/// and washes out the content. Reparenting the content view panics winit (it
/// owns its content view). So instead we insert the effect view as a **sibling
/// BEHIND** winit's content view, in the window's frame view (`superview`):
/// winit's view is left untouched, and where the transparent metal surface shows
/// through, the frosted effect view behind it is revealed.
#[cfg(target_os = "macos")]
fn apply_macos_vibrancy(window: &Window, vibrancy: heca_config::appearance::Vibrancy) {
    use heca_config::appearance::Vibrancy;
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
        NSVisualEffectState, NSVisualEffectView, NSWindowOrderingMode,
    };
    use objc2_foundation::MainThreadMarker;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let material = match vibrancy {
        Vibrancy::None => return,
        Vibrancy::Sidebar => NSVisualEffectMaterial::Sidebar,
        Vibrancy::HudWindow => NSVisualEffectMaterial::HUDWindow,
        Vibrancy::UnderWindowBackground => NSVisualEffectMaterial::UnderWindowBackground,
        Vibrancy::Popover => NSVisualEffectMaterial::Popover,
        Vibrancy::Menu => NSVisualEffectMaterial::Menu,
        Vibrancy::FullScreenUi => NSVisualEffectMaterial::FullScreenUI,
        Vibrancy::WindowBackground => NSVisualEffectMaterial::WindowBackground,
    };

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(h) = handle.as_raw() else {
        return;
    };
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let fill = NSAutoresizingMaskOptions::NSViewWidthSizable
        | NSAutoresizingMaskOptions::NSViewHeightSizable;

    // SAFETY: `h.ns_view` is winit's live content NSView. We only READ it
    // (superview/frame) and add a sibling behind it — we never reparent or mutate
    // winit's view, so winit's ownership is intact. Main thread (init/event loop).
    unsafe {
        let content_view: &NSView = h.ns_view.cast().as_ref();
        let Some(frame_view) = content_view.superview() else {
            return;
        };
        let frame = content_view.frame();

        let effect = NSVisualEffectView::initWithFrame(mtm.alloc(), frame);
        effect.setMaterial(material);
        effect.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        effect.setState(NSVisualEffectState::Active);
        effect.setAutoresizingMask(fill);
        frame_view.addSubview_positioned_relativeTo(
            &effect,
            NSWindowOrderingMode::NSWindowBelow,
            Some(content_view),
        );
    }
}

pub(crate) async fn init_state(
    app_config: &AppConfig,
    event_loop: &ActiveEventLoop,
    event_proxy: crate::app::events::WindowProxy,
    launch_mode: crate::app::cli::LaunchMode,
    program: &crate::WorkspaceApp,
) -> std::io::Result<Box<AppState>> {
    let redraw_proxy = event_proxy.clone();
    install_frame_request(move || {
        let _ = redraw_proxy.send_event(crate::app::events::AppEvent::RequestRedraw);
    });

    // **The host's one job in a declared context menu**: put it on screen. The
    // widget built it and the framework anchored it; only the host can reach a layer. Queued
    // rather than mounted here because this closure has no `&mut AppState` — the event loop drains
    // it before the next frame.
    use crate::app_state::PendingMenu;
    let pending_menus: std::rc::Rc<std::cell::RefCell<Vec<PendingMenu>>> = Default::default();
    let queue = pending_menus.clone();
    let menu_proxy = event_proxy.clone();
    heca_grid_ui::install_menu_sink(move |menu, anchor, subject| {
        queue.borrow_mut().push((menu, anchor, subject));
        let _ = menu_proxy.send_event(crate::app::events::AppEvent::RequestRedraw);
    });

    // **Where a widget's act goes.** The twin of the menu sink above, and the reason a widget no
    // longer needs a struct of host callbacks to do anything: it names the action, and this routes
    // it through the one dispatch door — the same permission rules and the same confirmation on
    // anything destructive that a keypress gets. A plugin's widget names an action the same way and
    // is judged identically.
    let intent_proxy = event_proxy.clone();
    heca_grid_ui::intent::install_intent_sink(move |intent| {
        let _ = intent_proxy.send_event(crate::app::events::AppEvent::ChromeIntent {
            source: crate::app::interaction::InteractionSource::MouseContent,
            intent: crate::app::interaction::InteractionIntent::View(intent),
        });
    });

    // **A drop nobody took**, queued the same way and for the same reason: the row owns the
    // gesture, but moving a pane between workspaces needs `&mut AppState`, which a sink has not.
    let pending_drops: std::rc::Rc<std::cell::RefCell<Vec<heca_grid_ui::drag::Dropped>>> =
        Default::default();
    let drops = pending_drops.clone();
    let drop_proxy = event_proxy.clone();
    heca_grid_ui::drag::install_drop_sink(move |dropped| {
        drops.borrow_mut().push(dropped);
        let _ = drop_proxy.send_event(crate::app::events::AppEvent::RequestRedraw);
    });

    let appearance = app_config.config.appearance.clone();
    crate::chrome::window::theme::apply_widget_settings(&appearance);
    let window_attrs = Window::default_attributes()
        .with_title(crate::entry::app_name::get())
        .with_window_icon(crate::entry::app_icon::window_icon())
        .with_inner_size({
            let (width, height) = app_config.config.settings.window_start_size();
            winit::dpi::LogicalSize::new(width as f64, height as f64)
        })
        .with_transparent(appearance.is_transparent());
    let window = Arc::new(
        event_loop
            .create_window(window_attrs)
            .expect("Failed to create window"),
    );
    apply_window_min_size(window.as_ref(), app_config);
    apply_window_vibrancy(window.as_ref(), &appearance);
    #[cfg(target_os = "macos")]
    crate::entry::app_icon::show_in_dock();
    let scale_factor = window.scale_factor();

    let gpu = heca_renderer::gpu::WindowGpu::new(
        window.clone(),
        "heca_device",
        appearance.is_transparent(),
    )
    .await;
    let surface_format = gpu.format();
    let heca_renderer::gpu::WindowGpu {
        surface,
        device,
        queue,
        config,
    } = gpu;
    let physical = window.inner_size();

    let mut primitive_renderer = PrimitiveRenderer::new(&device, surface_format);
    let image_renderer = heca_renderer::image::ImageRenderer::new(&device, surface_format);
    let ui_images = heca_renderer::ui_image::UiImages::new(&device, surface_format);
    let mut text_renderer = TextRenderer::new(&device, surface_format);
    text_renderer.set_scale_factor(scale_factor);
    text_renderer.set_target_size(physical.width, physical.height);
    text_renderer.set_font_family(app_config.config.font.family.ui_normal());
    text_renderer.set_screen_size(
        &queue,
        physical.width as f32 / scale_factor as f32,
        physical.height as f32 / scale_factor as f32,
    );
    let terminal_cell_size =
        resolve_terminal_cell_size(&mut text_renderer, &app_config.config.font);
    primitive_renderer.set_screen_size(
        &queue,
        physical.width as f32 / scale_factor as f32,
        physical.height as f32 / scale_factor as f32,
    );
    let mut grid_renderer = GridRenderer::new(&device, surface_format);
    grid_renderer.set_scale_factor(scale_factor);
    grid_renderer.set_target_size(physical.width, physical.height);
    grid_renderer.set_screen_size(
        &queue,
        physical.width as f32 / scale_factor as f32,
        physical.height as f32 / scale_factor as f32,
    );
    let compositor = Compositor::new(&device, surface_format, physical.width, physical.height);
    let blur = Blur::new(&device, surface_format, physical.width, physical.height);
    let backdrop = Backdrop::new(&device, surface_format);
    let background = BackgroundLayer::new(&device, surface_format, physical.width, physical.height);

    // **The panes' box is not known until the window is laid out**, so the view starts at the
    // whole window. The first frame lays the window grid out and hands the panes their cell
    // before it places a single pane, so this stand-in is never drawn.
    let viewport_size = heca_core::layout::types::Size::new(
        (physical.width as f32 / scale_factor as f32) as f64,
        (physical.height as f32 / scale_factor as f32) as f64,
    );
    let layout_options = layout_options_from(app_config);
    // One wake in flight at a time: the loop resets the latch as it starts the turn (`BackendWake`).
    let (waker, wake_latch) = crate::server::ServerWaker::latched({
        let proxy = event_proxy.clone();
        move || {
            let _ = proxy.send_event(crate::app::events::AppEvent::BackendWake);
        }
    });
    let (client, content) = crate::client::ClientState::connect(app_config, waker, launch_mode)?;
    let session = content.rebuild(client.session.id, layout_options);
    let view = WindowView::new(viewport_size, scale_factor);
    let focused_pane = session
        .through(&view)
        .active_workspace()
        .and_then(|workspace| workspace.active_pane())
        .map(|pane| pane.id);

    let terminal_layer_scratch =
        app_state::RetainedTerminalScratch::new(&device, config.format, 1, 1);

    // Region visibility/width lives in chrome_state (was SidebarState). Build it
    // first so the ChromeHost can share its event bus.
    // Whether each region is shown is ONE state, `chrome_state.is_visible(region)`. `[settings]
    // show_*` is only where it starts; the toggles flip it and a config reload sets it back.
    let chrome_state =
        crate::chrome::SharedChromeState::from_appearance(&app_config.config.appearance);
    heca_grid_ui::WindowContext::install_mount_context(crate::MountCx::new(chrome_state.events()));
    crate::AppStore::install(&chrome_state);
    chrome_state.apply_visibility(&crate::chrome::shown_from_settings(
        &app_config.config.settings,
    ));
    let mut chrome_host = crate::chrome::ChromeHost::new(chrome_state.events());
    // Register the first built-in provider, seating the `workspaces` container in
    // `LeftSidebar`. This is not bookkeeping: the render path builds each region's body
    // from whatever the host has seated in it (`chrome::build_region_content`), so this
    // registration is *why* there is a workspace tree in the sidebar at all. Move the
    // container to the right region and its UI goes with it.
    use crate::chrome::regions;
    use crate::providers::WorkspacesContainerProvider as Workspaces;
    // `sidebar.left` is only where it goes when the user's `[[docks]]` says nothing; the shipped
    // default entry is in config.default.toml, the one place for defaults.
    // A recipe, so a reload that brings the dock back from `"none"` can make it again.
    regions("sidebar.left").append(|| Workspaces::new("workspaces"));

    // Everything named above is queued — which is the point: a plugin adding a container at load
    // time writes the same call and does not have to find the host. This applies it, once, with the
    // user's `[[docks]]` deciding where each dock starts. A `regions(..)` call made later is applied
    // by the host at the next frame (`apply_pending`), like any other.
    chrome_host.mount_pending(&app_config.config.docks);

    // The same for the bars: heca's own items go in through the door a plugin uses, then the user's
    // `[[bar_items]]` decides where each starts. A `bars(..)` call after this is applied on the next
    // frame.
    crate::chrome::register_bar_defaults();
    let mut bars = crate::chrome::BarHost::new();
    bars.mount_pending(&app_config.config.bar_items);

    // Loaded from disk when `[settings] search_history` allows it; a missing, corrupt or
    // unknown-version file is simply an empty store, so a first run and a broken file behave
    // identically and neither can stop the launch. The baseline that comes with it is what lets a
    // later save merge with another instance instead of overwriting it.
    let loaded_search = {
        let caps = heca_grid_ui::search::Caps {
            history: app_config.config.settings.search_history_size,
            usage: app_config.config.settings.search_usage_size,
        };
        match (
            app_config.config.settings.search_history,
            crate::search_state::default_path(),
        ) {
            (true, Some(path)) => crate::search_state::load(&path, caps),
            _ => (
                heca_grid_ui::search::SearchStore::with_caps(caps),
                crate::search_state::Baseline::default(),
            ),
        }
    };

    let window_focused = window.has_focus();
    let mut state = Box::new(AppState {
        wake_latch,
        frame_asked: false,
        hidden_read_at: None,
        window,
        event_proxy,
        surface,
        device,
        queue,
        surface_config: config,
        primitive_renderer,
        text_renderer,
        image_renderer,
        ui_images,
        grid_renderer,
        compositor,
        terminal_layers: std::collections::HashMap::new(),
        terminal_layer_scratch,
        blur,
        backdrop,
        background,
        client,
        view: heca_core::layout::WindowViews::new(view),
        windows: Vec::new(),
        last_reported_view: None,
        last_presence: None,
        session,
        session_dialog: None,
        theme: app_config.theme.clone(),
        appearance,
        settings: crate::app_state::WindowSettings::from_config(app_config),
        // Loaded from disk when `[settings] search_history` allows it; a missing, corrupt or
        // unknown-version file is simply an empty store, so a first run and a broken file behave
        // identically and neither can stop the launch.
        search_store: std::rc::Rc::new(std::cell::RefCell::new(loaded_search.0)),
        search_saved_revision: 0,
        search_baseline: loaded_search.1,
        font_config: app_config.config.font.clone(),
        terminal_cell_size,
        has_animated_images: false,
        app_font_zoom: 0.0,
        terminal_zoom: Default::default(),
        scale_factor,
        needs_redraw: true,
        repaint: Default::default(),
        status_note: None,
        focused_pane,
        input_mode: InputMode::Normal,
        workspace_ui: program.is_workspace(),
        workspace_surface: Default::default(),
        window_root: heca_grid_ui::runtime::WindowTree::new(
            program.window_tree(),
            Default::default(),
        ),
        chrome_tree: None,
        terminals: std::collections::HashMap::new(),
        terminal_presses: Default::default(),
        terminal_wheel: Default::default(),
        frame_times: crate::app::frame_times::FrameTimes::from_env(),
        layers: crate::chrome::LayerRegistry::default(),
        added_layers: crate::entry::AddedLayers::default(),
        pane_buttons: crate::chrome::PaneButtons::from_startup(),
        pane_chips: crate::chrome::PaneChips::from_startup(),
        pane_lines: crate::chrome::PaneRowLines::from_startup(),
        overlays: crate::chrome::OverlayHost::default(),
        // Filled in `resumed`, from the built keymaps, once every layer — including the
        // components' and any plugin's — has actually bound.
        action_shortcuts: crate::chrome::ActionShortcuts::default(),
        action_catalog: crate::actions::ActionCatalog::with_builtins(),
        context_menu_registry: crate::chrome::ContextMenuRegistry::with_builtins(),
        // Region visibility/width now lives in chrome_state (was SidebarState).
        chrome_state,
        chrome_host,
        bars,
        mouse: app_state::MouseState::new(),
        modifiers: winit::keyboard::ModifiersState::default(),
        selection: app_state::SelectionState::new(),
        widget_frame_due: None,
        last_focused: None,
        pane_keyboard_wanted: None,
        last_visited_ws: None,
        last_visited_pane_per_ws: Default::default(),
        expose_cursor_per_ws: Default::default(),
        expose_cursor_ws: None,
        offered_letters: Default::default(),
        remembered_letters: Default::default(),
        places_open: false,
        prefix_entered_at: None,
        prefix: crate::app_state::PrefixKey::from_config(&app_config.config.keys),
        widget_keymap: crate::app::registry::build_widget_keymap(&app_config.config),
        pending_menus: pending_menus.clone(),
        pending_drops: pending_drops.clone(),
        pending_reload: Some(crate::app_state::ReloadReason::Session),
        window_focused,
        window_occluded: false,
        gpu_retirement: Default::default(),
        system_title: crate::entry::app_name::get().to_owned(),
        current_cursor: winit::window::CursorIcon::Default,
        notification_pick_open: heca_reactive::signal(false),
        notification_hovered: heca_reactive::signal(false),
        notifications: Vec::new(),
        open_palette: None,
        notification_hover_sent: false,
        notification_room: heca_reactive::signal(0),
        notification_room_sent: 0,
        toasts: heca_reactive::signal(Vec::new()),
        notification_max_lines: heca_reactive::signal(
            app_config
                .config
                .settings
                .notification_system
                .max_lines
                .max(1),
        ),
    });
    // Mount the toast stack. After the state literal (needs `notifications` /
    // `notification_pick_open` to already exist) and before providers register their own
    // actions/layers, so a producer that raises a notification on its very first frame has
    // somewhere for it to land.
    let events = state.event_proxy.clone();
    state.layers.connect(events);
    crate::chrome::mount_notification_stack(&mut state);
    // Install the raise sink. `Notification::send` posts through this; the app
    // reads it here, posting `AppEvent::RaiseNotification` so the host (not the caller) stamps
    // the time when the event loop actually processes it.
    {
        let event_proxy = state.event_proxy.clone();
        crate::notification::install_notification_sink(move |draft| {
            let _ =
                event_proxy.send_event(crate::app::events::AppEvent::RaiseNotification { draft });
        });
    }
    // Register the exposé under `heca.expose`, hidden, so `toggle_layer` has something to reach
    // from the very first frame. Re-registering is the rebuild path when the session's shape
    // changes; see `app::expose::register`.
    crate::app::expose::register(&mut state);
    if state.client.session.status == crate::server::sessions::SessionStatus::Terminated {
        crate::handlers::session_unavailable(&mut state, false);
    }
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::add_initial_pane;
    use heca_core::layout::{
        Session, WindowView,
        types::{LayoutOptions, SessionId, Size},
    };

    /// **The initial pane draws from the session counter, so its id is never handed out again.**
    ///
    /// Asserted as "the counter has moved past it" rather than "by exactly one": creating a pane
    /// also creates the column holding it, and a column id is allocated from the same counter now
    /// that it is a real identity rather than a number derived from the column count.
    #[test]
    fn initial_pane_consumes_session_id_counter() {
        let mut session = Session::new(SessionId(1), LayoutOptions::default());
        let mut view = WindowView::new(Size::new(1280.0, 800.0), 1.0);

        let first = add_initial_pane(&mut session, &mut view);
        let second = session.next_id();

        assert!(second > first.0, "the counter must never reissue {first:?}");
    }
}

#[cfg(test)]
mod column_focus_tests {
    use super::layout_options_from;
    use heca_config::loader::AppConfig;
    use heca_core::layout::testing::Windowed;
    use heca_core::layout::types::{ColumnFocus, Size};
    use heca_core::layout::{Pane, PaneId};

    fn from_toml(text: &str) -> AppConfig {
        // The same layering the loader does: the embedded defaults, the user's text over them.
        let config = heca_config::loader::config_from_layers(text).expect("the config parses");
        AppConfig {
            config,
            theme: Default::default(),
            theme_problems: Vec::new(),
        }
    }

    /// **A reload reaches the workspaces that already exist**: they keep their own copy of the
    /// options, so the edited setting must be written to each, not only to the session.
    #[test]
    fn a_reload_changes_the_options_of_the_workspaces_that_already_exist() {
        let mut window = Windowed::new(Size::new(1000.0, 800.0), 1.0);
        window
            .session
            .set_options(layout_options_from(&from_toml("")));
        window.m().add_pane(Pane::new(PaneId(1), ""), None, true);
        assert_eq!(
            window.session.workspaces[0].scrolling.options.column_focus,
            ColumnFocus::Last
        );
        window.session.set_options(layout_options_from(&from_toml(
            "[settings]\ncolumn_focus = \"row\"",
        )));
        assert_eq!(
            window.session.workspaces[0].scrolling.options.column_focus,
            ColumnFocus::Row
        );
        assert_eq!(window.session.options.column_focus, ColumnFocus::Row);
    }

    /// **`column_focus = "row"` in `[settings]` reaches the layout and decides where focus lands**,
    /// from the config text to the window's focus move — the call the key's handler makes.
    #[test]
    fn column_focus_from_the_config_text_decides_where_focus_lands() {
        for (text, want) in [
            ("", PaneId(11)),
            ("[settings]\ncolumn_focus = \"last\"", PaneId(11)),
            ("[settings]\ncolumn_focus = \"row\"", PaneId(1)),
        ] {
            let mut window = Windowed::new(Size::new(1000.0, 800.0), 1.0);
            window
                .session
                .set_options(layout_options_from(&from_toml(text)));
            window.m().add_pane(Pane::new(PaneId(1), ""), None, true);
            window.m().add_pane(Pane::new(PaneId(3), ""), None, true);
            let mut ws = window.ws();
            ws.scroll_mut()
                .add_pane_to_column(0, Some(1), Pane::new(PaneId(11), ""), false);
            ws.scroll_mut().focus_pane_in(0, 1); // b was the last used on the left
            ws.scroll_mut().activate_column(1);
            ws.scroll_mut().focus_pane_in(1, 0);
            assert!(window.m().focus_left());
            let landed = window
                .l()
                .active_workspace()
                .and_then(|ws| ws.scroll().active_pane().map(|p| p.id));
            assert_eq!(landed, Some(want), "{text:?} ({:?})", ColumnFocus::Row);
        }
    }

    /// **At workspace padding 0 every edge pane's whole frame lies inside the area** — a frame is
    /// drawn inside its pane's box, so the top pane's top, the bottom stacked pane's bottom, the
    /// first column's left and the last column's right edge each touch the area's edge, from the
    /// config text to where the panes are laid out.
    #[test]
    fn at_padding_zero_every_edge_panes_whole_frame_lies_inside_the_area() {
        heca_core::clock::hold();
        let mut window = Windowed::new(Size::new(1000.0, 800.0), 1.0);
        window.session.set_options(layout_options_from(&from_toml(
            "[appearance.pane]\nborder_width = 3.0",
        )));
        window.m().add_pane(Pane::new(PaneId(1), ""), None, true);
        window.m().add_pane(Pane::new(PaneId(2), ""), None, true);
        window
            .ws()
            .scroll_mut()
            .add_pane_to_column(0, Some(1), Pane::new(PaneId(11), ""), false);
        heca_core::clock::advance(std::time::Duration::from_secs(5));
        let layout = window.l();
        let space = layout.active_workspace().expect("a workspace").scroll();
        // The window's whole box: no bars or sidebars in this window.
        let area = heca_core::layout::Rectangle::from_size(Size::new(1000.0, 800.0));
        let rects: Vec<_> = space
            .panes_with_positions()
            .into_iter()
            .map(|(_, r)| r)
            .collect();
        let close = |a: f64, b: f64| (a - b).abs() < 0.01;
        let left = rects.iter().map(|r| r.loc.x).fold(f64::INFINITY, f64::min);
        let right = rects.iter().map(|r| r.loc.x + r.size.w).fold(0.0, f64::max);
        let top = rects.iter().map(|r| r.loc.y).fold(f64::INFINITY, f64::min);
        let bottom = rects.iter().map(|r| r.loc.y + r.size.h).fold(0.0, f64::max);
        assert!(close(left, area.loc.x), "left frame at the edge: {rects:?}");
        assert!(
            close(right, area.loc.x + area.size.w),
            "right frame: {rects:?}"
        );
        assert!(close(top, area.loc.y), "top frame: {rects:?}");
        assert!(
            close(bottom, area.loc.y + area.size.h),
            "bottom frame: {rects:?}"
        );
    }

    /// **At workspace gap 0 and padding 0 two pane frames touch and never overlap, and every frame
    /// lies whole inside the area** — a frame is drawn inside its pane's box; from the config text:
    /// wide plain borders and the same with corner brackets, while the focus moves round the panes,
    /// which moves nothing.
    #[test]
    fn at_gap_and_padding_zero_pane_frames_touch_and_never_overlap_from_the_config() {
        heca_core::clock::hold();
        let configs = [
            "[appearance.pane]\nborder_width = 8.0",
            "[appearance.pane]\nborder_width = 8.0\nborder_style = \"bracketed\"",
            "[appearance.pane]\nborder_width = 5.0",
        ];
        for pane in configs {
            let text = format!("[appearance.workspace]\ngap = 0\npadding = 0\n{pane}");
            let options = layout_options_from(&from_toml(&text));
            let mut window = Windowed::new(Size::new(1000.0, 800.0), 1.0);
            window.session.set_options(options);
            window.m().add_pane(Pane::new(PaneId(1), ""), None, true);
            window.m().add_pane(Pane::new(PaneId(2), ""), None, true);
            window.ws().scroll_mut().add_pane_to_column(
                0,
                Some(1),
                Pane::new(PaneId(11), ""),
                false,
            );
            let mut seen = None;
            for step in 0..4 {
                match step {
                    1 => drop(window.m().focus_left()),
                    2 => drop(window.m().focus_down()),
                    3 => drop(window.m().focus_up()),
                    _ => {}
                }
                heca_core::clock::advance(std::time::Duration::from_secs(5));
                let layout = window.l();
                let space = layout.active_workspace().expect("a workspace").scroll();
                let mut rects: Vec<_> = space.panes_with_positions();
                rects.sort_by_key(|(id, _)| id.0);
                let frames: Vec<_> = rects
                    .iter()
                    // A frame is drawn inside its pane's box.
                    .map(|(_, r)| *r)
                    .collect();
                let e = 0.01;
                for f in &frames {
                    assert!(
                        f.loc.x >= -e
                            && f.loc.y >= -e
                            && f.loc.x + f.size.w <= 1000.0 + e
                            && f.loc.y + f.size.h <= 800.0 + e,
                        "{text}: the frame {f:?} lies whole inside the area"
                    );
                }
                for (i, a) in frames.iter().enumerate() {
                    for b in &frames[i + 1..] {
                        let w = (a.loc.x + a.size.w).min(b.loc.x + b.size.w) - a.loc.x.max(b.loc.x);
                        let h = (a.loc.y + a.size.h).min(b.loc.y + b.size.h) - a.loc.y.max(b.loc.y);
                        assert!(!(w > e && h > e), "{text}: {a:?} and {b:?} share pixels");
                    }
                }
                // Focus moves nothing: the scroll aside, every pane keeps its size and its place
                // relative to the others.
                let shape: Vec<_> = rects
                    .iter()
                    .map(|(_, r)| (r.loc.x - rects[0].1.loc.x, r.loc.y, r.size.w, r.size.h))
                    .collect();
                match &seen {
                    None => seen = Some(shape),
                    Some(before) => assert_eq!(before, &shape, "{text}: focus moved a pane"),
                }
            }
        }
    }
}

//! Native bootstrap shared by the public entry points.

use crate::{HecaApp, LoopEvent, Root, RootConfig, WorkspaceApp};
use winit::event_loop::{ControlFlow, EventLoop};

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
        let config = self
            .icon
            .map_or_else(RootConfig::new, |icon| RootConfig::new().icon(icon));
        Root::new(self.name)
            .config(config)
            .render(WorkspaceApp::new());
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
    Root::new(app_name).render(WorkspaceApp::new());
}

pub(crate) fn launch(name: String, content: WorkspaceApp) {
    crate::entry::app_name::set(name);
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
    let mut app = HecaApp::new(event_proxy, crate::app::cli::launch_mode(&args), content);
    event_loop
        .run_app(&mut app)
        .expect("Failed to run event loop");
    if let Some(error) = app.startup_error {
        // Said where it will be seen — also when heca was opened from the Dock, with no terminal.
        crate::app::startup_notice::show("heca could not open", &error.to_string());
        std::process::exit(1);
    }
}

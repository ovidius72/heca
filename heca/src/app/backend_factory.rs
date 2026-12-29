//! Backend creation helpers.
//!
//! The app prefers real PTY-backed terminals and falls back to the fake backend
//! only when terminal startup fails on the current machine.

use heca_config::theme::Theme;
use heca_core::backend::{
    FakeBackend, PaneBackend, ShellIntegrationAssets, TerminalBackend, TerminalBackendOptions,
    TerminalPaletteDefaults,
};
use std::sync::{Arc, OnceLock};

use crate::app::backend_store::{Program, SpawnError, TerminalSpec};
use crate::chrome::panes::terminal::Grid;
use heca_config::theme::AppConfig;
use heca_core::layout::Size;

pub(crate) const FALLBACK_TERMINAL_GRID: (usize, usize) = (80, 24);

/// **The grid a terminal's box will hold**, worked out by the one rule that fits cells to a box
/// (`Grid::fit`) so the size a process starts with is the size the terminal later reports. Until the
/// cell size is known there is nothing to divide by, and the answer is [`FALLBACK_TERMINAL_GRID`].
pub(crate) fn estimate_terminal_grid(
    width: f64,
    height: f64,
    cell_size: (f32, f32),
) -> (usize, usize) {
    Grid::fit(Size::new(width, height), cell_size)
        .map_or(FALLBACK_TERMINAL_GRID, |grid| (grid.cols, grid.rows))
}

/// **What every terminal process is started with that the configuration decides**, gathered in one
/// place so no caller threads the theme, the scrollback and the shell-integration choice by hand.
/// The server holds it: set from the configuration at start and again on every reload.
#[derive(Clone, Debug)]
pub(crate) struct TerminalSettings {
    pub(crate) agents: Option<heca_core::agent::AgentOptions>,
    pub(crate) agent_feedback: heca_config::settings::AgentsConfig,
    pub(crate) theme: Theme,
    pub(crate) shell_integration: bool,
    pub(crate) scrollback: usize,
    pub(crate) scroll_animations: bool,
    pub(crate) link_detection: bool,
    pub(crate) images: bool,
    /// How a terminal's size is chosen when several windows show it at once.
    pub(crate) pane_size: heca_config::settings::PaneSize,
    /// The folder a new workspace's shell starts in, as written (`~` allowed).
    pub(crate) new_workspace_cwd: String,
    /// `[settings] notification_quiet_exit_codes`: the command endings that ask for no attention.
    pub(crate) quiet_exit_codes: Vec<i32>,
}

impl TerminalSettings {
    /// What the configuration says — the one mapping, used at start and on reload alike.
    pub(crate) fn from_config(app_config: &AppConfig) -> Self {
        let settings = &app_config.config.settings;
        Self {
            agents: crate::agent::options(&settings.agents),
            agent_feedback: settings.agents.clone(),
            theme: app_config.theme.clone(),
            shell_integration: settings.shell_integration,
            scrollback: settings.terminal_scrollback_lines,
            scroll_animations: settings.terminal_scroll_animations,
            link_detection: app_config.config.appearance.terminal.link_detection,
            images: app_config.config.appearance.terminal.images,
            pane_size: settings.pane_size,
            new_workspace_cwd: settings.new_workspace_cwd.clone(),
            quiet_exit_codes: settings.notification_quiet_exit_codes.clone(),
        }
    }
}

/// **Everything one terminal process is started with**: the configured settings, how it wakes the
/// app when its output changes, and the cell size of the window that asked for it.
pub(crate) struct LaunchSettings<'a> {
    pub(crate) terminal: &'a TerminalSettings,
    /// The callback a terminal calls on new output, to wake the loop that owns the server. `None`
    /// where there is no loop to wake (a test). Owned so it can cross to the process's reader thread.
    pub(crate) wake_on_output: Option<Arc<dyn Fn() + Send + Sync>>,
    pub(crate) cell_size: (f32, f32),
}

/// How a terminal process is built from what it starts with — [`launch`] in the app; a test that
/// drives the server hands it one that starts nothing.
pub(crate) type Launch =
    fn(&LaunchSettings<'_>, &TerminalSpec) -> Result<Box<dyn PaneBackend>, SpawnError>;

/// **Build the process a spec describes.** Private to the store's door
/// ([`BackendStore::ensure`](crate::app::backend_store::BackendStore::ensure)): nothing else starts
/// a terminal.
pub(crate) fn launch(
    settings: &LaunchSettings,
    spec: &TerminalSpec,
) -> Result<Box<dyn PaneBackend>, SpawnError> {
    let (cols, rows) = spec.grid;
    let mut backend = match &spec.program {
        Program::Recorded(process) => {
            let mut options = terminal_backend_options(
                &settings.terminal.theme,
                settings.wake_on_output.clone(),
                false,
                settings.terminal.scrollback,
                settings.terminal.scroll_animations,
            );
            options.cwd = process.cwd.clone();
            options.agents = settings.terminal.agents.clone();
            TerminalBackend::with_process(
                cols,
                rows,
                settings.cell_size.0,
                settings.cell_size.1,
                process,
                options,
            )
            .map(|backend| Box::new(backend) as Box<dyn PaneBackend>)
            .map_err(|error| SpawnError(error.to_string()))?
        }
        Program::Shell => {
            let mut options = terminal_backend_options(
                &settings.terminal.theme,
                settings.wake_on_output.clone(),
                settings.terminal.shell_integration,
                settings.terminal.scrollback,
                settings.terminal.scroll_animations,
            );
            options.cwd = spec.cwd.clone();
            options.agents = settings.terminal.agents.clone();
            create_terminal_backend_with_options(cols, rows, settings.cell_size, options)
        }
        Program::Command(command) => {
            // Direct command panes spawn a concrete program inside the PTY; shell integration is
            // intentionally disabled because OSC prompt/cwd hooks are a shell concern and would
            // only add noise here.
            let mut options = terminal_backend_options(
                &settings.terminal.theme,
                settings.wake_on_output.clone(),
                false,
                settings.terminal.scrollback,
                settings.terminal.scroll_animations,
            );
            options.cwd = spec.cwd.clone();
            options.agents = settings.terminal.agents.clone();
            create_command_backend_with_options(cols, rows, settings.cell_size, command, options)
                .map_err(SpawnError)?
        }
    };
    backend.set_link_detection(settings.terminal.link_detection);
    backend.set_image_capture(settings.terminal.images);
    Ok(backend)
}

pub(crate) fn terminal_palette_defaults(theme: &Theme) -> Option<TerminalPaletteDefaults> {
    let palette_defaults = TerminalPaletteDefaults {
        foreground: theme
            .terminal_foreground
            .map(|color| [color.r, color.g, color.b, color.a]),
        background: theme
            .terminal_background
            .map(|color| [color.r, color.g, color.b, color.a]),
        cursor_fg: theme
            .terminal_cursor_foreground
            .map(|color| [color.r, color.g, color.b, color.a]),
        cursor_bg: theme
            .terminal_cursor_background
            .map(|color| [color.r, color.g, color.b, color.a]),
        cursor_border: theme
            .terminal_cursor_border
            .map(|color| [color.r, color.g, color.b, color.a]),
        selection_fg: theme
            .terminal_selection_foreground
            .map(|color| [color.r, color.g, color.b, color.a]),
        selection_bg: theme
            .terminal_selection_background
            .map(|color| [color.r, color.g, color.b, color.a]),
        ansi: theme
            .terminal_ansi
            .map(|colors| colors.map(|color| [color.r, color.g, color.b, color.a])),
        brights: theme
            .terminal_brights
            .map(|colors| colors.map(|color| [color.r, color.g, color.b, color.a])),
    };
    if palette_defaults.foreground.is_some()
        || palette_defaults.background.is_some()
        || palette_defaults.cursor_fg.is_some()
        || palette_defaults.cursor_bg.is_some()
        || palette_defaults.cursor_border.is_some()
        || palette_defaults.selection_fg.is_some()
        || palette_defaults.selection_bg.is_some()
        || palette_defaults.ansi.is_some()
        || palette_defaults.brights.is_some()
    {
        Some(palette_defaults)
    } else {
        None
    }
}

fn terminal_backend_options(
    theme: &Theme,
    wake_on_output: Option<Arc<dyn Fn() + Send + Sync>>,
    shell_integration_enabled: bool,
    scrollback_size: usize,
    scroll_animations: bool,
) -> TerminalBackendOptions {
    // Written either way: with shell integration off they are there to source by hand.
    let shell_integration = shell_integration_assets().filter(|_| shell_integration_enabled);
    TerminalBackendOptions {
        agents: None,
        palette_defaults: terminal_palette_defaults(theme),
        wake_on_output,
        shell_integration,
        scrollback_size,
        scroll_animations,
        // The user's own `$SHELL` — this is a pane they opened, so their interactive rc is exactly
        // what they expect. Only tests pin a shell (see `TerminalBackendOptions::shell_override`).
        shell_override: None,
        cwd: None,
    }
}

fn create_terminal_backend_with_options(
    cols: usize,
    rows: usize,
    cell_size: (f32, f32),
    options: TerminalBackendOptions,
) -> Box<dyn PaneBackend> {
    let (cell_w, cell_h) = cell_size;
    match TerminalBackend::with_options(cols, rows, cell_w, cell_h, options) {
        Ok(backend) => Box::new(backend),
        Err(_err) => {
            #[cfg(debug_assertions)]
            eprintln!(
                "[heca] warning: failed to create TerminalBackend ({_err}); falling back to FakeBackend"
            );
            Box::new(FakeBackend::with_cell_size(cols, rows, cell_w, cell_h))
        }
    }
}

fn create_command_backend_with_options(
    cols: usize,
    rows: usize,
    cell_size: (f32, f32),
    command: &str,
    options: TerminalBackendOptions,
) -> Result<Box<dyn PaneBackend>, String> {
    let (cell_w, cell_h) = cell_size;
    match TerminalBackend::with_command(cols, rows, cell_w, cell_h, command, options) {
        Ok(backend) => Ok(Box::new(backend)),
        Err(err) => {
            // The PTY itself could not be opened / the shell could not be spawned. (A command
            // that simply does not exist still spawns — the shell exits 127 and the pane's
            // exit-code notification reports that.) Hand the message back so the server's
            // `spawn_command` can raise a sticky danger toast instead of silently substituting an
            // inert FakeBackend.
            eprintln!("[heca] failed to spawn command pane ({command}): {err}");
            Err(err.to_string())
        }
    }
}

fn shell_integration_assets() -> Option<ShellIntegrationAssets> {
    static SHELL_ASSETS: OnceLock<Result<ShellIntegrationAssets, String>> = OnceLock::new();
    match SHELL_ASSETS.get_or_init(materialize_shell_integration_assets) {
        Ok(assets) => Some(assets.clone()),
        Err(_err) => {
            #[cfg(debug_assertions)]
            eprintln!(
                "[heca] warning: failed to materialize shell integration assets ({_err}); spawning bare shells"
            );
            None
        }
    }
}

/// heca writes these files itself at every start, so they live in its data folder — beside its other
/// files, and in a test run's own folder — never among the user's settings.
fn materialize_shell_integration_assets() -> Result<ShellIntegrationAssets, String> {
    let root = heca_config::state_file::data_folder("runtime")
        .ok_or("no data folder")?
        .join("shell-integration");
    ShellIntegrationAssets::write_to(&root).map_err(|err| err.to_string())
}

#[cfg(test)]
mod grid_estimate_tests {
    use super::*;

    #[test]
    fn a_process_starts_at_the_size_the_terminal_will_report() {
        let (room, cell) = ((803.0, 487.0), (8.0, 16.0));
        let reported = Grid::fit(Size::new(room.0, room.1), cell).expect("a size");
        assert_eq!(
            estimate_terminal_grid(room.0, room.1, cell),
            (reported.cols, reported.rows)
        );
    }

    #[test]
    fn no_cell_size_yet_is_the_fallback_grid() {
        assert_eq!(
            estimate_terminal_grid(800.0, 400.0, (0.0, 0.0)),
            FALLBACK_TERMINAL_GRID
        );
    }
}

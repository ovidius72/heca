use crate::keys::KeysConfig;
use crate::programs::{ProgramMeta, ProgramsConfig};
use crate::settings::SettingsConfig;
use crate::theme::{self, Theme};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

mod project;
mod sources;
pub mod unread;

pub use project::{
    ProjectFile, project_config_path, read_project, read_project_in, read_project_with,
};
pub use sources::{ConfigSource, ConfigSources, config_sources};

// ═══════════════════════════════════════════════════════════════════════════════
//  Embedded default config (single source of truth)
// ═══════════════════════════════════════════════════════════════════════════════

/// Non-keybinding defaults (`[settings]`, `[appearance]`, `[font]`, `[program]`).
/// Embedded at build time so the defaults are always parseable and complete by
/// construction — a malformed file panics on startup (guarded by tests).
pub(crate) const CONFIG_DEFAULT: &str = include_str!("../../../config.default.toml");

/// Keybinding defaults (`[keys]` only). Embedded at build time alongside
/// [`CONFIG_DEFAULT`]; the two cover disjoint TOML sections.
pub(crate) const KEYS_DEFAULT: &str = include_str!("../../../keybindings.default.toml");

/// Parse the defaults into a single merged `toml::Value` (the base every user config is layered
/// over): heca's two embedded files — disjoint top-level sections (`config.default.toml` →
/// settings/appearance/font/program; `keybindings.default.toml` → keys), so a clean union — and then
/// every extension's shipped defaults ([`crate::extension_defaults`]), so they are defaults too.
fn embedded_base() -> toml::Value {
    let config: toml::Value =
        toml::from_str(CONFIG_DEFAULT).expect("embedded config.default.toml must be valid TOML");
    let keys: toml::Value =
        toml::from_str(KEYS_DEFAULT).expect("embedded keybindings.default.toml must be valid TOML");
    crate::extension_defaults::layered_onto(deep_merge(config, keys))
}

/// Parse the default `[keys]` table — heca's and every extension's — into a [`KeysConfig`]. Used as
/// the single source for [`KeysConfig::default`] (no recursion: it deserializes the table directly,
/// never calling back into the `Default` impl).
pub(crate) fn parse_default_keys() -> KeysConfig {
    embedded_base()
        .get("keys")
        .cloned()
        .expect("embedded keybindings.default.toml must contain a [keys] table")
        .try_into()
        .expect("embedded keybindings.default.toml [keys] must match the KeysConfig schema")
}

/// Parse the embedded `[program]` catalog into the raw entry map. Used as the
/// single source for [`ProgramsConfig::default`]. Deserializes into the plain map
/// type (not [`ProgramsConfig`]) so it never recurses through the catalog's
/// `Deserialize`/`Default` path.
pub(crate) fn parse_default_program_entries() -> HashMap<String, ProgramMeta> {
    let value: toml::Value =
        toml::from_str(CONFIG_DEFAULT).expect("embedded config.default.toml must be valid TOML");
    match value.get("program") {
        Some(program) => program
            .clone()
            .try_into()
            .expect("embedded config.default.toml [program] must match the catalog schema"),
        None => HashMap::new(),
    }
}

/// **The one key-by-key merge** — `heca_theme::deep_merge`, the same one a theme uses over the
/// theme it inherits. Every layer of configuration goes through it — the embedded defaults, the
/// user's files and the project's `.heca/config.toml` — so two layers can never disagree about what
/// "merge" means.
pub use heca_theme::deep_merge;

/// **The configuration the embedded defaults and one user file's text make** — what the loader
/// builds from disk, from a string: a test of "what does this config text do" needs no file.
pub fn config_from_layers(user: &str) -> Result<Config, toml::de::Error> {
    let user: toml::Value = toml::from_str(user)?;
    deep_merge(embedded_base(), user).try_into()
}

/// Errors that can occur when loading the configuration file.
#[derive(Debug)]
#[non_exhaustive]
pub enum ConfigError {
    /// No config file found in any search path.
    NotFound,
    /// Config file parsed, but semantic validation failed.
    Invalid { path: PathBuf, message: String },
    /// Config file found but could not be parsed as valid TOML.
    Parse {
        path: PathBuf,
        // Boxed so `ConfigError` (the `Err` of every loader function) stays small.
        source: Box<toml::de::Error>,
    },
    /// Config file could not be read from disk.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::NotFound => write!(f, "no config file found"),
            ConfigError::Invalid { path, message } => {
                write!(f, "invalid config in {}: {message}", path.display())
            }
            ConfigError::Parse { path, source } => {
                write!(f, "parse error in {}: {source}", path.display())
            }
            ConfigError::Io { path, source } => {
                write!(f, "io error reading {}: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ConfigError::NotFound => None,
            ConfigError::Invalid { .. } => None,
            ConfigError::Parse { source, .. } => Some(source),
            ConfigError::Io { source, .. } => Some(source),
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Config
// ═══════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub settings: SettingsConfig,
    #[serde(default)]
    pub appearance: crate::appearance::AppearanceConfig,
    /// Structured font configuration (families + sizes), decoupled from the
    /// color theme. See [`crate::font::FontConfig`].
    #[serde(default)]
    pub font: crate::font::FontConfig,
    #[serde(default, rename = "program", alias = "programs")]
    pub programs: ProgramsConfig,
    #[serde(default)]
    pub keys: KeysConfig,
    /// `[confirm]` — per-action confirmation toggles (generic, keyed by action name).
    #[serde(default)]
    pub confirm: crate::confirm::ConfirmConfig,
    /// `[[docks]]` — **where each dock goes and in what order**: one entry per kind of dock
    /// (`name`), or per dock (`name` + `id`), with `location` and `order`. See [`crate::docks`].
    /// Applied as the window starts and again on every reload, to the docks whose entry changed.
    #[serde(default)]
    pub docks: Vec<crate::docks::DockEntry>,
    /// `[[bar_items]]` — **where each bar item goes, which part it sits in, and how much of it it
    /// takes**: one entry per item (`id`), with `location`, `side`, `order` and `flex`. See
    /// [`crate::bars`]. Applied as the window starts and again on every reload.
    #[serde(default)]
    pub bar_items: Vec<crate::bars::BarItemEntry>,
    /// `[extensions.<name>]` — one table per extension, whose shape only that extension knows. heca
    /// keeps them as written and layers them like every other table; the extension reads its own
    /// with [`Config::extension`].
    #[serde(default, skip_serializing_if = "toml::Table::is_empty")]
    pub extensions: toml::Table,
}

impl Config {
    /// **An extension's own table, `[extensions.<name>]`, read as `T`.**
    ///
    /// A table that does not fit `T` is an error that says why — never a default. A missing table
    /// reads as an empty one, so a type whose fields all have a `#[serde(default)]` is the
    /// extension's defaults.
    pub fn extension<T: serde::de::DeserializeOwned>(
        &self,
        name: &str,
    ) -> Result<T, toml::de::Error> {
        match self.extensions.get(name) {
            Some(table) => table.clone().try_into(),
            None => toml::Table::new().try_into(),
        }
    }
}

impl Default for Config {
    /// The default config is the parsed embedded defaults — the files are the
    /// single source of truth, so `Config::default()` and a no-user-config startup
    /// produce identical values.
    fn default() -> Self {
        embedded_base()
            .try_into()
            .expect("embedded default config must deserialize into Config")
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
//  AppConfig
// ═══════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub config: Config,
    pub theme: Theme,
    /// What was wrong with the chosen theme when it was loaded (a file that does not parse, an
    /// `inherit` that names no theme, a circle) — empty when nothing was. The theme above is then
    /// the bundled fallback, and these say why.
    pub theme_problems: Vec<String>,
}

impl AppConfig {
    /// Load config with fallback to built-in defaults on error.
    ///
    /// Intended for initial startup where a user config is optional.
    pub fn load() -> Self {
        Self::with_default(Self::try_load())
    }

    /// Load one project's trusted overrides without changing the process working directory.
    pub fn load_for(folder: &Path) -> Self {
        Self::with_default(Self::try_load_for(folder))
    }

    fn with_default(result: Result<Self, ConfigError>) -> Self {
        result.unwrap_or_else(|e| {
            eprintln!("[heca] config load: {e}, using defaults");
            Self::with_theme(Config::default())
        })
    }

    /// Load config from disk, failing on parse/io errors rather than
    /// falling back to defaults.
    ///
    /// Intended for runtime reload so a bad config file doesn't silently
    /// overwrite the current working config.
    pub fn try_load() -> Result<Self, ConfigError> {
        Self::from_config_result(Self::load_config_file(None))
    }

    /// Reload one project's settings, preserving errors for the owner to handle.
    pub fn try_load_for(folder: &Path) -> Result<Self, ConfigError> {
        Self::from_config_result(Self::load_config_file(Some(folder)))
    }

    fn from_config_result(result: Result<Config, ConfigError>) -> Result<Self, ConfigError> {
        Ok(Self::with_theme(result?))
    }

    /// `config` with the theme it names, its `[appearance]` overrides laid on, at its UI font, and
    /// what was wrong with the theme — the one place a configuration gets its theme.
    fn with_theme(config: Config) -> Self {
        let (mut theme, theme_problems) = theme::load_checked(&config.settings.theme);
        apply_overrides(&mut theme, &config.settings);
        // The UI font every text, space and size step is a share of — set here, once.
        let theme = theme.with_root_font(config.font.size.ui);
        Self {
            config,
            theme,
            theme_problems,
        }
    }

    fn load_config_file(folder: Option<&Path>) -> Result<Config, ConfigError> {
        // Start from the embedded defaults, then layer the optional user files on
        // top: config.toml (settings/appearance/font/program) and keybindings.toml
        // (keys). Both are deep-merged at the `toml::Value` level so a partial user
        // file overrides only the values it sets and keeps every other default.
        let mut value = embedded_base();
        // Each file the user wrote, kept to say afterwards which of its keys heca did not read.
        let mut files: Vec<(PathBuf, toml::Value)> = Vec::new();
        if let Some((path, user)) = read_first_toml(&config_file_paths())? {
            value = deep_merge(value, user.clone());
            files.push((path, user));
        }
        if let Some((path, user)) = read_first_toml(&keybindings_file_paths())? {
            value = deep_merge(value, user.clone());
            files.push((path, user));
        }
        let found_user = !files.is_empty();
        let user_files = files.len();
        // The project's own file goes on last, so any key it sets wins. A broken one is reported
        // and left out: a project's typo must not take the user's whole configuration with it.
        let project = match folder.map_or_else(read_project, read_project_in) {
            Ok(project) => project,
            Err(e) => {
                eprintln!("[heca] project settings ignored: {e}");
                None
            }
        };
        let applied = trusted_layer(project);
        if !found_user && applied.is_none() && folder.is_none() {
            return Err(ConfigError::NotFound);
        }
        if let Some((path, project)) = &applied {
            files.push((path.clone(), project.clone()));
        }
        let config = layered(value, applied)
            .map_err(|error| blame_user_file(error, &files[..user_files]))?;
        for (path, file) in &files {
            unread::report(path, file, &config);
        }
        Ok(config)
    }
}

/// **A project file applies only once the user has trusted it** (see [`crate::trust`]). An untrusted
/// one is said, with its folder and how to trust it, and left out.
fn trusted_layer(project: Option<ProjectFile>) -> Option<(PathBuf, toml::Value)> {
    let project = project?;
    if project.trusted {
        return Some((project.path, project.value));
    }
    eprintln!(
        "[heca] {} is not trusted, so it is ignored — run `heca --trust` in {} to apply it",
        project.path.display(),
        project.dir.display()
    );
    None
}

/// Finish the configuration from the merged user layers and, if there is one, the project's file.
///
/// A project file that parses but does not fit the schema is reported and ignored — the user's
/// configuration stands — so the two failure modes of a project file (bad TOML, wrong shape) end the
/// same way.
fn layered(
    user: toml::Value,
    project: Option<(PathBuf, toml::Value)>,
) -> Result<Config, ConfigError> {
    if let Some((path, over)) = project {
        match finish(deep_merge(user.clone(), over), &path) {
            Ok(config) => return Ok(config),
            Err(e) => eprintln!("[heca] project settings ignored: {e}"),
        }
    }
    let read = user_config_path().unwrap_or_else(|| config_dir().join("config.toml"));
    finish(user, &read)
}

/// **An error in the user's merged files, said of the file that holds it.** The files are merged
/// before the result is checked, so that check cannot tell which one is wrong: each is laid in turn
/// over the defaults and the files before it, and the first that gives this same error is the one —
/// an error a later file corrects is not the merged one. Done only on error, so a valid config is
/// checked once.
fn blame_user_file(error: ConfigError, files: &[(PathBuf, toml::Value)]) -> ConfigError {
    let ConfigError::Invalid { message, .. } = &error else {
        return error;
    };
    let mut value = embedded_base();
    for (path, user) in files {
        value = deep_merge(value, user.clone());
        if let Err(ConfigError::Invalid { message: own, .. }) = finish(value.clone(), path)
            && own == *message
        {
            return ConfigError::Invalid {
                path: path.clone(),
                message: own,
            };
        }
    }
    error
}

/// Turn a merged value into a validated [`Config`]; `blame` names the file an error points at.
fn finish(value: toml::Value, blame: &Path) -> Result<Config, ConfigError> {
    let config: Config = value.try_into().map_err(|e| ConfigError::Invalid {
        path: blame.to_path_buf(),
        message: e.to_string(),
    })?;
    if let Err(message) = validate_config(&config) {
        return Err(ConfigError::Invalid {
            path: blame.to_path_buf(),
            message,
        });
    }
    Ok(config)
}

/// Candidate paths for the user's `config.toml`, in priority order.
pub(super) fn config_file_paths() -> [Option<PathBuf>; 2] {
    user_file_paths("config.toml")
}

/// The user file this loader reads, or its first normal location when no file exists yet.
/// Settings writers use this same search order instead of inventing another config location.
pub fn user_config_path() -> Option<PathBuf> {
    let paths = config_file_paths();
    paths
        .iter()
        .flatten()
        .find(|path| path.exists())
        .cloned()
        .or_else(|| paths.into_iter().flatten().next())
}

/// **Where the user's own file `name` lives**, in priority order — the folders of
/// [`heca_theme::user_dirs`] (the `HECA_CONFIG_DIR` folder alone when it is set; else
/// `~/.config/heca`, then the system's config folder), the one search order every user file shares
/// with the themes.
fn user_file_paths(name: &str) -> [Option<PathBuf>; 2] {
    let mut dirs = heca_theme::user_dirs()
        .into_iter()
        .map(|dir| dir.join(name));
    [dirs.next(), dirs.next()]
}

/// Candidate paths for the user's `keybindings.toml`, in priority order.
pub(super) fn keybindings_file_paths() -> [Option<PathBuf>; 2] {
    user_file_paths("keybindings.toml")
}

/// **The user's own app icon** (`icon.png` beside the config), when there is one — it takes the
/// place of the icon the program ships. Optional: without it the program's icon stands.
pub fn user_icon_path() -> Option<PathBuf> {
    user_file_paths("icon.png")
        .into_iter()
        .flatten()
        .find(|path| path.is_file())
}

/// Read and TOML-parse the first existing file among `paths`. Missing files are
/// skipped; a parse error or non-`NotFound` IO error is surfaced. Returns the
/// parsed value and the path it came from, or `None` if no file exists.
pub(super) fn read_first_toml(
    paths: &[Option<PathBuf>],
) -> Result<Option<(PathBuf, toml::Value)>, ConfigError> {
    for path in paths.iter().flatten() {
        match std::fs::read_to_string(path) {
            Ok(content) => {
                let value =
                    toml::from_str::<toml::Value>(&content).map_err(|e| ConfigError::Parse {
                        path: path.clone(),
                        source: Box::new(e),
                    })?;
                return Ok(Some((path.clone(), value)));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                return Err(ConfigError::Io {
                    path: path.clone(),
                    source: e,
                });
            }
        }
    }
    Ok(None)
}

/// Apply `[settings]` overrides onto the loaded color `theme`. Covers the
/// terminal color palette overrides only — font family/size configuration has
/// moved to the dedicated `[font]` block (see [`crate::font::FontConfig`]).
fn apply_overrides(theme: &mut Theme, settings: &SettingsConfig) {
    if let Some(color) = settings.terminal_foreground {
        theme.terminal_foreground = Some(color);
    }
    if let Some(color) = settings.terminal_background {
        theme.terminal_background = Some(color);
    }
    if let Some(color) = settings.terminal_cursor_foreground {
        theme.terminal_cursor_foreground = Some(color);
    }
    if let Some(color) = settings.terminal_cursor_background {
        theme.terminal_cursor_background = Some(color);
    }
    if let Some(color) = settings.terminal_cursor_border {
        theme.terminal_cursor_border = Some(color);
    }
    if let Some(color) = settings.terminal_selection_foreground {
        theme.terminal_selection_foreground = Some(color);
    }
    if let Some(color) = settings.terminal_selection_background {
        theme.terminal_selection_background = Some(color);
    }
    if let Some(colors) = settings.terminal_ansi {
        theme.terminal_ansi = Some(colors);
    }
    if let Some(color) = settings.drag_edge_target_color {
        theme.drag_edge_target_color = Some(color);
    }
    if let Some(color) = settings.drag_edge_color {
        theme.drag_edge_color = Some(color);
    }
    if let Some(width) = settings.drag_edge_width {
        theme.drag_edge_width = width.clamp(1.0, 12.0);
    }
    if let Some(colors) = settings.terminal_brights {
        theme.terminal_brights = Some(colors);
    }
}

fn validate_config(config: &Config) -> Result<(), String> {
    config.font.validate()?;
    for command in &config.keys.command {
        command.validate()?;
    }
    Ok(())
}

/// **heca's config folder** — `HECA_CONFIG_DIR` when set, else the system's config folder for heca
/// ([`heca_theme::config_dir`]).
pub fn config_dir() -> PathBuf {
    config_dir_given(heca_theme::moved_config_dir())
}

/// [`config_dir`] with the variable's value given, so it can be tested without touching the
/// process's environment.
pub(crate) fn config_dir_given(from_env: Option<PathBuf>) -> PathBuf {
    from_env.unwrap_or_else(heca_theme::config_dir)
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Theme loading
// ═══════════════════════════════════════════════════════════════════════════════

/// Transitional compatibility shim: preserve the `heca-config::loader::load_theme`
/// entry point while delegating to the unified theme crate via `crate::theme::load`.
pub fn load_theme(name: &str) -> Theme {
    theme::load(name)
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Tests
// ═══════════════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests;

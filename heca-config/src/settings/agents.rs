//! Agent reporting, presentation and sound defaults. Project overrides use the shared loader.

use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Serialize};

use super::schema::declare_settings;

/// Open presentation table shared by config and status-line consumers.
pub type AgentStatuses = BTreeMap<String, AgentStatusConfig>;

declare_settings! {
    defaults: ["agents"];

    /// `[settings.agents]` — status integrations for terminal programs.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct AgentsConfig {
        /// Connect enabled programs to their installed reporting integration in Heca terminals.
        pub enabled: bool,
        /// Maximum size of one report heca receives, in bytes. A native hook event may be larger: only
        /// the fields the report uses are kept from it.
        pub max_report_bytes: usize,
        /// Maximum number of reports waiting for the terminal owner.
        pub channel_capacity: usize,
        /// Maximum wait for a program's per-invocation setup.
        pub launch_timeout_ms: u64,
        /// **The status an agent shows the moment it starts**, before it reports anything itself —
        /// so every agent has its line from launch, however late its own first report comes
        /// (OpenCode and Codex say nothing until a turn starts). Empty shows nothing until it does.
        pub launched_status: String,
        /// Built-in driver metadata and lifecycle-event mappings, keyed by driver id.
        pub programs: BTreeMap<String, AgentProgramConfig>,
        /// Open status vocabulary: plugins and projects may add more entries.
        pub statuses: AgentStatuses,
        /// Feedback sound volume and queue. `settings.notification_sound` controls playback.
        pub sounds: AgentSoundsConfig,
    }
}

/// Per-program metadata. Driver code interprets its own lifecycle event names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentProgramConfig {
    pub enabled: Option<bool>,
    pub name: Option<String>,
    pub executables: Option<Vec<String>>,
    /// Optional local SVG/bitmap mark, overriding the registered driver's logo.
    pub icon: Option<PathBuf>,
    /// Native events to report. Unset uses the report map; empty disables reporting.
    pub enabled_events: Option<Vec<String>>,
    /// Native events eligible for pane feedback. Omitted or empty keeps reporting silent.
    pub feedback_events: Option<Vec<String>>,
    /// Program-native event (optionally `event:matcher`) to an open status id.
    #[serde(default)]
    pub reports: BTreeMap<String, String>,
    /// What the agent's line says (its tooltip) from launch until the program first reports —
    /// how to turn its reporting on when it never does. Unset: nothing.
    pub not_reporting: Option<String>,
}

/// Presentation for one status. Unlisted statuses keep their reported identifier and program icon.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentStatusConfig {
    pub label: Option<String>,
    /// A name from the shared glyph catalog.
    pub icon: Option<String>,
    /// Shared semantic theme tone: accent, muted, success, warning or danger.
    pub tone: Option<String>,
    /// File or registered asset to play on entering this status. Absent/disabled means silence.
    pub sound: Option<crate::sound::Sound>,
}

declare_settings! {
    defaults: ["agents", "sounds"];

    /// Playback settings shared by built-ins and additional drivers.
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    pub struct AgentSoundsConfig {
        pub volume: f32,
        pub queue_capacity: usize,
    }
}

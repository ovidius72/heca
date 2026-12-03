//! Shared text-field metrics, configurable in a theme's `[input]` table.
use serde::{Deserialize, Serialize};

/// Defaults for single- and multi-line fields. Widgets may override the line limit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputStyle {
    /// Natural width in logical pixels.
    pub width: f32,
    /// Inner padding: a spacing step for each size variant, or one for every variant.
    #[serde(deserialize_with = "super::tokens::theme_value")]
    pub padding: super::BySize<super::Space>,
    /// Caret stroke width in logical pixels.
    pub caret_width: f32,
    /// Full blink cycle: a step of `[motion]` or a time with its unit. No time at all (`"0ms"`)
    /// means a steady caret.
    #[serde(deserialize_with = "super::tokens::theme_value")]
    pub blink_period: super::Motion,
    /// Rest glow radius in logical pixels.
    pub glow_radius: f32,
    /// Maximum visible lines before a multi-line field scrolls.
    pub max_lines: usize,
    /// How many suggestions a field shows under its caret (`Input::suggest`); typing narrows them.
    pub suggestions: usize,
    /// The narrowest the suggestion list is, in logical pixels; a longer item widens it.
    pub suggestions_width: f32,
}
impl Default for InputStyle {
    fn default() -> Self {
        Self {
            width: 240.0,
            padding: super::BySize::each(
                super::Space::Step(super::Spacing::S1),
                super::Space::Step(super::Spacing::S1),
                super::Space::Step(super::Spacing::S2),
                super::Space::Step(super::Spacing::S3),
                super::Space::Step(super::Spacing::S1),
            ),
            caret_width: 1.5,
            blink_period: super::Motion::Time(std::time::Duration::from_millis(1000)),
            glow_radius: 12.0,
            max_lines: 6,
            suggestions: 8,
            suggestions_width: 220.0,
        }
    }
}

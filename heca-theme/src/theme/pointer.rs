//! The pointer's timings, configurable in a theme's `[pointer]` table.

use serde::{Deserialize, Serialize};

/// **How the pointer's gestures are timed** — shared by every widget, read by the pointer router.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PointerStyle {
    /// **The longest gap between two presses still counted as one click run** (a double or a
    /// triple click): a step of `[motion]` or a time with its unit. The platform value on macOS
    /// and Windows alike is around 400–500 ms.
    #[serde(deserialize_with = "super::tokens::theme_value")]
    pub multi_click: super::Motion,
}

impl Default for PointerStyle {
    fn default() -> Self {
        Self {
            multi_click: super::Motion::Time(std::time::Duration::from_millis(400)),
        }
    }
}

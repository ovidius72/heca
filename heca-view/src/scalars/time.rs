//! [`ViewTime`] — how long something waits or takes, as a description writes it.

use crate::PropValue;

/// **A step of the host's motion scale** — the same names the theme's `[motion]` table uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewSpeed {
    /// `"fast"`.
    Fast,
    /// `"normal"`.
    Normal,
    /// `"slow"`.
    Slow,
}

impl ViewSpeed {
    /// Every step, with the name it travels as — the host reads these names with its own parser.
    pub const ALL: &'static [(&'static str, ViewSpeed)] = &[
        ("fast", ViewSpeed::Fast),
        ("normal", ViewSpeed::Normal),
        ("slow", ViewSpeed::Slow),
    ];

    /// The name this step travels as.
    pub fn name(self) -> &'static str {
        match self {
            ViewSpeed::Fast => "fast",
            ViewSpeed::Normal => "normal",
            ViewSpeed::Slow => "slow",
        }
    }
}

/// **How long something waits or takes**: a step of the host's motion scale, or a time of its
/// own in milliseconds. It travels as text — `"fast"`, `"500ms"` — which the host reads with the
/// one parser its theme uses, so a description and a theme file can never mean different things.
///
/// ```
/// use heca_view::{ViewSpeed, ViewTime};
/// let quick: ViewTime = ViewSpeed::Fast.into();
/// let own = ViewTime::millis(500);
/// # let _ = (quick, own);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewTime {
    /// A step of the host's motion scale.
    Step(ViewSpeed),
    /// A time of its own, in milliseconds.
    Millis(u64),
}

impl ViewTime {
    /// A time of `millis` milliseconds.
    pub const fn millis(millis: u64) -> Self {
        ViewTime::Millis(millis)
    }
}

impl From<ViewSpeed> for ViewTime {
    fn from(step: ViewSpeed) -> Self {
        ViewTime::Step(step)
    }
}

impl std::fmt::Display for ViewTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViewTime::Step(step) => f.write_str(step.name()),
            ViewTime::Millis(millis) => write!(f, "{millis}ms"),
        }
    }
}

impl From<ViewTime> for PropValue {
    /// Text the host reads with its motion parser.
    fn from(time: ViewTime) -> Self {
        PropValue::Text(time.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A time travels as the text a theme file writes.**
    #[test]
    fn a_time_travels_as_text() {
        assert_eq!(
            PropValue::from(ViewTime::from(ViewSpeed::Slow)),
            PropValue::Text("slow".into())
        );
        assert_eq!(
            PropValue::from(ViewTime::millis(500)),
            PropValue::Text("500ms".into())
        );
    }

    /// Every step's name is the name its own `name` gives.
    #[test]
    fn every_step_travels_under_its_own_name() {
        for (written, step) in ViewSpeed::ALL {
            assert_eq!(*written, step.name());
        }
    }
}

//! **The theme's motion scale** — how long the library's transitions take. Three steps, `fast`,
//! `normal` and `slow` (100, 150 and 300 ms by default), configurable in a theme's `[motion]`
//! table; a widget names a step and never a number, so a theme that wants a calmer or a snappier
//! interface retunes the steps and every transition on them follows.
//!
//! The idea of Tailwind's `duration-*` and of Material's motion tokens. A time a theme or a user
//! writes carries its unit — `"120ms"`, `"0.25s"` — the rule a length follows with `px`: a bare
//! number would be a guess between seconds and milliseconds, so it is an error that says how to
//! write either.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// **A step of the theme's motion scale** — what a widget names instead of a duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Speed {
    /// `"fast"` — 100 ms by default: a hover, a press, a switch flipping.
    Fast,
    /// `"normal"` — 150 ms by default.
    Normal,
    /// `"slow"` — 300 ms by default: a bar filling, a panel travelling.
    Slow,
}

impl Speed {
    /// Every step, quickest first, with the name a theme file writes.
    pub const ALL: &'static [(&'static str, Speed)] = &[
        ("fast", Speed::Fast),
        ("normal", Speed::Normal),
        ("slow", Speed::Slow),
    ];

    /// The step written `name` (any case), or `None`.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(written, _)| written.eq_ignore_ascii_case(name))
            .map(|(_, step)| *step)
    }

    /// This step's name, as a theme file writes it.
    pub fn name(self) -> &'static str {
        match self {
            Speed::Fast => "fast",
            Speed::Normal => "normal",
            Speed::Slow => "slow",
        }
    }
}

/// **How long a transition takes, as a theme file writes it**: a step of the motion scale, or a
/// time with its unit to retune one widget. What a widget hands its transition is a [`Timing`],
/// which may also read a motion from the theme.
///
/// CSS: `transition-duration: var(--duration-fast)` or `120ms`. Flutter: a `Duration` from the
/// theme's motion tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motion {
    /// A step of [`MotionScale`].
    Step(Speed),
    /// A time of its own, written with its unit.
    Time(Duration),
}

impl Motion {
    /// **The one place a motion becomes a time**, in the theme it is used in.
    pub fn duration(self, theme: &super::Theme) -> Duration {
        match self {
            Motion::Step(step) => theme.motion.duration(step),
            Motion::Time(time) => time,
        }
    }
}

/// **The timing a widget gives its transition**: a motion, or one of the theme's widget motions
/// read through its field — `Timing::theme(|t| t.widgets.button.hover_duration)`. Read again each
/// time it is used, so a theme that retunes the field retimes the transition; and a field that
/// does not exist does not compile. Not comparable: two readers of one field are two functions.
#[derive(Debug, Clone, Copy)]
pub enum Timing {
    /// A motion fixed by the widget.
    Motion(Motion),
    /// A motion the theme holds, read through its field.
    Theme(fn(&super::Theme) -> Motion),
}

impl Timing {
    /// **A widget motion of the theme's**, read through its field.
    pub const fn theme(read: fn(&super::Theme) -> Motion) -> Self {
        Timing::Theme(read)
    }

    /// **How long it is** in `theme`.
    pub fn duration(self, theme: &super::Theme) -> Duration {
        match self {
            Timing::Motion(motion) => motion.duration(theme),
            Timing::Theme(read) => read(theme).duration(theme),
        }
    }
}

impl From<Motion> for Timing {
    fn from(motion: Motion) -> Self {
        Timing::Motion(motion)
    }
}

impl From<Speed> for Timing {
    fn from(step: Speed) -> Self {
        Timing::Motion(Motion::Step(step))
    }
}

impl From<Speed> for Motion {
    fn from(step: Speed) -> Self {
        Motion::Step(step)
    }
}

impl std::str::FromStr for Motion {
    type Err = MotionParseError;

    /// **The one parser**: a step's name (`"fast"`) or a time with its unit (`"120ms"`, `"0.25s"`).
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        match Speed::named(text) {
            Some(step) => Ok(Motion::Step(step)),
            None => parse_time(text).map(Motion::Time),
        }
    }
}

impl std::fmt::Display for Motion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Motion::Step(step) => f.write_str(step.name()),
            Motion::Time(time) => write_time(f, *time),
        }
    }
}

impl Serialize for Motion {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Motion {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = TimeText::deserialize(d)?;
        text.0.parse().map_err(serde::de::Error::custom)
    }
}

impl super::tokens::ThemeValue for Motion {
    fn from_theme<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::deserialize(d)
    }
}

/// **How long each step of motion is** — 100, 150 and 300 ms by default. A theme retunes them in
/// `[motion]` (`fast = "80ms"`), and every transition on a step follows.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MotionScale {
    /// A hover, a press, a switch flipping.
    #[serde(with = "time_text")]
    pub fast: Duration,
    /// The step between.
    #[serde(with = "time_text")]
    pub normal: Duration,
    /// A bar filling, a panel travelling.
    #[serde(with = "time_text")]
    pub slow: Duration,
}

impl MotionScale {
    /// How long `step` is.
    pub fn duration(&self, step: Speed) -> Duration {
        match step {
            Speed::Fast => self.fast,
            Speed::Normal => self.normal,
            Speed::Slow => self.slow,
        }
    }
}

impl Default for MotionScale {
    fn default() -> Self {
        Self {
            fast: Duration::from_millis(100),
            normal: Duration::from_millis(150),
            slow: Duration::from_millis(300),
        }
    }
}

/// What [`Motion`]'s parser returns for text that is neither a step nor a time with its unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotionParseError(String);

impl std::fmt::Display for MotionParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let steps: Vec<&str> = Speed::ALL.iter().map(|(name, _)| *name).collect();
        write!(
            f,
            "{:?} is not a motion: expected a step ({}) or a time with its unit (\"120ms\", \"0.25s\")",
            self.0,
            steps.join("/")
        )
    }
}

impl std::error::Error for MotionParseError {}

/// A time with its unit — `"120ms"`, `"0.25s"` — never negative, never a bare number.
fn parse_time(text: &str) -> Result<Duration, MotionParseError> {
    let refused = || MotionParseError(text.to_owned());
    let (number, millis) = match text.strip_suffix("ms") {
        Some(number) => (number, true),
        None => (text.strip_suffix('s').ok_or_else(refused)?, false),
    };
    let value: f64 = number.trim_end().parse().map_err(|_| refused())?;
    let seconds = if millis { value / 1000.0 } else { value };
    Duration::try_from_secs_f64(seconds).map_err(|_| refused())
}

/// A time written back as a theme file writes it: whole milliseconds as `"120ms"`, anything finer
/// in seconds, so it reads back to the same time.
fn write_time(f: &mut std::fmt::Formatter<'_>, time: Duration) -> std::fmt::Result {
    let millisecond = Duration::from_millis(1).subsec_nanos();
    if time.subsec_nanos().is_multiple_of(millisecond) {
        write!(f, "{}ms", time.as_millis())
    } else {
        write!(f, "{}s", time.as_secs_f64())
    }
}

/// The text of a time as a theme file holds it. A number is refused with the spelling to use, so
/// `fast = 100` says to write `"100ms"` instead of failing as "expected a string".
struct TimeText(String);

impl<'de> Deserialize<'de> for TimeText {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visit;
        impl serde::de::Visitor<'_> for Visit {
            type Value = TimeText;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a motion step or a time with its unit (\"120ms\", \"0.25s\")")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<TimeText, E> {
                Ok(TimeText(text.to_owned()))
            }
            fn visit_f64<E: serde::de::Error>(self, n: f64) -> Result<TimeText, E> {
                Err(E::custom(format!(
                    "{n} has no unit: write \"{n}ms\" or \"{n}s\""
                )))
            }
            fn visit_i64<E: serde::de::Error>(self, n: i64) -> Result<TimeText, E> {
                self.visit_f64(n as f64)
            }
            fn visit_u64<E: serde::de::Error>(self, n: u64) -> Result<TimeText, E> {
                self.visit_f64(n as f64)
            }
        }
        d.deserialize_any(Visit)
    }
}

/// A [`MotionScale`] step read and written as a time with its unit — a step name is refused
/// there, since a step cannot be defined as another step.
mod time_text {
    use super::{Duration, TimeText, parse_time};
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(time: &Duration, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&super::Motion::Time(*time))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
        let text = TimeText::deserialize(d)?;
        parse_time(text.0.trim()).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A widget's timing read through its field follows a theme that retunes the field or its
    /// step.**
    #[test]
    fn a_theme_timing_is_read_each_time() {
        let timing = Timing::theme(|theme| theme.widgets.button.hover_duration);
        let mut theme = crate::Theme::default();
        assert_eq!(timing.duration(&theme), theme.motion.fast);
        theme.widgets.button.hover_duration = Motion::Time(Duration::from_millis(500));
        assert_eq!(
            timing.duration(&theme),
            Duration::from_millis(500),
            "a retuned field"
        );
        theme.widgets.button.hover_duration = Motion::Step(Speed::Slow);
        theme.motion.slow = Duration::from_millis(400);
        assert_eq!(
            timing.duration(&theme),
            Duration::from_millis(400),
            "a retuned step"
        );
    }

    /// **A step by name, a time with its unit, and nothing else.**
    #[test]
    fn a_motion_is_a_step_or_a_time_with_its_unit() {
        assert_eq!("fast".parse(), Ok(Motion::Step(Speed::Fast)));
        assert_eq!("Slow".parse(), Ok(Motion::Step(Speed::Slow)));
        assert_eq!(
            "120ms".parse(),
            Ok(Motion::Time(Duration::from_millis(120)))
        );
        assert_eq!(
            "0.25s".parse(),
            Ok(Motion::Time(Duration::from_millis(250)))
        );
        for refused in ["120", "", "-5ms", "quick", "1min"] {
            assert!(refused.parse::<Motion>().is_err(), "{refused:?}");
        }
    }

    /// **What is written reads back to the same motion.**
    #[test]
    fn a_motion_reads_back_as_it_was_written() {
        for motion in [
            Motion::Step(Speed::Normal),
            Motion::Time(Duration::from_millis(120)),
            Motion::Time(Duration::from_micros(2500)),
        ] {
            assert_eq!(motion.to_string().parse(), Ok(motion));
        }
    }

    /// **A theme retunes a step; a bare number in the file says how to write it.**
    #[test]
    fn the_scale_is_read_from_a_theme_file() {
        let scale: MotionScale = toml::from_str("fast = \"80ms\"").expect("a scale");
        assert_eq!(scale.fast, Duration::from_millis(80));
        assert_eq!(scale.slow, MotionScale::default().slow, "the rest stay");
        let error = toml::from_str::<MotionScale>("fast = 100").expect_err("no unit");
        assert!(error.to_string().contains("\"100ms\""), "{error}");
        assert!(
            toml::from_str::<MotionScale>("fast = \"slow\"").is_err(),
            "a step is not defined as another step"
        );
    }
}

//! [`Elapsed`] — how long ago something happened, kept current without rebuilding the tree.
//!
//! "2m", "3h": a [`Label`] the caller styles, whose words follow the library's clock through a
//! [`Base::timer`](crate::component::Base::timer): worked out again when they next change, and the
//! host sleeps until then — once a second for the first minute, then once a minute, an hour, a
//! day. With [`minutes`](Elapsed::minutes) the first minute reads "<1m" and is not counted.

use std::time::{Duration, SystemTime};

use std::cell::Cell;
use std::rc::Rc;

use crate::component::{Base, Component};
use crate::widgets::Label;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// How an elapsed time reads. The default is [`Elapsed::compact`].
pub type ElapsedFormat = fn(Duration) -> String;

/// **"45s", "2m", "3h", "4d"** — the largest whole unit, unit symbols rather than words, so it
/// reads the same in every language. A caller with words of its own passes
/// [`format`](Elapsed::format).
fn compact(elapsed: Duration) -> String {
    let secs = elapsed.as_secs();
    match secs {
        s if s < MINUTE => format!("{s}s"),
        s if s < HOUR => format!("{}m", s / MINUTE),
        s if s < DAY => format!("{}h", s / HOUR),
        s => format!("{}d", s / DAY),
    }
}

/// The time from `elapsed` to the next moment the shown unit's words change: the next whole second,
/// minute, hour or day, by the unit it is showing now.
fn until_next_change(elapsed: Duration) -> Duration {
    let unit = match elapsed.as_secs() {
        s if s < MINUTE => 1,
        s if s < HOUR => MINUTE,
        s if s < DAY => HOUR,
        _ => DAY,
    };
    let unit = Duration::from_secs(unit);
    let into = Duration::from_nanos((elapsed.as_nanos() % unit.as_nanos()) as u64);
    unit - into
}

/// How long ago `at` was, shown in a [`Label`] the caller styles:
///
/// ```ignore
/// Elapsed::since(sent_at, Label::new("").size(WidgetSize::Caption).muted(true))
/// ```
pub struct Elapsed {
    base: Base,
    said: Rc<Said>,
}

/// What the builders said: when, in which words, and whether in whole minutes.
struct Said {
    /// When it happened, on the library's clock ([`crate::clock`]), so a test can move time.
    at: Cell<std::time::Instant>,
    format: Cell<ElapsedFormat>,
    /// Whole minutes only: under a minute reads "<1m", and the time is checked once a minute.
    minutes: Cell<bool>,
}

impl Said {
    /// **The words now, and how long until they change** — what the library's timer works out
    /// again at that moment, and only then.
    fn words(&self) -> (String, Option<Duration>) {
        let elapsed = crate::clock::now().saturating_duration_since(self.at.get());
        if self.minutes.get() && elapsed.as_secs() < MINUTE {
            // Nothing changes until the first minute is up.
            return (
                "<1m".to_owned(),
                Some(Duration::from_secs(MINUTE).saturating_sub(elapsed)),
            );
        }
        (
            (self.format.get())(elapsed),
            Some(until_next_change(elapsed)),
        )
    }
}

/// `at` on the library's clock: a moment in the future is now.
fn on_clock(at: SystemTime) -> std::time::Instant {
    let ago = SystemTime::now().duration_since(at).unwrap_or_default();
    crate::clock::now()
        .checked_sub(ago)
        .unwrap_or_else(crate::clock::now)
}

#[heca_grid_ui_macros::props]
impl Elapsed {
    /// How long ago `at` was, in `label`'s look. A moment in the future reads as no time at all.
    pub fn since(at: SystemTime, label: Label) -> Self {
        let said = Rc::new(Said {
            at: Cell::new(on_clock(at)),
            format: Cell::new(compact),
            minutes: Cell::new(false),
        });
        // The words follow the library's clock: worked out again when they change — once a second
        // for the first minute, then once a minute, an hour, a day — and the host sleeps between.
        let mut base = Base::container();
        let reads = said.clone();
        let words = base.timer(move || reads.words());
        let label = label.text(move || words.get());
        crate::component::wrap_transparently(&mut base, &label);
        Self {
            base: base.child(label),
            said,
        }
    }

    /// **When it happened, as milliseconds since the Unix epoch** — the form a stored record
    /// carries.
    #[heca_grid_ui_macros::prop]
    pub fn at_millis(self, epoch_ms: u64) -> Self {
        self.said.at.set(on_clock(
            SystemTime::UNIX_EPOCH + Duration::from_millis(epoch_ms),
        ));
        self
    }

    /// **"45s", "2m", "3h", "4d"** — the default words: the largest whole unit, as unit symbols.
    pub fn compact(elapsed: Duration) -> String {
        compact(elapsed)
    }

    /// **The words for an elapsed time**, when the default [`compact`](Self::compact) is not what
    /// the caller shows — its own language, or a longer form. They are rewritten when the shown
    /// unit changes: each second for the first minute, then each minute, hour, day.
    #[heca_grid_ui_macros::host_only("a function cannot cross as a static property")]
    pub fn format(self, format: ElapsedFormat) -> Self {
        self.said.format.set(format);
        self
    }

    /// **Whole minutes only** — under a minute reads "<1m", and the words are checked once a minute
    /// instead of once a second. For a list with many times on screen (fifty agents' statuses),
    /// where counting seconds would rewrite every one of them each second for nothing.
    #[heca_grid_ui_macros::prop]
    pub fn minutes(self, on: bool) -> Self {
        self.said.minutes.set(on);
        self
    }
}

impl Component for Elapsed {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FrameWalk as _;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn the_words_are_the_largest_whole_unit() {
        assert_eq!(compact(secs(0)), "0s");
        assert_eq!(compact(secs(59)), "59s");
        assert_eq!(compact(secs(60)), "1m");
        assert_eq!(compact(secs(HOUR - 1)), "59m");
        assert_eq!(compact(secs(HOUR)), "1h");
        assert_eq!(compact(secs(DAY + HOUR)), "1d");
    }

    #[test]
    fn the_next_change_is_the_next_whole_unit_being_shown() {
        assert_eq!(
            until_next_change(Duration::from_millis(1_250)),
            Duration::from_millis(750)
        );
        assert_eq!(until_next_change(secs(90)), secs(30));
        assert_eq!(until_next_change(secs(HOUR + 60)), secs(HOUR - 60));
        assert_eq!(until_next_change(secs(2 * DAY)), secs(DAY));
    }

    /// What it shows after a frame — the timer works the words out as the frame walk steps it.
    fn shown(elapsed: &mut Elapsed) -> String {
        elapsed.tick(0.0);
        elapsed.text_summary().unwrap_or_default()
    }

    #[test]
    fn the_label_follows_the_clock_and_the_host_is_woken_only_at_a_change() {
        crate::clock::hold();
        let mut elapsed = Elapsed::since(SystemTime::now() - secs(58), Label::new(""));
        assert_eq!(shown(&mut elapsed), "58s");
        let wake = elapsed.next_redraw().expect("a timed wake while shown");
        assert!(wake <= 1.0, "within the second: {wake}");

        crate::clock::advance(secs(3));
        assert_eq!(shown(&mut elapsed), "1m");
        let wake = elapsed.next_redraw().unwrap();
        assert!(wake > 50.0 && wake <= 60.0, "about a minute later: {wake}");
        crate::clock::release();
    }

    #[test]
    fn a_caller_can_give_its_own_words() {
        let mut elapsed = Elapsed::since(SystemTime::now() - secs(120), Label::new(""))
            .format(|ago| format!("{} min ago", ago.as_secs() / MINUTE));
        assert_eq!(shown(&mut elapsed), "2 min ago");
    }

    #[test]
    fn a_stored_moment_in_epoch_milliseconds_reads_the_same() {
        let at = SystemTime::now() - secs(3 * HOUR);
        let millis = at
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let mut elapsed = Elapsed::since(SystemTime::now(), Label::new("")).at_millis(millis);
        assert_eq!(shown(&mut elapsed), "3h");
    }

    #[test]
    fn a_hidden_elapsed_asks_for_no_wake() {
        use crate::builders::PresenceExt as _;
        let mut elapsed = Elapsed::since(SystemTime::now(), Label::new("")).hidden(true);
        elapsed.tick(0.0);
        assert_eq!(elapsed.next_redraw(), None);
    }

    /// With whole minutes, the first minute reads "<1m" and the next check is when it is up — not
    /// in a second.
    #[test]
    fn whole_minutes_read_under_a_minute_and_wake_once_a_minute() {
        let at = SystemTime::now() - Duration::from_secs(20);
        let mut elapsed = Elapsed::since(at, Label::new("")).minutes(true);
        assert_eq!(shown(&mut elapsed), "<1m");
        let wake = elapsed.next_redraw().expect("a timed wake while shown");
        assert!(
            (35.0..=41.0).contains(&wake),
            "about 40s until the minute: {wake}"
        );
        let mut later =
            Elapsed::since(SystemTime::now() - Duration::from_secs(150), Label::new(""))
                .minutes(true);
        assert_eq!(shown(&mut later), "2m");
    }
}

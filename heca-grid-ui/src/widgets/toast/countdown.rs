//! Sample a card's remaining lifetime on the library timer's stepped wakes.
use crate::{Base, animation::Timer, builders::LiveValue, clock, layout::metrics};
use heca_reactive::{Signal, SignalGet, signal};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

/// A countdown supplied by its owner, anchored on the receiving window's monotonic clock.
/// The toast's `countdown` duration remains the full span, not the remaining time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastClock {
    /// `remaining` time was left at `sampled_at`.
    Running {
        sampled_at: Instant,
        remaining: Duration,
    },
    /// Frozen with this much time left.
    Paused(Duration),
}

impl ToastClock {
    fn left(self, now: Instant) -> Duration {
        match self {
            Self::Running {
                sampled_at,
                remaining,
            } => remaining.saturating_sub(now.saturating_duration_since(sampled_at)),
            Self::Paused(left) => left,
        }
    }
}

pub(super) type Input = Option<(Duration, Option<ToastClock>)>;

pub(super) struct Bar {
    input: Signal<Input>,
    fraction: Timer<Option<f32>>,
}

impl Bar {
    pub fn new(base: &mut Base, source: LiveValue<Input>, paused: Signal<bool>) -> Self {
        let input = signal(source.now_untracked());
        source.show_in(input, base);
        let local = Cell::new(None::<(Duration, Instant, ToastClock)>);
        let fraction = base.shown_timer(move |shown_since| {
            let Some((total, supplied)) = input.get() else {
                local.set(None);
                return (None, None);
            };
            let now = clock::now();
            let clock = if let Some(clock) = supplied {
                local.set(None);
                clock
            } else {
                let paused = paused.get();
                let Some(since) = shown_since else {
                    return (Some(if total.is_zero() { 0.0 } else { 1.0 }), None);
                };
                let prev = local
                    .get()
                    .filter(|(span, start, _)| *span == total && *start == since)
                    .map(|(_, _, c)| c)
                    .unwrap_or(ToastClock::Running {
                        sampled_at: now,
                        remaining: total,
                    });
                let next = match (paused, prev) {
                    (true, ToastClock::Running { .. }) => ToastClock::Paused(prev.left(now)),
                    (false, ToastClock::Paused(remaining)) => ToastClock::Running {
                        sampled_at: now,
                        remaining,
                    },
                    _ => prev,
                };
                local.set(Some((total, since, next)));
                next
            };
            let left = clock.left(now).min(total);
            if left.is_zero() {
                return (Some(0.0), None);
            }
            let value = (left.as_secs_f64() / total.as_secs_f64()) as f32;
            let step = (total / (metrics().toast.countdown_steps as u32).max(1))
                .max(Duration::from_nanos(1));
            let wake = matches!(clock, ToastClock::Running { .. }).then(|| left.min(step));
            (Some(value), wake)
        });
        base.repaint_on(move || {
            fraction.get();
        });
        Self { input, fraction }
    }

    pub fn follow(&self, source: LiveValue<Input>, base: &Base) {
        source.show_in(self.input, base);
    }

    pub fn fraction(&self) -> Option<f32> {
        self.fraction.get()
    }
}

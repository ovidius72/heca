//! Paint-driven motion. Each placement owns its deadlines, even when several
//! windows share a trigger. The frame walk advances only what paint scheduled.

use super::{Easing, run::Run};
use crate::Base;
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Playback {
    Press,
    Burst,
    Once,
    Repeat { duration: Option<Duration> },
}

#[derive(Clone, Copy)]
pub(crate) struct Booked {
    generation: u64,
    pub(crate) at: Instant,
    until: Option<Instant>,
}

impl Booked {
    fn wake(self) -> Option<f32> {
        let now = crate::clock::now();
        self.until
            .is_none_or(|end| now <= end)
            .then(|| self.at.saturating_duration_since(now).as_secs_f32())
    }
}

/// One local deadline per visual channel, independent of the shared request.
#[derive(Default)]
pub(crate) struct Pulse {
    booked: Cell<Option<Booked>>,
    lit: Cell<bool>,
    sampled: Cell<bool>,
    pub(crate) painting: Cell<Option<f32>>,
    source: Cell<Option<crate::FlashHandle>>,
}

impl Pulse {
    pub(crate) fn bind(&self, source: Option<crate::FlashHandle>) {
        if self.source.replace(source) != source {
            self.booked.set(None);
        }
    }

    /// An echo can be visible even when the ordinary placement is clipped.
    pub(crate) fn clipped(&self, base: &Base) {
        if !self.sampled.get() {
            self.sample(base, None);
        }
    }

    pub(crate) fn sample(&self, base: &Base, sample: Option<Sample>) -> f32 {
        self.sampled.set(true);
        self.booked.set(sample.and_then(|s| s.next));
        // Damage follows what reached the screen, even after tick consumed the wake.
        let was_lit = self.lit.replace(sample.is_some_and(|s| s.strength > 0.));
        if was_lit || sample.is_some() {
            base.dirty_next_paint();
        }
        sample.map_or(0., |s| s.strength)
    }
}

impl Run for Pulse {
    fn step(&self, _dt: f32, shown: bool) -> bool {
        self.sampled.set(false);
        // A press that reached the screen needs one last frame even if presentation
        // was slow. A new frame consumes that obligation; paint can renew it.
        if !shown || self.booked.get().is_some_and(|b| b.until.is_none()) {
            self.booked.set(None);
        }
        false
    }

    fn wake(&self) -> Option<f32> {
        let booked = self.booked.get()?;
        if self.source.get()?.generation()? != booked.generation {
            return None;
        }
        booked.wake()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Sample {
    pub(crate) strength: f32,
    next: Option<Booked>,
}

/// Resolve one pulse and its next visible change against the same theme and instant.
pub(crate) fn sample(
    generation: u64,
    playback: Playback,
    started: Instant,
    style: heca_theme::FlashStyle,
    theme: &heca_theme::Theme,
    now: Instant,
) -> Option<Sample> {
    let press = matches!(playback, Playback::Press);
    let duration = if press {
        heca_theme::Speed::Normal.into()
    } else {
        style.duration
    };
    let lit = duration.duration(theme).as_secs_f64();
    if lit <= 0. {
        return None;
    }
    let cycle = lit + style.pause.duration(theme).as_secs_f64();
    let lifetime = match playback {
        Playback::Press | Playback::Once => lit,
        Playback::Burst => cycle * f64::from(style.pulses.max(1)),
        Playback::Repeat { duration } => duration.map_or(f64::INFINITY, |d| d.as_secs_f64()),
    };
    let elapsed = now.saturating_duration_since(started).as_secs_f64();
    if elapsed >= lifetime {
        return None;
    }
    let phase = elapsed % cycle;
    let strength = if phase >= lit {
        0.
    } else if matches!(playback, Playback::Repeat { .. }) {
        ((1. - (std::f64::consts::TAU * phase / lit).cos()) * 0.5) as f32
    } else {
        1. - Easing::Linear.apply((phase / lit) as f32)
    };
    // Share a beat across controls. During the dark interval sleep until the next pulse.
    let delay = if phase < lit {
        let step = Duration::from_secs_f64(1. / f64::from(style.frames_per_second.max(1)));
        crate::clock::until_beat(step)
            .as_secs_f64()
            .min(lit - phase)
    } else {
        cycle - phase
    };
    let next = Duration::try_from_secs_f64(delay.min(lifetime - elapsed))
        .ok()
        .and_then(|delay| {
            let at = now.checked_add(delay)?;
            Some(Booked {
                generation,
                at,
                until: if press {
                    None
                } else {
                    Some(at.checked_add(Duration::try_from_secs_f64(cycle).ok()?)?)
                },
            })
        });
    Some(Sample { strength, next })
}

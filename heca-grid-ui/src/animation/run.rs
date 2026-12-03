//! **A value moving now** — the runs behind [`Animated`](super::Animated) and
//! [`Cycling`](super::Cycling), kept by the widget's base and stepped by the frame walk. A widget
//! never steps one: it reads the handle it was given, and the library does the rest.

use super::countdown::Countdown;
use super::glide::Glide;
use super::interpolate::{Distance, Interpolate};
use super::transition::{Cycle, Easing, Repeat, Transition};
use heca_reactive::{Signal, SignalGet, SignalUpdate};
use std::cell::RefCell;
use std::rc::{Rc, Weak};

/// **One value moving**, as its base keeps it.
pub(crate) trait Run {
    /// Step by `dt` seconds. `shown`: the widget and every ancestor are shown — a value nobody sees
    /// does not move and asks for no frame. `true` while it is still moving.
    fn step(&self, dt: f32, shown: bool) -> bool;
}

// ── A transition: to each new value of its source ────────────────────────────────────────────────

/// **A transition's state.** The run moves along a *path* between two ends; where it is on that
/// path is a share of the full time, so a value turning back takes only the share it undoes.
pub(crate) struct Moving<T> {
    out: Signal<T>,
    clock: Countdown,
    easing: Easing,
    /// The two ends of the full path.
    start: T,
    end: T,
    /// Where on the path (`0.0` = `start`, `1.0` = `end`) the current run began and is going.
    pos_from: f32,
    pos_to: f32,
    /// The values the current run goes between.
    run_from: T,
    run_to: T,
    /// Whether the last step saw the widget shown — `false` until one has.
    shown: bool,
    /// A value arrived while nobody could see it: written, with no run, at the next shown step.
    pending: bool,
}

impl<T: Interpolate> Moving<T> {
    pub(crate) fn new(out: Signal<T>, how: Transition) -> Self {
        let at = out.get_untracked();
        Self {
            out,
            clock: Countdown::new(how.0.timing),
            easing: how.0.easing,
            start: at.clone(),
            end: at.clone(),
            pos_from: 0.0,
            pos_to: 0.0,
            run_from: at.clone(),
            run_to: at,
            // Nothing moves, and no frame is asked for, before a step has seen it shown.
            shown: false,
            pending: false,
        }
    }

    /// Where on the path the value is now.
    fn position(&self) -> f32 {
        match self.clock.progress() {
            Some(p) => self.pos_from + (self.pos_to - self.pos_from) * p,
            None => self.pos_to,
        }
    }

    /// **Rest at `value`, with no run** — a value the run did not get to show.
    fn rest_at(&mut self, value: T) {
        self.clock.cancel();
        self.start = value.clone();
        self.end = value.clone();
        self.pos_from = 0.0;
        self.pos_to = 0.0;
        self.run_from = value.clone();
        self.run_to = value;
    }

    /// **Go to `to`** — the rules of a transition. Returns what to write now: the value itself
    /// when it is a cut. Written by the caller, once this state is let go, so whoever follows the
    /// value may read it back.
    fn retarget(&mut self, to: T) -> Option<T> {
        // (c) The same target changes nothing.
        if to == self.run_to {
            return None;
        }
        // (h) Nobody sees it: no run, no frame; shown again, it is simply there. A cut has no run
        // to skip, so it is written now, shown or not: whoever reads the value reads the new one.
        if !self.shown {
            let cut = self.clock.seconds() <= 0.0;
            self.rest_at(to.clone());
            self.pending = !cut;
            return cut.then_some(to);
        }
        let now = self.out.get_untracked();
        let mut here = self.position();
        // (a) Back to one end of the path: only the share of the way to it.
        // (b) Anywhere else: a new path from here, the full time.
        let (target, share) = if to == self.start {
            (0.0, here)
        } else if to == self.end {
            (1.0, 1.0 - here)
        } else {
            self.start = now.clone();
            self.end = to.clone();
            here = 0.0;
            (1.0, 1.0)
        };
        self.pos_from = here;
        self.pos_to = target;
        self.run_from = now;
        self.run_to = to.clone();
        // (d, e) The time is read for this run; none at all is a cut.
        if self.clock.start_share(share) {
            crate::component::request_frame();
            None
        } else {
            self.pos_from = target;
            Some(to)
        }
    }

    /// One frame of the run: what to write, and whether it goes on.
    fn advance(&mut self, dt: f32, shown: bool) -> (Option<T>, bool) {
        self.shown = shown;
        if !shown {
            // Hidden mid-run: it ends where it was going, shown again with no run.
            if self.clock.is_running() {
                let to = self.run_to.clone();
                self.rest_at(to);
                self.pending = true;
            }
            return (None, false);
        }
        if std::mem::take(&mut self.pending) {
            return (Some(self.run_to.clone()), false);
        }
        if !self.clock.is_running() {
            return (None, false);
        }
        let going = self.clock.tick(dt);
        let value = match self.clock.progress() {
            Some(p) if going => self
                .run_from
                .interpolate(&self.run_to, self.easing.apply(p)),
            _ => self.run_to.clone(),
        };
        (Some(value), going)
    }
}

/// **Follow `source` into the transition `state`** — the effect that hands each new value over.
/// Its first run only learns where the source is (a value set while the widget was built is no
/// change); it stops once the widget, which owns the state, is gone.
pub(crate) fn follow_source<T: Interpolate>(
    state: Weak<RefCell<Moving<T>>>,
    source: crate::builders::LiveValue<T>,
) {
    heca_reactive::create_effect(move |seen: Option<()>| {
        let value = source.now();
        let Some(state) = state.upgrade() else { return };
        let (out, write) = {
            let mut moving = state.borrow_mut();
            let write = if seen.is_none() {
                moving.rest_at(value.clone());
                Some(value)
            } else {
                moving.retarget(value)
            };
            (moving.out, write)
        };
        if let Some(value) = write {
            out.set(value);
        }
    });
}

/// A transition as its base keeps it.
pub(crate) struct TransitionRun<T>(pub(crate) Rc<RefCell<Moving<T>>>);

impl<T: Interpolate> Run for TransitionRun<T> {
    fn step(&self, dt: f32, shown: bool) -> bool {
        let (out, (write, going)) = {
            let mut moving = self.0.borrow_mut();
            (moving.out, moving.advance(dt, shown))
        };
        if let Some(value) = write {
            out.set(value);
        }
        going
    }
}

// ── A glide: settling toward a target that may keep moving ───────────────────────────────────────

/// **A glide's state.** No path and no clock: each frame covers the same share of what is left to
/// the target, so a new target changes where it heads and nothing else.
pub(crate) struct Settling<T> {
    out: Signal<T>,
    how: Glide,
    target: T,
    /// Whether the last step saw the widget shown — `false` until one has.
    shown: bool,
    /// A target arrived while nobody could see it: written, with no glide, at the next shown step.
    pending: bool,
}

impl<T: Distance> Settling<T> {
    pub(crate) fn new(out: Signal<T>, how: Glide) -> Self {
        let target = out.get_untracked();
        Self {
            out,
            how,
            target,
            shown: false,
            pending: false,
        }
    }

    /// The time constant now, in seconds, in the window's theme.
    fn seconds(&self) -> f32 {
        crate::layout::metrics().seconds(self.how.timing)
    }

    /// **Head for `to`.** Returns what to write now: the target itself when it is a cut.
    fn retarget(&mut self, to: T) -> Option<T> {
        if to == self.target {
            return None;
        }
        self.target = to.clone();
        // A cut is written now, shown or not: there is no glide to skip, and whoever reads the
        // value reads the new one.
        if self.seconds() <= 0.0 {
            self.pending = false;
            return Some(to);
        }
        if !self.shown {
            self.pending = true;
            return None;
        }
        crate::component::request_frame();
        None
    }

    /// **There now** — the target, with no glide. Returns what to write; a value already there
    /// wakes nobody, because a signal writes only a value that changed.
    fn snap(&mut self) -> T {
        self.pending = false;
        self.target.clone()
    }

    /// One frame: what to write, and whether it goes on.
    fn advance(&mut self, dt: f32, shown: bool) -> (Option<T>, bool) {
        self.shown = shown;
        let now = self.out.get_untracked();
        if !shown {
            // Hidden mid-glide: it is simply there when shown again.
            self.pending |= now != self.target;
            return (None, false);
        }
        if std::mem::take(&mut self.pending) {
            return (Some(self.target.clone()), false);
        }
        if now == self.target {
            return (None, false);
        }
        let seconds = self.seconds();
        if seconds <= 0.0 {
            return (Some(self.target.clone()), false);
        }
        // The share of what is left covered in `dt`: frame-rate independent, so one long frame
        // lands where many short ones do.
        let share = 1.0 - (-(f64::from(dt.max(0.0)) / f64::from(seconds))).exp();
        let next = now.interpolate(&self.target, share as f32);
        if next.distance(&self.target) < self.how.arrive_within {
            return (Some(self.target.clone()), false);
        }
        (Some(next), true)
    }
}

/// **Follow `source` into the glide `state`**, and land it when `snaps` is told — the effects
/// behind [`Gliding`](super::Gliding). The first run only learns where the source is; they stop
/// once the widget, which owns the state, is gone.
pub(crate) fn follow_glide<T: Distance>(
    state: Weak<RefCell<Settling<T>>>,
    source: crate::builders::LiveValue<T>,
    snaps: Signal<()>,
) {
    let snapped = state.clone();
    heca_reactive::create_effect(move |seen: Option<()>| {
        let value = source.now();
        let Some(state) = state.upgrade() else { return };
        let (out, write) = {
            let mut settling = state.borrow_mut();
            let write = if seen.is_none() {
                settling.target = value.clone();
                Some(value)
            } else {
                settling.retarget(value)
            };
            (settling.out, write)
        };
        if let Some(value) = write {
            out.set(value);
        }
    });
    heca_reactive::create_effect(move |seen: Option<()>| {
        snaps.get();
        let Some(state) = snapped.upgrade() else {
            return;
        };
        if seen.is_none() {
            return;
        }
        let (out, value) = {
            let mut settling = state.borrow_mut();
            (settling.out, settling.snap())
        };
        out.set(value);
    });
}

/// A glide as its base keeps it.
pub(crate) struct GlideRun<T>(pub(crate) Rc<RefCell<Settling<T>>>);

impl<T: Distance> Run for GlideRun<T> {
    fn step(&self, dt: f32, shown: bool) -> bool {
        let (out, (write, going)) = {
            let mut settling = self.0.borrow_mut();
            (settling.out, settling.advance(dt, shown))
        };
        if let Some(value) = write {
            out.set(value);
        }
        going
    }
}

// ── A cycle: between two values, on its own ──────────────────────────────────────────────────────

/// **A cycle's state.**
pub(crate) struct Looping<T> {
    out: Signal<T>,
    clock: Countdown,
    easing: Easing,
    repeat: Repeat,
    from: T,
    to: T,
    /// Runs finished since it last started.
    laps: u32,
    /// Whether it plays (CSS `animation-play-state`).
    playing: bool,
    /// Playing but not running yet, or hidden mid-run: it starts from `from` at the next shown step.
    resume: bool,
    /// Whether the last step saw the widget shown — `false` until one has.
    shown: bool,
}

impl<T: Interpolate> Looping<T> {
    /// The cycle at rest at `from`: nothing moves before the widget is laid out and shown.
    pub(crate) fn new(out: Signal<T>, from: T, to: T, how: Cycle) -> Self {
        Self {
            out,
            clock: Countdown::new(how.timed.timing),
            easing: how.timed.easing,
            repeat: how.repeat,
            from,
            to,
            laps: 0,
            playing: false,
            resume: false,
            shown: false,
        }
    }

    /// **Start from `from`.** Returns what to write: `from` while it runs, `to` when there is no run
    /// at all (no time: a cut), `from` again when it plays no times.
    fn begin(&mut self) -> T {
        self.laps = 0;
        if self.repeat == Repeat::Times(0) {
            self.clock.cancel();
            return self.from.clone();
        }
        if self.clock.start() {
            self.from.clone()
        } else {
            self.to.clone()
        }
    }

    /// **Play or stop.** Stopped, it rests at `from` and asks for nothing. Playing, it starts from
    /// `from` — now, when the widget is shown; at the next shown step, when it is not yet.
    pub(crate) fn play(&mut self, playing: bool) -> T {
        self.playing = playing;
        self.clock.cancel();
        self.resume = playing && !self.shown;
        if playing && self.shown {
            let value = self.begin();
            crate::component::request_frame();
            value
        } else {
            self.from.clone()
        }
    }

    /// Start over from `from`, if it plays.
    pub(crate) fn restart(&mut self) -> Option<T> {
        self.playing.then(|| self.play(true))
    }

    fn advance(&mut self, dt: f32, shown: bool) -> (Option<T>, bool) {
        self.shown = shown;
        if !shown {
            if self.clock.is_running() {
                self.clock.cancel();
                self.resume = true;
                return (Some(self.from.clone()), false);
            }
            return (None, false);
        }
        if std::mem::take(&mut self.resume) && self.playing {
            let value = self.begin();
            return (Some(value), self.clock.is_running());
        }
        if !self.clock.is_running() {
            return (None, false);
        }
        if self.clock.tick(dt) {
            let p = self.clock.progress().unwrap_or_default();
            return (
                Some(self.from.interpolate(&self.to, self.easing.apply(p))),
                true,
            );
        }
        // A run ended: another, or rest at `to`.
        self.laps = self.laps.saturating_add(1);
        let again = match self.repeat {
            Repeat::Forever => true,
            Repeat::Times(times) => self.laps < times,
        };
        if again && self.clock.start() {
            (Some(self.from.clone()), true)
        } else {
            (Some(self.to.clone()), false)
        }
    }
}

/// When a control's first value counts.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum FirstRun {
    /// Applied: whether it plays is the state it starts in (`running(false)` never starts).
    Applies,
    /// Only learnt: a restart is an event, not a state.
    Learns,
}

/// **Follow `read` into the cycle `state` with `act`** — the effects behind `running` and
/// `restart`, started at the first layout. It stops once the widget is gone.
pub(crate) fn follow_control<T: Interpolate, V: Clone + PartialEq + 'static>(
    state: Weak<RefCell<Looping<T>>>,
    read: impl Fn() -> V + 'static,
    first: FirstRun,
    act: impl Fn(&mut Looping<T>, V) -> Option<T> + 'static,
) {
    heca_reactive::create_effect(move |seen: Option<()>| {
        let value = read();
        let Some(state) = state.upgrade() else { return };
        if seen.is_none() && first == FirstRun::Learns {
            return;
        }
        let (out, write) = {
            let mut looping = state.borrow_mut();
            let write = act(&mut looping, value);
            (looping.out, write)
        };
        if let Some(value) = write {
            out.set(value);
        }
    });
}

/// A cycle as its base keeps it.
pub(crate) struct CycleRun<T>(pub(crate) Rc<RefCell<Looping<T>>>);

impl<T: Interpolate> Run for CycleRun<T> {
    fn step(&self, dt: f32, shown: bool) -> bool {
        let (out, (write, going)) = {
            let mut looping = self.0.borrow_mut();
            (looping.out, looping.advance(dt, shown))
        };
        if let Some(value) = write {
            out.set(value);
        }
        going
    }
}

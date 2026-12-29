//! **A value moving now** — the runs behind [`Animated`](super::Animated) and
//! [`Cycling`](super::Cycling), kept by the widget's base and stepped by the frame walk. A widget
//! never steps one: it reads the handle it was given, and the library does the rest.

use super::countdown::Countdown;
use super::glide::Glide;
use super::interpolate::{Distance, Interpolate};
use super::transition::{Cycle, Easing, Repeat, Transition};
use crate::component::{FrameWake, observe_frame};
use heca_reactive::{Signal, SignalGet, SignalUpdate};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// All motion on a widget shares the theme captured by its own layout.
/// Signal writes may arrive during another window's turn.
pub(crate) type Observer = Rc<RefCell<crate::layout::Metrics>>;

/// **One value moving**, as its base keeps it.
pub(crate) trait Run {
    /// A continuous loop has no completion or timed jump to deliver while clipped.
    fn follows_paint(&self) -> bool {
        false
    }

    /// Timers and cycles start on their own. A transition at rest waits for its source.
    fn starts_on_mount(&self) -> bool {
        false
    }

    /// Step by `dt` seconds. `shown`: the widget and every ancestor are shown — a value nobody sees
    /// does not move and asks for no frame. `true` while it is still moving.
    fn step(&self, dt: f32, shown: bool) -> bool;

    /// **Seconds until its value next changes, for a timed run** — a
    /// stepped cycle's next jump, a timer's next tick. A continuous cycle returns zero.
    /// `None` means no deadline. The host sleeps until the soonest.
    fn wake(&self) -> Option<f32> {
        None
    }
}

// ── A transition: to each new value of its source ────────────────────────────────────────────────

/// **A transition's state.** The run moves along a *path* between two ends; where it is on that
/// path is a share of the full time, so a value turning back takes only the share it undoes.
pub(crate) struct Moving<T> {
    out: Signal<T>,
    clock: Countdown,
    // The writer of a shared signal may be running in another window.
    observer: Observer,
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
    pub(crate) fn new(observer: Observer, out: Signal<T>, how: Transition) -> Self {
        let at = out.get_untracked();
        Self {
            out,
            clock: Countdown::new(how.0.timing),
            observer,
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
    fn retarget(&mut self, to: T, window: &FrameWake) -> Option<T> {
        // (c) The same target changes nothing.
        if to == self.run_to {
            return None;
        }
        // (g) Nothing lies between here and `to` — a value appearing from none: a jump, written
        // now, shown or not, as a cut is.
        if self.out.get_untracked().interpolate(&to, 0.0) == to {
            self.rest_at(to.clone());
            return Some(to);
        }
        // (h) Nobody sees it: no run, no frame; shown again, it is simply there. A cut has no run
        // to skip, so it is written now, shown or not: whoever reads the value reads the new one.
        if !self.shown {
            let cut = self.clock.seconds_in(&self.observer.borrow()) <= 0.0;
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
        if self.clock.start_in(share, &self.observer.borrow()) {
            window.request();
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
    observe_frame(move |seen: Option<()>, window| {
        let value = source.now();
        let Some(state) = state.upgrade() else { return };
        let (out, write) = {
            let mut moving = state.borrow_mut();
            let write = if seen.is_none() {
                moving.rest_at(value.clone());
                Some(value)
            } else {
                moving.retarget(value, window)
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
    observer: Observer,
    out: Signal<T>,
    how: Glide,
    target: T,
    /// Whether the last step saw the widget shown — `false` until one has.
    shown: bool,
    /// A target arrived while nobody could see it: written, with no glide, at the next shown step.
    pending: bool,
}

impl<T: Distance> Settling<T> {
    pub(crate) fn new(observer: Observer, out: Signal<T>, how: Glide) -> Self {
        let target = out.get_untracked();
        Self {
            observer,
            out,
            how,
            target,
            shown: false,
            pending: false,
        }
    }

    /// The time constant now, in seconds, in the window's theme.
    fn seconds(&self) -> f32 {
        self.observer.borrow().seconds(self.how.timing)
    }

    /// **Head for `to`.** Returns what to write now: the target itself when it is a cut.
    fn retarget(&mut self, to: T, window: &FrameWake) -> Option<T> {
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
        window.request();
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
    observe_frame(move |seen: Option<()>, window| {
        let value = source.now();
        let Some(state) = state.upgrade() else { return };
        let (out, write) = {
            let mut settling = state.borrow_mut();
            let write = if seen.is_none() {
                settling.target = value.clone();
                Some(value)
            } else {
                settling.retarget(value, window)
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
    observer: Observer,
    out: Signal<T>,
    clock: Countdown,
    easing: Easing,
    repeat: Repeat,
    from: T,
    to: T,
    /// Runs finished since it last started.
    laps: u32,
    /// Whether it plays — stopped, it rests at `from`.
    playing: bool,
    /// Held where it is (CSS `animation-play-state: paused`): it neither moves nor asks for a wake,
    /// and goes on from there when let go.
    held: bool,
    /// Playing but not running yet, or hidden mid-run: it starts from `from` at the next shown step.
    resume: bool,
    /// Whether the last step saw the widget shown — `false` until one has.
    shown: bool,
    /// Stepped cycles sleep between jumps. The host can cap its animation
    /// delta, so measure their actual time on the same clock as timers.
    sampled: Option<std::time::Instant>,
    /// A frame after a pause or restart may include time before the control event.
    resumed_at: Option<std::time::Instant>,
}

impl<T: Interpolate> Looping<T> {
    /// The cycle at rest at `from`: nothing moves before the widget is laid out and shown.
    pub(crate) fn new(observer: Observer, out: Signal<T>, from: T, to: T, how: Cycle) -> Self {
        Self {
            observer,
            out,
            clock: Countdown::new(how.timed.timing),
            easing: how.timed.easing,
            repeat: how.repeat,
            from,
            to,
            laps: 0,
            playing: false,
            held: false,
            resume: false,
            shown: false,
            sampled: None,
            resumed_at: None,
        }
    }

    /// **Start from `from`.** Returns what to write: `from` while it runs, `to` when there is no run
    /// at all (no time: a cut), `from` again when it plays no times.
    fn begin(&mut self) -> T {
        self.sampled = self.easing.next_jump(0.).map(|_| crate::clock::now());
        self.laps = 0;
        if self.repeat == Repeat::Times(0) {
            self.clock.cancel();
            return self.from.clone();
        }
        if self.clock.start_in(1., &self.observer.borrow()) {
            self.from.clone()
        } else {
            self.to.clone()
        }
    }

    /// **Play or stop.** Stopped, it rests at `from` and asks for nothing. Playing, it starts from
    /// `from` — now, when the widget is shown; at the next shown step, when it is not yet.
    pub(crate) fn play(&mut self, playing: bool, window: &FrameWake) -> T {
        self.playing = playing;
        self.clock.cancel();
        self.resume = playing && !self.shown;
        if playing && self.shown {
            let value = self.begin();
            window.request();
            value
        } else {
            self.from.clone()
        }
    }

    /// **Hold it where it is, or let it go on** — CSS `animation-play-state: paused`. Nothing is
    /// written: the value stays where it was.
    pub(crate) fn hold(&mut self, held: bool, window: &FrameWake) -> Option<T> {
        let last = if held && !self.held && self.shown && self.sampled.is_some() {
            self.advance(0., true).0
        } else {
            None
        };
        if held != self.held && self.sampled.is_some() {
            self.sampled = Some(crate::clock::now());
        }
        if self.held && !held {
            self.resumed_at = Some(crate::clock::now());
        }
        self.held = held;
        if !held && self.clock.is_running() {
            window.request();
        }
        last
    }

    /// Start over from `from`, if it plays.
    pub(crate) fn restart(&mut self, window: &FrameWake) -> Option<T> {
        self.playing.then(|| {
            self.resumed_at = Some(crate::clock::now());
            self.play(true, window)
        })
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
        if !self.clock.is_running() || self.held {
            return (None, false);
        }
        let dt = self
            .resumed_at
            .take()
            .map_or(dt, |at| dt.min(crate::clock::since(at).as_secs_f32()));
        let dt = match &mut self.sampled {
            Some(last) => {
                let now = crate::clock::now();
                now.saturating_duration_since(std::mem::replace(last, now))
                    .as_secs_f32()
            }
            None => dt,
        };
        let left = self.clock.seconds_until(1.).unwrap_or_default();
        if self.clock.tick(dt) {
            let p = self.clock.progress().unwrap_or_default();
            // A stepped pace changes only at its jumps: it sleeps until the next one (`wake`)
            // instead of asking for every frame.
            let every_frame = self.easing.next_jump(p).is_none();
            return (
                Some(self.from.interpolate(&self.to, self.easing.apply(p))),
                every_frame,
            );
        }
        // A run ended: another, or rest at `to`.
        let over = if self.sampled.is_some() {
            (dt - left).max(0.)
        } else {
            0.
        };
        let span = self.clock.seconds_in(&self.observer.borrow());
        let skipped = if span > 0. {
            (over / span).floor() as u32
        } else {
            0
        };
        self.laps = self.laps.saturating_add(1).saturating_add(skipped);
        let again = match self.repeat {
            Repeat::Forever => true,
            Repeat::Times(times) => self.laps < times,
        };
        if again && self.clock.start_in(1., &self.observer.borrow()) {
            if over > 0. {
                self.clock.tick(over % span);
            }
            let p = self.clock.progress().unwrap_or_default();
            (
                Some(self.from.interpolate(&self.to, self.easing.apply(p))),
                self.easing.next_jump(p).is_none(),
            )
        } else {
            (Some(self.to.clone()), false)
        }
    }
}

impl<T> Looping<T> {
    /// Continuous motion needs a frame immediately, even when layout started it after the walk.
    fn wake(&self) -> Option<f32> {
        if self.held {
            return None;
        }
        let p = self.clock.progress()?;
        let Some(next) = self.easing.next_jump(p) else {
            return Some(0.);
        };
        let elapsed = self
            .sampled
            .map_or(0., |last| crate::clock::since(last).as_secs_f32());
        Some((self.clock.seconds_until(next)? - elapsed).max(0.))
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
    act: impl Fn(&mut Looping<T>, V, &FrameWake) -> Option<T> + 'static,
) {
    observe_frame(move |seen: Option<()>, window| {
        let value = read();
        let Some(state) = state.upgrade() else { return };
        if seen.is_none() && first == FirstRun::Learns {
            return;
        }
        let (out, write) = {
            let mut looping = state.borrow_mut();
            let write = act(&mut looping, value, window);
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
    fn follows_paint(&self) -> bool {
        let cycle = self.0.borrow();
        cycle.repeat == Repeat::Forever && cycle.easing.next_jump(0.).is_none()
    }

    fn starts_on_mount(&self) -> bool {
        true
    }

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

    fn wake(&self) -> Option<f32> {
        self.0.borrow().wake()
    }
}

// ── A timer: a value worked out again when it says it changes ───────────────────────────────────

/// **A timer's state**: what it shows, how to work it out, and when that next changes.
pub(crate) struct Ticking<T> {
    out: Signal<T>,
    /// The value now, and how long until it next changes (`None`: it never does again).
    read: std::rc::Rc<dyn Fn() -> (T, Option<std::time::Duration>)>,
    /// **Set when a value `read` reads has changed** — it is worked out again at the next shown
    /// frame, so a deadline it reads (one set later, moved, cleared) is never missed.
    stale: std::rc::Rc<std::cell::Cell<bool>>,
    /// When it is worked out again — `None` once it never changes again.
    due: Option<std::time::Instant>,
    /// A timer nobody sees asks for no wake. A local duration starts on its first shown frame.
    shown_since: Rc<Cell<Option<std::time::Instant>>>,
}

impl<T: Clone + PartialEq + 'static> Ticking<T> {
    /// A timer showing what `read` says now.
    pub(crate) fn new(
        out: Signal<T>,
        sample: impl Fn(Option<std::time::Instant>) -> (T, Option<std::time::Duration>) + 'static,
    ) -> Self {
        let shown_since = Rc::new(Cell::new(None));
        let since = shown_since.clone();
        let read: std::rc::Rc<dyn Fn() -> (T, Option<std::time::Duration>)> =
            std::rc::Rc::new(move || sample(since.get()));
        let stale = std::rc::Rc::new(std::cell::Cell::new(false));
        // What it reads is followed: a change marks it to be worked out again, and asks a frame.
        let (follows, marks) = (read.clone(), stale.clone());
        observe_frame(move |first: Option<()>, window| {
            let _ = follows();
            if first.is_some() {
                marks.set(true);
                window.request();
            }
        });
        let mut ticking = Self {
            out,
            read,
            stale,
            due: None,
            shown_since,
        };
        ticking.work_out();
        // Worked out again at its first shown frame, so what was said after it was made counts.
        ticking.due = Some(crate::clock::now());
        ticking
    }

    fn work_out(&mut self) {
        let (value, next) = heca_reactive::untrack(|| (self.read)());
        if self.out.get_untracked() != value {
            self.out.set(value);
        }
        self.due = next.and_then(|after| crate::clock::now().checked_add(after));
    }
}

/// A timer as its base keeps it.
pub(crate) struct TimerRun<T>(pub(crate) RefCell<Ticking<T>>);

impl<T: Clone + PartialEq + 'static> Run for TimerRun<T> {
    fn starts_on_mount(&self) -> bool {
        true
    }

    fn step(&self, _dt: f32, shown: bool) -> bool {
        let mut ticking = self.0.borrow_mut();
        if shown != ticking.shown_since.get().is_some() {
            ticking.shown_since.set(shown.then(crate::clock::now));
            ticking.stale.set(true);
        }
        let due = ticking.due.is_some_and(|due| crate::clock::now() >= due);
        if shown && (due || ticking.stale.get()) {
            ticking.stale.set(false);
            ticking.work_out();
        }
        // Never every frame: it wakes the host at its next change.
        false
    }

    fn wake(&self) -> Option<f32> {
        let ticking = self.0.borrow();
        // A timer nobody sees asks for no wake, changed or not: it is worked out once it is shown.
        if ticking.stale.get() && ticking.shown_since.get().is_some() {
            return Some(0.0);
        }
        let due = ticking
            .due
            .filter(|_| ticking.shown_since.get().is_some())?;
        Some(
            due.saturating_duration_since(crate::clock::now())
                .as_secs_f32(),
        )
    }
}

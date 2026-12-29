//! The moving values and timers owned by a widget.

use super::*;

impl Base {
    fn motion_observer(&mut self) -> crate::animation::run::Observer {
        self.motion_theme
            .get_or_insert_with(|| {
                std::rc::Rc::new(std::cell::RefCell::new(crate::layout::metrics()))
            })
            .clone()
    }

    /// **A value moving to each new value of `source`** — CSS `transition`, SwiftUI `.animation(_,
    /// value:)`. Read the handle where the widget draws; the widget is drawn again on every frame
    /// the value moves, and nothing steps it by hand:
    ///
    /// ```ignore
    /// // a toggle's knob, in its constructor:
    /// let knob = base.animate(move || if on.get() { 1.0 } else { 0.0 }, Transition::new(Speed::Fast));
    /// ```
    ///
    /// It starts at the source's value. A new value runs for the full time from where it is; going
    /// back to where it came from takes only the share of the way it undoes; the same value
    /// changes nothing; no time at all is a cut. While the widget is not shown nothing moves and no
    /// frame is asked for: shown again, it is at its source's value.
    pub fn animate<T: crate::animation::Interpolate>(
        &mut self,
        source: impl crate::builders::IntoLive<T>,
        how: crate::animation::Transition,
    ) -> crate::animation::Animated<T> {
        use crate::animation::run::{Moving, TransitionRun, follow_source};
        let source = source.into_live();
        let out = self.scoped(|| heca_reactive::signal(source.now_untracked()));
        self.repaint_on(out);
        if source.changes() {
            let state = std::rc::Rc::new(std::cell::RefCell::new(Moving::new(
                self.motion_observer(),
                out,
                how,
            )));
            let follows = std::rc::Rc::downgrade(&state);
            self.run_starts
                .push(Box::new(move || follow_source(follows, source)));
            self.runs.push(Box::new(TransitionRun(state)));
        }
        crate::animation::Animated {
            value: out.read_only(),
        }
    }

    /// **A value settling toward `source`** — the motion of a view following a target that keeps
    /// moving (a cursor, a streaming log). Each frame covers the same share of what is left to the
    /// source as it is now, so a source that moves every few milliseconds is followed with no stop
    /// at each move; see [`Glide`](crate::animation::Glide). Like [`animate`](Self::animate): it
    /// moves only while shown, asks for frames only while it moves, and stops with the widget.
    ///
    /// ```ignore
    /// let shift = base.glide(target, Glide::new(Speed::Fast));
    /// shift.snap(); // a wheel notch: there now
    /// ```
    pub fn glide<T: crate::animation::Distance>(
        &mut self,
        source: impl crate::builders::IntoLive<T>,
        how: crate::animation::Glide,
    ) -> crate::animation::Gliding<T> {
        use crate::animation::run::{GlideRun, Settling, follow_glide};
        let source = source.into_live();
        let out = self.scoped(|| heca_reactive::signal(source.now_untracked()));
        let snaps = self.scoped(|| heca_reactive::signal(()));
        self.repaint_on(out);
        if source.changes() {
            let state = std::rc::Rc::new(std::cell::RefCell::new(Settling::new(
                self.motion_observer(),
                out,
                how,
            )));
            let follows = std::rc::Rc::downgrade(&state);
            self.run_starts
                .push(Box::new(move || follow_glide(follows, source, snaps)));
            self.runs.push(Box::new(GlideRun(state)));
        }
        crate::animation::Gliding {
            value: out.read_only(),
            snaps,
        }
    }

    /// **An amount following a yes-or-no** — `0.0` while `flag` is false, `1.0` while it is true,
    /// moving between them as [`animate`](Self::animate) moves any value. What a switch's knob, a
    /// check mark or a hover glow reads where it draws:
    ///
    /// ```ignore
    /// let lit = base.animate_flag(base.hover_lit(), Transition::new(Speed::Fast));
    /// ```
    pub fn animate_flag(
        &mut self,
        flag: impl crate::builders::IntoLive<bool>,
        how: crate::animation::Transition,
    ) -> crate::animation::Animated<f32> {
        let amount = flag.into_live().map(|on| if on { 1.0 } else { 0.0 });
        self.animate(amount, how)
    }

    /// **A value worked out again at the moment it says it changes** — the library's `Timer`: a
    /// clock's words, a "3m ago" that turns into "4m ago". `read` gives the value now and how long
    /// until it next changes (`None`: never again); the library works it out again then, and the
    /// host sleeps until that moment — no frame in between, none at all while the widget is not
    /// shown. **What `read` reads is followed**: a deadline it reads from a signal, said or moved
    /// after the timer was made, is worked out again at the next frame, so it is never missed.
    ///
    /// ```ignore
    /// let words = base.timer(move || (ago(at), until_next_change(at)));
    /// // in the widget's tree:
    /// Label::new(move || words.get())
    /// ```
    pub fn timer<T: Clone + PartialEq + 'static>(
        &mut self,
        read: impl Fn() -> (T, Option<std::time::Duration>) + 'static,
    ) -> crate::animation::Timer<T> {
        self.shown_timer(move |_| read())
    }

    /// The same timer, with the start of this visible interval for clocks that begin on display.
    pub(crate) fn shown_timer<T: Clone + PartialEq + 'static>(
        &mut self,
        read: impl Fn(Option<std::time::Instant>) -> (T, Option<std::time::Duration>) + 'static,
    ) -> crate::animation::Timer<T> {
        use crate::animation::run::{Ticking, TimerRun};
        let (first, _) = heca_reactive::untrack(|| read(None));
        let out = self.scoped(|| heca_reactive::signal(first));
        // Made in the widget's scope: what it follows is let go with the widget.
        let ticking = self.scoped(|| Ticking::new(out, read));
        self.runs
            .push(Box::new(TimerRun(std::cell::RefCell::new(ticking))));
        crate::animation::Timer {
            value: out.read_only(),
        }
    }

    /// **A value moving from `from` to `to` on its own** — CSS `animation`. It plays from the
    /// moment it is made, once unless the cycle repeats, and rests at `to`; read the handle where
    /// the widget draws:
    ///
    /// ```ignore
    /// let sweep = base.cycle(0.0, 1.0, Cycle::new(period).easing(Easing::Linear).repeat_forever());
    /// ```
    ///
    /// [`Cycling::running`](crate::animation::Cycling::running) plays and stops it,
    /// [`Cycling::restart`](crate::animation::Cycling::restart) starts it over. While the widget is
    /// not shown it does not move and asks for no frame; shown again, it starts from `from`.
    /// A continuous repeating loop pauses while fully clipped. The first paint back in view
    /// schedules its next step, even if the clip only reveals part of the widget.
    pub fn cycle<T: crate::animation::Interpolate>(
        &mut self,
        from: T,
        to: T,
        how: crate::animation::Cycle,
    ) -> crate::animation::Cycling<T> {
        use crate::animation::run::{CycleRun, FirstRun, Looping, follow_control};
        use heca_reactive::SignalGet as _;
        let out = self.scoped(|| heca_reactive::signal(from.clone()));
        self.repaint_on(out);
        let state = std::rc::Rc::new(std::cell::RefCell::new(Looping::new(
            self.motion_observer(),
            out,
            from,
            to,
            how,
        )));
        let playing = self.scoped(|| heca_reactive::signal(true));
        let paused = self.scoped(|| heca_reactive::signal(false));
        let restarts = self.scoped(|| heca_reactive::signal(()));
        let (plays, holds, restarted) = (
            std::rc::Rc::downgrade(&state),
            std::rc::Rc::downgrade(&state),
            std::rc::Rc::downgrade(&state),
        );
        // Followed from the first layout, as everything a widget shows: whether it plays is applied
        // then, so a cycle told not to run never starts.
        self.run_starts.push(Box::new(move || {
            follow_control(
                plays,
                move || playing.get(),
                FirstRun::Applies,
                |looping, on, window| Some(looping.play(on, window)),
            );
            follow_control(
                holds,
                move || paused.get(),
                FirstRun::Applies,
                Looping::hold,
            );
            follow_control(
                restarted,
                move || restarts.get(),
                FirstRun::Learns,
                |looping, (), window| looping.restart(window),
            );
        }));
        self.runs.push(Box::new(CycleRun(state)));
        crate::animation::Cycling {
            value: out.read_only(),
            playing,
            paused,
            restarts,
            running_follower: crate::component::followers::FollowerSlot::new(self.scope),
            paused_follower: crate::component::followers::FollowerSlot::new(self.scope),
        }
    }

    pub(in crate::component) fn observes_motion(&self) -> bool {
        self.runs.iter().any(|run| run.follows_paint())
    }

    /// A full frame decides about continuous loops only after the new clips are known.
    pub(in crate::component) fn has_visible_motion(&self) -> bool {
        self.runs
            .iter()
            .any(|run| run.follows_paint() && run.wake().is_some())
    }

    /// A clipped loop has no deadline. Other runs on the same owner keep theirs.
    pub(in crate::component) fn active_runs(
        &self,
    ) -> impl Iterator<Item = &dyn crate::animation::run::Run> {
        self.runs
            .iter()
            .map(Box::as_ref)
            .filter(|run| !self.lifetime.clipped() || !run.follows_paint())
    }

    pub(in crate::component) fn paint_runs(
        &self,
    ) -> impl Iterator<Item = &dyn crate::animation::run::Run> {
        use crate::animation::run::Run;
        self.press_run
            .as_deref()
            .into_iter()
            .chain(self.attention_pulse())
            .map(|pulse| pulse as &dyn Run)
    }

    /// **Step the values it moves by `dt` seconds** — the frame walk's, after presence. `shown`:
    /// this widget and every ancestor are shown, as the walk worked out. `true` while any of them
    /// still moves.
    pub(in crate::component) fn step_runs(
        &mut self,
        dt: f32,
        shown: bool,
        pass: FramePass,
    ) -> bool {
        self.runs_stepped = true;
        let mut moving = false;
        for run in self.runs.iter().map(Box::as_ref).chain(self.paint_runs()) {
            if run.follows_paint() {
                // Freeze a running loop, but still deliver hide/reset and first start.
                // Otherwise a loop mounted hidden could have no wake on reveal.
                if shown && self.lifetime.clipped() && run.wake().is_some() {
                    continue;
                }
                moving |= run.step(dt, shown) && matches!(pass, FramePass::Advance);
            } else {
                moving |= run.step(dt, shown);
            }
        }
        moving
    }
}

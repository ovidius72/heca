//! [`Presence`] — whether a surface is up, and the animation carrying it there and away.

use super::{AnimationFrame, AnimationModel};

/// **Where a surface is in its coming and going.**
///
/// A widget that can appear and disappear embeds one of these the way a clickable widget embeds a
/// [`Flash`](crate::effects::Flash): construct it, [`enter`](Presence::enter) or
/// [`leave`](Presence::leave) it, tick it, and paint its [`frame`](Presence::frame).
/// [`Overlay`](crate::widgets::Overlay) is the first and the reference.
///
/// **The animation is optional and that is the whole of it.** No animation ⇒ entering and leaving
/// are instant, [`is_leaving`](Presence::is_leaving) is never true, and nothing anywhere waits for
/// anything. A surface that declares nothing is not paying for a null object — there is no object.
///
/// # The two rules that live here, so no caller repeats them
///
/// - **Entering something already up is not an arrival.** A surface is rebuilt and re-entered
///   whenever what it shows changes underneath it; replaying the arrival there made the exposé zoom
///   open on every keystroke.
/// - **Shown again on its way out, it turns back from where it is** — the exit becomes an arrival
///   taking only the time it had travelled, never a snap to full and never a restarted arrival.
///   A *rebuild* is not a re-show: the host hands the fresh tree this whole value
///   ([`Component::carry_presence`](crate::Component::carry_presence)), so a surface rebuilt while
///   it leaves keeps leaving — the exposé dismisses itself and *then* focuses the pane you chose,
///   and focusing rebuilds it.
///
/// A host also hands this whole value over when it **rebuilds** a surface, so a gesture in flight
/// carries across to the new tree instead of starting again — see
/// [`Component::presence_mut`](crate::Component::presence_mut).
#[derive(Default)]
pub struct Presence {
    /// Whether the surface is up, as this has acted on it.
    open: bool,
    dismissed: bool,
    /// How it arrives and leaves. `None` ⇒ it cuts.
    animation: Option<AnimationModel>,
    /// A declaration received during a gesture takes effect on the next gesture.
    next: Option<AnimationModel>,
    moving: bool,
    /// An explicit cut must override a wrapped surface's default gesture at handover.
    declared: bool,
    /// **An exit is playing and has not been settled yet.**
    ///
    /// Set when [`leave`](Self::leave) starts a gesture that will take frames, cleared by the
    /// [`tick`](Self::tick) that sees it end — which is the moment the surface may finally be taken
    /// down. Without it, "has finished leaving" is indistinguishable from "was never up", and a
    /// widget that never used a presence at all looks like one whose exit just completed.
    exit_pending: bool,
}

impl Presence {
    /// A closed surface with no animation: it will appear and go between two frames.
    pub fn new() -> Self {
        Self::default()
    }

    /// Declare how this surface arrives and leaves, or `None` to cut. Replaces whatever it had.
    pub fn set_animation(&mut self, animation: Option<AnimationModel>) {
        self.declared = true;
        self.next = None;
        self.moving = false;
        self.animation = animation;
    }

    /// Keep a running gesture across reconciliation without replacing the new
    /// declaration. Reversing an unfinished exit still uses that exit's clock.
    pub(crate) fn inherit_gesture(&mut self, old: &mut Self) {
        self.dismissed = old.dismissed && !self.open;
        self.open |= old.open;
        if !self.is_animated() || !old.is_animated() {
            return;
        }
        self.exit_pending = old.exit_pending;
        if old.moving {
            self.next = self.animation.take();
            self.animation = old.animation.take();
            self.moving = true;
        }
    }

    fn begin(&mut self) {
        if let Some(next) = self.next.take() {
            self.animation = Some(next);
        }
        self.moving = self.animation.is_some();
    }

    /// Whether an animation was declared at all.
    pub fn is_animated(&self) -> bool {
        self.animation.is_some()
    }

    /// **Begin arriving** — or, on its way out, turn back from where it is. Already up, nothing
    /// replays.
    pub fn enter(&mut self) {
        self.dismissed = false;
        if self.open {
            return;
        }
        self.open = true;
        let leaving = self.is_leaving();
        if !leaving {
            self.begin();
        }
        // The exit it turns back from is no longer one to settle.
        self.exit_pending = false;
        if let Some(animation) = &mut self.animation {
            if leaving {
                animation.turn_back();
            } else {
                animation.enter();
            }
        }
    }

    /// **Begin leaving.** Returns whether the surface may go **now** — `true` when it declared no
    /// animation, or its exit has already finished; `false` while a gesture is still playing.
    pub(crate) fn dismissed(&self) -> bool {
        self.dismissed && !self.is_leaving()
    }

    pub fn leave(&mut self) -> bool {
        self.dismissed = true;
        if self.open {
            self.open = false;
            self.begin();
            if let Some(animation) = &mut self.animation {
                animation.leave();
            }
        }
        // A gesture that will take frames has to be settled when it ends; one that cuts is already
        // settled by the caller this returned `true` to.
        self.exit_pending = self.is_leaving();
        !self.is_leaving()
    }

    /// **Follow an open flag** — for a surface driven by a signal rather than by a caller (a
    /// composing widget handing its own signal to `.open(..)`). States the truth; the rules above still apply.
    pub fn follow(&mut self, open: bool) {
        match open {
            true => {
                self.enter();
            }
            false => {
                self.leave();
            }
        }
    }

    /// **Adopt a state without playing it** — a surface *born* open, and the other half of carrying
    /// one across a rebuild. Order-independent by construction: it never touches the animation, so
    /// `.default_open(true).animation(..)` and `.animation(..).default_open(true)` are the same surface.
    pub fn assume_open(&mut self, open: bool) {
        self.open = open;
        self.dismissed = false;
    }

    /// **Take over what `from` was doing** — a surface built late adopting what its stand-in was
    /// told before it existed. One that carries an animation (a gesture in flight, carried across
    /// a rebuild) or an explicit cut is taken whole. An unconfigured stand-in transfers only
    /// whether it is up, preserving the surface's default gesture.
    pub(crate) fn adopt(&mut self, from: Presence) {
        if from.declared {
            *self = from;
        } else {
            self.open = from.open;
        }
    }

    /// Is the surface up? (A leaving one is **not** — it is on screen, but dismissed.)
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// **Is an exit still playing?** The whole gesture, not the part that finishes first. Always
    /// `false` for a surface with no animation.
    pub fn is_leaving(&self) -> bool {
        self.animation.as_ref().is_some_and(|a| a.is_leaving())
    }

    /// Advance by `dt` seconds. `true` while the surface is still moving.
    pub fn tick(&mut self, dt: f32) -> bool {
        self.moving = self.animation.as_mut().is_some_and(|a| a.tick(dt));
        self.moving
    }

    /// **Did an exit finish on this tick?** — the one moment a surface that animates out may be
    /// taken down.
    ///
    /// Answers `true` exactly once per exit, and never for a surface that was never up: a widget
    /// with no presence in play has no exit pending, so it is never mistaken for one that has just
    /// finished going away. Call it after [`tick`](Self::tick).
    pub fn take_finished_exit(&mut self) -> bool {
        let finished = self.exit_pending && !self.is_leaving();
        if finished {
            self.exit_pending = false;
        }
        finished
    }

    /// What to draw this frame — [`AnimationFrame::IDENTITY`] unless an animation is playing.
    pub fn frame(&self) -> AnimationFrame {
        self.animation
            .as_ref()
            .map_or(AnimationFrame::IDENTITY, |a| a.frame())
    }
}

impl std::fmt::Debug for Presence {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Presence")
            .field("open", &self.open)
            .field("animated", &self.is_animated())
            .field("leaving", &self.is_leaving())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Animation, Fade};
    use super::*;

    #[test]
    fn a_wrapped_surface_keeps_its_default_unless_the_wrapper_declared_a_cut() {
        let mut surface = Presence::new();
        surface.set_animation(Animation::Fade.build());
        surface.adopt(Presence::new());
        assert!(surface.is_animated());

        let mut wrapper = Presence::new();
        wrapper.set_animation(Animation::None.build());
        wrapper.enter();
        surface.adopt(wrapper);
        assert!(
            surface.leave(),
            "an explicitly unanimated exit is immediate"
        );
    }

    /// **No animation, no ceremony**: it is up, then it is gone, and nothing ever waits for it.
    #[test]
    fn a_surface_with_no_animation_comes_and_goes_at_once() {
        let mut p = Presence::new();
        assert!(!p.is_animated());
        p.enter();
        assert!(p.is_open());
        assert!(p.leave(), "it may go now");
        assert!(!p.is_leaving());
        assert!(!p.tick(crate::testing::FRAME_SECONDS));
        assert_eq!(p.frame(), AnimationFrame::IDENTITY);
    }

    /// With one declared, leaving is a gesture the surface is held for.
    #[test]
    fn an_exit_holds_the_surface_until_it_has_played_out() {
        let mut p = Presence::new();
        p.set_animation(Animation::Fade.build());
        p.enter();
        crate::testing::settle(|| p.tick(0.05));

        assert!(!p.leave(), "not yet — it is playing");
        assert!(p.is_leaving());
        crate::testing::settle(|| p.tick(0.05));
        assert!(!p.is_leaving(), "…and it lets go at the end");
    }

    /// A caller states the truth as often as it likes; only a **change** plays anything.
    #[test]
    fn entering_an_open_surface_replays_nothing() {
        let mut p = Presence::new();
        p.set_animation(Some(AnimationModel::new(
            Fade::new().duration(crate::animation::millis(200)),
        )));
        p.enter();
        p.tick(0.05);
        p.tick(0.05);
        let mid = p.frame().opacity;
        p.enter(); // said again — the exposé's rebuild path
        assert_eq!(
            p.frame().opacity,
            mid,
            "the arrival carries on from where it was"
        );
    }

    /// **Shown again on its way out, it turns back from where it is** — no snap to full, no
    /// restarted arrival, and the exit it left is not reported as finished.
    #[test]
    fn entering_a_leaving_surface_turns_it_back() {
        let mut p = Presence::new();
        p.set_animation(Some(AnimationModel::new(
            Fade::new().duration(crate::animation::millis(200)),
        )));
        p.enter();
        crate::testing::settle(|| p.tick(0.05));

        p.leave();
        p.tick(0.05);
        let mid = p.frame().opacity;
        assert!(mid < 1.0, "on its way out: {mid}");

        p.enter();
        assert!(p.is_open() && !p.is_leaving(), "it is arriving again");
        assert!((p.frame().opacity - mid).abs() < 1e-4, "from where it was");
        assert!(p.tick(0.049), "coming back");
        assert!(!p.tick(0.002), "in the 50 ms it had gone");
        assert!(!p.take_finished_exit(), "no exit finished");
    }

    /// **An exit that animates reports, exactly once, the frame it ends** — the moment a surface
    /// may be taken down.
    ///
    /// `close` leaves a surface `visible` while its exit plays, so something has to end it.
    /// Nothing did: a surface with an exit animation stayed visible forever after its first close,
    /// and the exposé kept being offered letters by `prefix+/` long after it was shut.
    #[test]
    fn an_animated_exit_reports_finishing_once() {
        let mut p = Presence::new();
        p.set_animation(Some(AnimationModel::new(
            Fade::new().duration(crate::animation::millis(200)),
        )));
        p.enter();
        assert!(!p.take_finished_exit(), "nothing has left yet");

        p.leave();
        assert!(p.is_leaving(), "the gesture holds it while it plays");
        assert!(!p.take_finished_exit(), "…and it has not finished");

        p.tick(1.0);
        assert!(p.take_finished_exit(), "the frame the exit ends");
        assert!(
            !p.take_finished_exit(),
            "and only that frame — a surface is taken down once",
        );
    }

    /// **A presence nobody ever used never reports an exit.** "Not open and not leaving" is also
    /// true of a widget that was never up, and reading it that way hid the entire tree on the first
    /// tick — which is why the question is asked of the presence instead of inferred.
    #[test]
    fn a_presence_that_was_never_up_never_finishes_an_exit() {
        let mut p = Presence::new();
        p.tick(1.0);
        assert!(!p.take_finished_exit());

        let mut animated = Presence::new();
        animated.set_animation(Some(AnimationModel::new(
            Fade::new().duration(crate::animation::millis(200)),
        )));
        animated.tick(1.0);
        assert!(!animated.take_finished_exit());
    }

    /// A surface that **cuts** is settled by the caller `leave` returned `true` to, so it must not
    /// also be reported here — that would be two answers to one question.
    #[test]
    fn an_exit_that_cuts_is_not_reported_as_finishing_later() {
        let mut p = Presence::new();
        p.enter();
        assert!(p.leave(), "with nothing to play, it may go now");
        p.tick(1.0);
        assert!(!p.take_finished_exit());
    }
}

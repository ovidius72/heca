//! [`Animated`] and [`Cycling`] — what a widget holds for a moving value and reads where it draws.

use heca_reactive::{ReadSignal, Signal, SignalGet, SignalUpdate};

/// **A value moving to each new value of its source** — what
/// [`Base::animate`](crate::component::Base::animate) gives back. Cheap to copy; read it where the
/// widget draws, and the widget is drawn again on every frame it moves:
///
/// ```ignore
/// let knob = base.animate(move || if on.get() { 1.0 } else { 0.0 }, Transition::new(Speed::Fast));
/// // in paint:
/// let x = track.loc.x + travel * f64::from(knob.get());
/// ```
pub struct Animated<T: 'static> {
    pub(crate) value: ReadSignal<T>,
}

impl<T: 'static> Clone for Animated<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Animated<T> {}

impl<T: Clone + 'static> Animated<T> {
    /// The value now — followed, when read inside an effect or a builder's function.
    pub fn get(&self) -> T {
        self.value.get()
    }
}

/// **A value worked out again when it says it changes** — what
/// [`Base::timer`](crate::component::Base::timer) gives back. Cheap to copy; read it where the
/// widget shows it:
///
/// ```ignore
/// let words = base.timer(move || (ago(at), until_next_change(at)));
/// Label::new(move || words.get())
/// ```
pub struct Timer<T: 'static> {
    pub(crate) value: ReadSignal<T>,
}

impl<T: 'static> Clone for Timer<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Timer<T> {}

impl<T: Clone + 'static> Timer<T> {
    /// The value now — followed, when read inside an effect or a builder's function.
    pub fn get(&self) -> T {
        self.value.get()
    }
}

/// **A value settling toward its source** — what [`Base::glide`](crate::component::Base::glide)
/// gives back. Cheap to copy; read it where the widget draws, and the widget is drawn again on
/// every frame it moves:
///
/// ```ignore
/// let shift = base.glide(target, Glide::new(Speed::Fast));
/// // in paint or on_layout:
/// let at = shift.get();
/// ```
pub struct Gliding<T: 'static> {
    pub(crate) value: ReadSignal<T>,
    pub(crate) snaps: Signal<()>,
}

impl<T: 'static> Clone for Gliding<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Gliding<T> {}

impl<T: Clone + 'static> Gliding<T> {
    /// The value now — followed, when read inside an effect or a builder's function.
    pub fn get(&self) -> T {
        self.value.get()
    }

    /// The value now, **not followed** — for code that acts on it (an event, an action) rather
    /// than code that follows it.
    pub fn get_untracked(&self) -> T {
        heca_reactive::SignalGet::get_untracked(&self.value)
    }

    /// **There now, no glide** — CSS `scrollTo({ behavior: 'instant' })`: the value lands on its
    /// source as it is and asks for no frame. For a move the user drives directly, a wheel notch or
    /// a drag, which has to track the input one to one; the next change of the source glides again.
    pub fn snap(&self) {
        self.snaps.update(|()| ());
    }
}

/// **A value moving between two values on its own** — what
/// [`Base::cycle`](crate::component::Base::cycle) gives back. Cheap to copy; read it where the
/// widget draws. It plays from the moment it is made, unless [`running`](Self::running) says
/// otherwise:
///
/// ```ignore
/// let caret = base
///     .cycle(1.0, 0.0, Cycle::new(blink).easing(Easing::Steps(Steps::None(2))).repeat_forever())
///     .running(focused);
/// caret.restart(); // a keystroke: on again, from the start
/// ```
pub struct Cycling<T: 'static> {
    pub(crate) value: ReadSignal<T>,
    pub(crate) playing: Signal<bool>,
    pub(crate) paused: Signal<bool>,
    pub(crate) restarts: Signal<()>,
    /// Where a followed `running` value lives — one, replaced when `running` is set again.
    pub(crate) running_follower: crate::component::followers::FollowerSlot,
    /// Where a followed `paused` value lives.
    pub(crate) paused_follower: crate::component::followers::FollowerSlot,
}

impl<T: 'static> Clone for Cycling<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Cycling<T> {}

impl<T: Clone + 'static> Cycling<T> {
    /// The value now — followed, when read inside an effect or a builder's function.
    pub fn get(&self) -> T {
        self.value.get()
    }

    /// **Whether it plays** — fixed or followed (CSS `animation-play-state`). Stopped, it rests at
    /// its first value and asks for no frame; playing again, it starts from its first value.
    ///
    /// Set again, it follows only the last value.
    pub fn running(self, playing: impl crate::builders::IntoLive<bool>) -> Self {
        let (playing, target) = (playing.into_live(), self.playing);
        self.running_follower
            .replace(move || playing.show_in_scope(target, heca_reactive::Scope::current()));
        self
    }

    /// **Held where it is while `paused` is true** — CSS `animation-play-state: paused`: a toast's
    /// countdown held still under the pointer, going on from there when the pointer leaves. Unlike
    /// [`running`](Self::running)`(false)`, nothing goes back to the start.
    ///
    /// ```ignore
    /// let left = base.cycle(1.0, 0.0, Cycle::new(lifetime)).paused(hovered);
    /// ```
    pub fn paused(self, paused: impl crate::builders::IntoLive<bool>) -> Self {
        let (paused, target) = (paused.into_live(), self.paused);
        self.paused_follower
            .replace(move || paused.show_in_scope(target, heca_reactive::Scope::current()));
        self
    }

    /// **Start over from its first value**, if it plays — a caret shown again at a keystroke.
    pub fn restart(&self) {
        self.restarts.update(|()| ());
    }
}

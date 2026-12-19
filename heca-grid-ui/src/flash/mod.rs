//! A shared flash request, painted by the framework rather than by individual widgets.

use std::time::{Duration, Instant};

use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

use crate::{Base, PaintCx, Tone, effects::Flash, scene::Glow};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Playback {
    Burst,
    Once,
    Repeat { duration: Option<Duration> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Request {
    started: Instant,
    tone: Tone,
    playback: Playback,
}

/// **The next time a flash needs a frame, and how long that stays worth waking for.**
///
/// Only a paint writes one, because only a paint knows the flash is on screen and what the theme
/// says its timing is. `until` is the end of a whole cycle past `at`: a flash nobody paints any more
/// (its row scrolled away, its pane in another workspace, the sidebar hidden) is not on screen, and a
/// wake that is only ever overdue would wake the host again the moment it went back to sleep.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Booked {
    at: Instant,
    until: Instant,
}

/// A cheap, copyable handle to semantic light pulses on one or more widgets.
/// Bind it with [`FlashExt::flash`](crate::FlashExt::flash), then trigger it from an event,
/// a reactive effect or an existing declared action. The framework owns timing and redraws.
///
/// ```no_run
/// use heca_grid_ui::prelude::*;
/// let flash = FlashHandle::new();
/// let row = Row::new().flash(flash).child(Label::new("Operation"));
/// flash.trigger(Tone::Success);
/// flash.repeat(Tone::Warning); // Until the operation is acknowledged.
/// flash.clear();
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlashHandle {
    request: Signal<Option<Request>>,
    next_frame: Signal<Option<Booked>>,
}

impl FlashHandle {
    /// An idle handle. Binding it never flashes the target by itself.
    pub fn new() -> Self {
        Self {
            request: signal(None),
            next_frame: signal(None),
        }
    }

    /// Start a finite burst using the theme's colour, timing and pulse count.
    /// A later trigger restarts it; a shared handle flashes all its bound widgets.
    pub fn trigger(self, tone: Tone) {
        self.start(tone, Playback::Burst);
    }

    /// One pulse using the theme's colour and duration, independent of its burst count.
    pub fn pulse(self, tone: Tone) {
        self.start(tone, Playback::Once);
    }

    /// Pulse until [`clear`](Self::clear), for example when a background operation
    /// needs attention. Acknowledgement belongs to the operation's existing event handler.
    pub fn repeat(self, tone: Tone) {
        self.start(tone, Playback::Repeat { duration: None });
    }

    /// Repeat soft pulses for at most `duration`, or until explicitly cleared.
    pub fn repeat_for(self, tone: Tone, duration: Duration) {
        self.start(
            tone,
            Playback::Repeat {
                duration: Some(duration),
            },
        );
    }

    /// Change a repeating request's timeout without restarting its pulses or elapsed time.
    pub fn set_repeat_duration(self, duration: Option<Duration>) {
        let Some(mut request) = self.request.get_untracked() else {
            return;
        };
        let next = Playback::Repeat { duration };
        if matches!(request.playback, Playback::Repeat { .. }) && request.playback != next {
            request.playback = next;
            self.request.set(Some(request));
            crate::request_frame();
        }
    }

    fn start(self, tone: Tone, playback: Playback) {
        // **No wake is booked here.** The frame asked for below draws the flash, and the paint of a
        // widget that is on screen books the next one. Booking "now" from here as well left a wake
        // that only a paint could ever clear, so a flash on a widget nothing paints kept the host
        // awake for ever.
        self.request.set(Some(Request {
            started: crate::clock::now(),
            tone,
            playback,
        }));
        crate::request_frame();
    }

    /// Stop the flash on every widget bound to this handle.
    pub fn clear(self) {
        self.request.set(None);
        self.next_frame.set(None);
        crate::request_frame();
    }
}

impl FlashHandle {
    /// Reactive semantic attention, independent of the paint cadence and of whether the theme
    /// draws flashes. An unrepresentably distant deadline cannot expire on this clock.
    pub(crate) fn repeating(self) -> Option<(Tone, Option<Instant>)> {
        let request = self.request.try_get()??;
        match request.playback {
            Playback::Repeat { duration } => Some((
                request.tone,
                duration.and_then(|d| request.started.checked_add(d)),
            )),
            _ => None,
        }
    }
}

/// Use the existing widget deadline walk, including when a custom widget owns `tick`.
pub(crate) fn wake(base: &Base) -> Option<f32> {
    if base.style.layout.hidden || !base.visible.get_untracked() {
        return None;
    }
    let booked = base.flash?.next_frame.get_untracked()?;
    let now = crate::clock::now();
    // Overdue is still a wake — the host draws at once — but only for one cycle: past that, no paint
    // has reached this widget since it asked, so it is not on screen and has nothing to draw.
    (now <= booked.until).then(|| booked.at.saturating_duration_since(now).as_secs_f32())
}

impl Default for FlashHandle {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn attention(base: &Base) -> Option<Tone> {
    let (tone, expires) = base.flash?.repeating()?;
    expires
        .is_none_or(|at| crate::clock::now() < at)
        .then_some(tone)
}

/// **How long a pulse is lit and how long it stays dark**, in seconds, in the window's theme.
struct Cadence {
    lit: f64,
    dark: f64,
}

impl Cadence {
    fn of(style: heca_theme::FlashStyle) -> Self {
        let metrics = crate::layout::metrics();
        Self {
            lit: f64::from(metrics.seconds(style.duration)),
            dark: f64::from(metrics.seconds(style.pause)),
        }
    }

    fn cycle(&self) -> f64 {
        self.lit + self.dark
    }
}

fn amount(request: Request, style: heca_theme::FlashStyle, now: Instant) -> Option<f32> {
    let cadence = Cadence::of(style);
    if !style.enabled
        || cadence.lit <= 0.0
        || !style.border_width_em.is_finite()
        || style.border_width_em <= 0.0
        || style.border_alpha == 0
    {
        return None;
    }
    let elapsed = now.saturating_duration_since(request.started).as_secs_f64();
    if elapsed >= lifetime(request, style) {
        return None;
    }
    let phase = elapsed % cadence.cycle();
    if matches!(request.playback, Playback::Repeat { .. }) {
        return Some(if phase >= cadence.lit {
            0.0
        } else {
            ((1.0 - (std::f64::consts::TAU * phase / cadence.lit).cos()) * 0.5) as f32
        });
    }
    let mut effect = Flash::with_duration(cadence.lit as f32);
    effect.trigger();
    effect.tick(phase as f32);
    Some(effect.amount())
}

fn lifetime(request: Request, style: heca_theme::FlashStyle) -> f64 {
    let cadence = Cadence::of(style);
    match request.playback {
        Playback::Once => cadence.lit,
        Playback::Burst => cadence.cycle() * f64::from(style.pulses.max(1)),
        Playback::Repeat { duration } => {
            duration.map_or(f64::INFINITY, |duration| duration.as_secs_f64())
        }
    }
}

/// Paint the target's configured shape, retaining its parent's clipping for the outer stroke.
/// Real elapsed time also supports custom widgets that override `tick` without forwarding it.
pub(crate) fn paint(base: &Base, cx: &mut PaintCx) {
    let Some(request) = base.flash.and_then(|handle| handle.request.get()) else {
        return;
    };
    let style = cx.theme().colors.flash;
    let now = crate::clock::now();
    // Out of sight it draws nothing and asks for nothing: the frame that brings it back into
    // sight paints it, and it books again from there.
    let Some(strength) = amount(request, style, now).filter(|_| !cx.out_of_sight(base.bounds))
    else {
        if let Some(handle) = base.flash {
            handle.next_frame.set(None);
        }
        return;
    };
    if strength > 0.0 {
        let color = request.tone.resolve(cx.theme());
        let border = color.with_alpha((f32::from(style.border_alpha) * strength).round() as u8);
        let fill = color.with_alpha((f32::from(style.fill_alpha) * strength).round() as u8);
        let glow = (style.glow_radius_em.is_finite()
            && style.glow_radius_em > 0.0
            && style.glow_strength.is_finite()
            && style.glow_strength > 0.0)
            .then_some(Glow {
                color: border,
                radius: base.font * style.glow_radius_em,
                intensity: style.glow_strength * strength,
            });
        // The renderer places strokes outside the shape. Keep the parent's clip,
        // just like the surface itself, rather than cutting the stroke to its own box.
        cx.outlined(
            base.bounds,
            fill,
            border,
            base.font * style.border_width_em,
            base.corner(cx.theme()),
            glow,
        );
    }
    // Schedule through the same deadline path as caret/tooltip updates. Asking
    // for an immediate frame from paint would create a busy redraw loop.
    let cadence = Cadence::of(style);
    let phase = now.saturating_duration_since(request.started).as_secs_f64() % cadence.cycle();
    // **On the shared beat**, not counted from this flash's own start: every flash on screen then
    // steps at the same instants and one frame draws them all (`clock::until_beat`).
    let delay = if phase < cadence.lit {
        let step = Duration::from_secs_f64(1.0 / f64::from(style.frames_per_second.max(1)));
        crate::clock::until_beat(step)
            .as_secs_f64()
            .min(cadence.lit - phase)
    } else {
        cadence.cycle() - phase
    };
    let remaining =
        lifetime(request, style) - now.saturating_duration_since(request.started).as_secs_f64();
    if let Some(handle) = base.flash {
        handle.next_frame.set(
            Duration::try_from_secs_f64(delay.min(remaining).max(0.0))
                .ok()
                .and_then(|delay| {
                    let at = now.checked_add(delay)?;
                    Some(Booked {
                        at,
                        until: at
                            .checked_add(Duration::try_from_secs_f64(cadence.cycle()).ok()?)?,
                    })
                }),
        );
    }
    base.dirty_next_paint();
}

#[cfg(test)]
mod tests;

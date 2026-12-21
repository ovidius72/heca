//! A shared flash request, painted by the framework rather than by individual widgets.

use std::time::{Duration, Instant};

use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

use crate::{Base, PaintCx, Tone, scene::Glow};

use crate::animation::pulse::{self, Playback, Pulse};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Request {
    generation: u64,
    started: Instant,
    tone: Tone,
    playback: Playback,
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
}

impl FlashHandle {
    /// An idle handle. Binding it never flashes the target by itself.
    pub fn new() -> Self {
        Self {
            request: signal(None),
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
        // Two starts can share the same clock instant, even with a clear between them.
        thread_local! {
            static GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        }
        let generation = GENERATION.get().wrapping_add(1);
        GENERATION.set(generation);
        self.request.set(Some(Request {
            generation,
            started: crate::clock::now(),
            tone,
            playback,
        }));
        crate::request_frame();
    }

    /// Stop the flash on every widget bound to this handle.
    pub fn clear(self) {
        self.request.set(None);
        crate::request_frame();
    }
}

impl FlashHandle {
    pub(crate) fn generation(self) -> Option<u64> {
        Some(self.request.try_get_untracked()??.generation)
    }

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

impl Base {
    /// The public field and the builder share one source. Only a painted placement
    /// needs a pulse. A replaced handle must not inherit the previous deadline.
    pub(crate) fn attention_pulse(&self) -> Option<&Pulse> {
        let run = self.attention_run.get()?;
        run.bind(self.flash);
        Some(run)
    }

    pub(crate) fn trigger_press(&mut self) {
        let handle = self.press.unwrap_or_else(|| {
            let handle = self.scoped(FlashHandle::new);
            let run = Box::<Pulse>::default();
            run.bind(Some(handle));
            self.press_run = Some(run);
            self.press = Some(handle);
            handle
        });
        handle.start(Tone::Accent, Playback::Press);
        self.dirty_next_paint();
    }
}

pub(crate) fn press_amount(base: &Base, theme: &heca_theme::Theme) -> f32 {
    if let Some(strength) = base.press_run.as_ref().and_then(|run| run.painting.get()) {
        return strength;
    }
    base.press
        .and_then(|handle| handle.request.get_untracked())
        .and_then(|request| sample(request, theme.flash, theme, crate::clock::now()))
        .map_or(0., |s| s.strength)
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

fn sample(
    request: Request,
    style: heca_theme::FlashStyle,
    theme: &heca_theme::Theme,
    now: Instant,
) -> Option<pulse::Sample> {
    let border = style.enabled
        && style.border_width_em.is_finite()
        && style.border_width_em > 0.
        && style.border_alpha > 0;
    if !matches!(request.playback, Playback::Press) && !border {
        return None;
    }
    pulse::sample(
        request.generation,
        request.playback,
        request.started,
        style,
        theme,
        now,
    )
}

/// Both paint entry points use one sample for the control, its content and the wake.
pub(crate) fn with_press(base: &Base, cx: &mut PaintCx, paint: impl FnOnce(&mut PaintCx)) {
    let (Some(handle), Some(run)) = (base.press, &base.press_run) else {
        return paint(cx);
    };
    // A clipped echo paints no pixels and cannot cancel the visible placement.
    if cx.out_of_sight(base.bounds) {
        return paint(cx);
    }
    let theme = &cx.theme().colors;
    let frame = handle
        .request
        .get_untracked()
        .and_then(|request| sample(request, theme.flash, theme, crate::clock::now()));
    let before = run.painting.replace(Some(run.sample(base, frame)));
    paint(cx);
    run.painting.set(before);
}

pub(crate) fn paint(base: &Base, cx: &mut PaintCx) {
    let Some(handle) = base.flash else {
        return;
    };
    let run = base.attention_run.get_or_init(Box::default);
    run.bind(Some(handle));
    let Some(request) = handle.request.get() else {
        run.sample(base, None);
        return;
    };
    let theme = &cx.theme().colors;
    let style = theme.flash;
    if cx.out_of_sight(base.bounds) {
        run.clipped(base);
        return;
    }
    let frame = sample(request, style, theme, crate::clock::now());
    let strength = run.sample(base, frame);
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
}

#[cfg(test)]
mod tests;

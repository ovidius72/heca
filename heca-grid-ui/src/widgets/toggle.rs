//! [`Toggle`] — a Tron switch: a rounded track with a knob that **slides**
//! left (off) → right (on). It is the first **change widget**: flipping it emits
//! a semantic [`Action::value("toggle-change", …)`](Action::value) carrying the
//! new boolean state to an [`on_change`](Toggle::on_change) handler — the same
//! "app receives only semantic actions" model the catalog prescribes.
//!
//! It is a control like [`Button`](super::Button): its flip is its own click listener (the DOM's
//! activation behaviour of `<input type=checkbox switch>`), so a click, the `activate` keys and a
//! pick letter all flip it through the library, which lights its press flash, dims it while
//! disabled and rings it while the keyboard has it. The knob slides to each new state through the
//! library's [`Transition`](crate::Transition): a flip half-way back takes only the way it undoes.

use crate::action::{Action, SignalData};
use crate::builders::{EventExt, LayoutExt};
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::Length;
use crate::style::SpaceExt as _;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
use std::cell::RefCell;
use std::rc::Rc;

/// What a flip tells: the handler [`on_change`](Toggle::on_change) set, shared with the click
/// listener that flips it, so setting it again replaces it.
type ChangeHandler = Rc<RefCell<Option<Box<dyn Fn(Action)>>>>;

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A sliding on/off switch. Emits `toggle-change` with the new [`bool`] when
/// flipped (pointer press or Space/Enter while focused).
pub struct Toggle {
    base: Base,
    /// On/off state, exposed reactively via [`state`](Toggle::state).
    on: Signal<bool>,
    /// The knob's position, 0.0 (off) → 1.0 (on), moving to each new state.
    knob: crate::Animated<f32>,
    on_change: ChangeHandler,
}

#[heca_grid_ui_macros::props]
impl Toggle {
    /// A new toggle, off by default.
    pub fn new() -> Self {
        let mut base = Base::new()
            .outline(Outline::of(Edge::Theme))
            .radius(heca_theme::RadiusToken::ROUND)
            .press_strength(Some(|theme| theme.colors.widgets.toggle.flash))
            .dims_when_disabled(true);
        let on = signal(false);
        // An even pace: the knob travels at one speed, whichever way and from wherever it is.
        let knob = base.animate_flag(
            on,
            crate::Transition::new(crate::Timing::theme(|theme| {
                theme.widgets.toggle.anim_duration
            }))
            .easing(crate::Easing::Linear),
        );
        let on_change: ChangeHandler = Rc::default();
        let told = Rc::clone(&on_change);
        let widget = Self {
            base,
            on,
            knob,
            on_change,
        };
        // Read from the theme at every layout, at the toggle's own size, so a reloaded theme and
        // a new size re-measure it.
        widget
            .on_click(move |_| flip(on, &told))
            .width(Length::theme(crate::measure!(widgets.toggle.track_width)))
            .height(Length::theme(crate::measure!(widgets.toggle.track_height)))
    }

    /// **Whether it is on** — fixed, or the caller's own state: a `Signal<bool>` is kept equal both
    /// ways, so setting it flips the toggle and a click writes it (a controlled input). Before the
    /// toggle is first laid out the knob starts where the state is; after, it slides there.
    ///
    /// ```ignore
    /// Toggle::new().on(settings.wrap)          // the caller's signal, both ways
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn on(self, on: impl crate::builders::IntoLive<bool>) -> Self {
        on.into_live().bind(&self.on, &self.base);
        self
    }

    /// Set the change handler. Receives `Action::value("toggle-change",
    /// SignalData::Bool(new_state))` each time the toggle flips.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(self, f: impl Fn(Action) + 'static) -> Self {
        *self.on_change.borrow_mut() = Some(Box::new(f));
        self
    }

    /// The on/off state signal — bind UI to it reactively.
    pub fn state(&self) -> Signal<bool> {
        self.on
    }

    /// Current on/off state (untracked read).
    pub fn is_on(&self) -> bool {
        self.on.get_untracked()
    }
}

/// **Its activation behaviour**: flip the state (the knob follows it) and tell the handler.
fn flip(on: Signal<bool>, on_change: &ChangeHandler) {
    let new = !on.get_untracked();
    on.set(new);
    if let Some(f) = on_change.borrow().as_ref() {
        f(Action::value("toggle-change", SignalData::Bool(new)));
    }
}

impl Component for Toggle {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn is_control(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let disabled = self.base.disabled.get_untracked();
        let (surface, accent, glow_c, muted, foreground, ia) = {
            let t = cx.theme();
            (
                t.colors.surface,
                cx.accent(),
                t.colors.glow,
                t.colors.muted,
                t.colors.foreground,
                t.colors.interaction,
            )
        };
        let p = self.knob.get().clamp(0.0, 1.0);
        let track = self.base.bounds;

        // Track: dark (off) → translucent accent wash (on). The border firms
        // muted → solid accent (active border stays 100% opaque, unlike the
        // fill); a glow rises as it turns on.
        let rest_border = ia.control_rest_border as f32;
        let border_a = rest_border + (255.0 - rest_border) * p;
        let border = cx.edge(
            &self.base,
            Edge::Theme,
            muted.lerp(accent, p).with_alpha(border_a.round() as u8),
        );
        // Rest → on: the theme rest glow (`PaintCx::rest_glow`) carries a faint halo
        // while off, blending into the stronger on-glow as `p` rises — so `glow_size`
        // visibly scales the control at rest too.
        let rest_i = cx
            .rest_glow(metrics().toggle.glow_radius.resolve(self.base.font) * metrics().toggle.glow)
            .map_or(0.0, |g| g.intensity);
        let track_i = (metrics().toggle.glow_intensity * p).max(rest_i);
        let track_glow = (!disabled && track_i > 0.0).then_some(Glow {
            color: glow_c,
            radius: (metrics().toggle.glow_radius.resolve(self.base.font) * metrics().toggle.glow),
            intensity: track_i,
        });
        let radius = self.base.corner(cx.theme());
        let fill = surface.lerp(accent.with_alpha(ia.toggle_on_fill), p);
        cx.rect(track, fill, border, radius, track_glow);

        // Knob: muted gray (off) → light (on) so it reads against the accent
        // fill; slides across the track and glows on. Derived from the *actual*
        // (size-scaled) track rect so it tracks the size variant.
        let knob_pad = f64::from(
            self.base
                .resolve(crate::style::Space::Theme(crate::measure!(
                    widgets.toggle.knob_padding
                ))),
        );
        let knob_d = track.size.h - 2.0 * knob_pad;
        let travel = track.size.w - 2.0 * knob_pad - knob_d;
        let knob = Rectangle::new(
            Point::new(
                track.loc.x + knob_pad + travel * p as f64,
                track.loc.y + knob_pad,
            ),
            Size::new(knob_d, knob_d),
        );
        let knob_glow = (!disabled && p > 0.0).then_some(Glow {
            color: glow_c,
            radius: (metrics().toggle.glow_radius.resolve(self.base.font) * metrics().toggle.glow)
                * metrics().toggle.knob_glow,
            intensity: metrics().toggle.glow_intensity * metrics().toggle.knob_glow_intensity * p,
        });
        cx.rect(
            knob,
            muted.lerp(foreground, p),
            None,
            self.base.corner_at(cx.theme(), knob.size),
            knob_glow,
        );
    }
}

impl Default for Toggle {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutExt for Toggle {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FrameWalk as _;
    use crate::layout::LayoutEngine;

    /// How far two positions may differ and still be the same frame's.
    const SAME: f32 = 1e-3;

    fn laid_out(toggle: Toggle) -> Toggle {
        let mut toggle = toggle;
        LayoutEngine::new().compute(&mut toggle, Size::new(200.0, 100.0));
        toggle.tick(0.0);
        toggle
    }

    /// The theme's time for the knob's whole travel, in seconds.
    fn full_travel() -> f32 {
        let metrics = metrics();
        metrics.seconds(metrics.toggle.anim_duration)
    }

    /// **Set on before it is shown, the knob starts there** — nothing slides.
    #[test]
    fn set_on_it_starts_on() {
        let mut toggle = laid_out(Toggle::new().on(true));
        assert!((toggle.knob.get() - 1.0).abs() < SAME);
        assert!(!toggle.tick(full_travel() / 2.0), "nothing moves");
    }

    /// **A flip slides the knob at an even pace; a flip back half-way takes half the time.**
    #[test]
    fn a_flip_back_takes_the_way_it_undoes() {
        let full = full_travel();
        let mut toggle = laid_out(Toggle::new());
        crate::component::click(&mut toggle, &[]);
        assert!(toggle.tick(full / 4.0));
        assert!(
            (toggle.knob.get() - 0.25).abs() < SAME,
            "even pace: {}",
            toggle.knob.get()
        );
        assert!(toggle.tick(full / 4.0));
        assert!(
            (toggle.knob.get() - 0.5).abs() < SAME,
            "{}",
            toggle.knob.get()
        );
        crate::component::click(&mut toggle, &[]);
        assert!(toggle.tick(full / 4.0));
        assert!(
            (toggle.knob.get() - 0.25).abs() < SAME,
            "{}",
            toggle.knob.get()
        );
        toggle.tick(full / 4.0 + SAME);
        assert!(
            toggle.knob.get().abs() < SAME,
            "back at off after half the time"
        );
    }

    /// **The caller's state drives it, and a click writes the caller's state** — one value, both
    /// ways, for as long as the widget lives.
    #[test]
    fn the_callers_state_goes_both_ways() {
        use heca_reactive::{SignalGet as _, SignalUpdate as _};
        let state = heca_reactive::signal(false);
        let mut widget = laid_out(Toggle::new().on(state));
        state.set(true);
        assert!(widget.on.get_untracked(), "the caller's signal sets it");
        crate::component::click(&mut widget, &[]);
        assert!(!state.get_untracked(), "a click writes the caller's signal");
    }

    /// **The `activate` keys flip it through the library, as a click does** — and the library
    /// lights its press, which the toggle no longer draws itself.
    #[test]
    fn activating_it_flips_it_and_lights_its_press() {
        let mut toggle = laid_out(Toggle::new());
        toggle.base.focus(true);
        crate::dispatch(
            &mut toggle,
            &crate::event::Event::Widget(crate::event::WidgetIntent::Activate),
        );
        assert!(toggle.is_on(), "flipped");
        assert!(toggle.base.press_amount() > 0.0, "its press is lit");
    }

    /// **A disabled toggle is not flipped — by a click, by the `activate` keys or by its pick
    /// letter.** It has no handler of its own to check: the library never uses a disabled control.
    #[test]
    fn a_disabled_toggle_does_not_flip() {
        use heca_reactive::SignalUpdate as _;
        let mut toggle = laid_out(Toggle::new());
        toggle.base.disabled.set(true);
        crate::component::click(&mut toggle, &[]);
        assert!(!toggle.is_on(), "a click does not flip it");
        toggle.base.focus(true);
        crate::dispatch(
            &mut toggle,
            &crate::event::Event::Widget(crate::event::WidgetIntent::Activate),
        );
        assert!(!toggle.is_on(), "the activate keys do not flip it");
        for (letter, _) in crate::hint::collect_hints(&toggle) {
            crate::hint::fire_hint(&mut toggle, &letter);
        }
        assert!(!toggle.is_on(), "its pick letter does not flip it");
        assert_eq!(
            toggle.base.press_amount(),
            0.0,
            "and nothing lights its press"
        );
    }

    /// **Picked by its letter, it flips** — the same use as a click.
    #[test]
    fn picking_it_by_letter_flips_it() {
        let mut toggle = laid_out(Toggle::new());
        let hints = crate::hint::collect_hints(&toggle);
        assert_eq!(hints.len(), 1, "it has a letter");
        assert!(crate::hint::fire_hint(&mut toggle, &hints[0].0));
        assert!(toggle.is_on());
    }

    /// **Its corner is the theme's round corner, read when it is drawn** — a new share re-rounds
    /// the track and the knob in it, with nothing rebuilt.
    #[test]
    fn a_new_round_share_re_rounds_it() {
        let toggle = laid_out(Toggle::new());
        let track = |theme: &crate::theme::Theme| {
            let mut scene = crate::scene::Scene::new();
            crate::component::paint_widget(&toggle, &mut PaintCx::new(&mut scene, theme));
            scene
                .iter()
                .find_map(|command| match command {
                    crate::scene::DrawCommand::Rect(r) if r.rect == toggle.base.bounds => {
                        Some(r.radius)
                    }
                    _ => None,
                })
                .expect("the track is drawn on its box")
        };
        let mut theme = crate::theme::Theme::default();
        theme.colors.border_radius = heca_theme::RadiusToken::Px(2.0);
        let before = track(&theme);
        theme.colors.round_radius_share /= 2.0;
        assert_ne!(track(&theme), before, "the new share is read at paint");
        assert_eq!(track(&theme), toggle.base.corner(&theme));
    }
}

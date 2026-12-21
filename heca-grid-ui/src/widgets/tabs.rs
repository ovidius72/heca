//! [`Tabs`] — a horizontal segmented selector with an **animated underline** that slides to the
//! active tab. Which tab is chosen is the chosen tab's `value` — a `String`, never a position —
//! controlled or uncontrolled, as in React: [`value`](Tabs::value) takes the caller's value,
//! [`default_value`](Tabs::default_value) where it starts on its own, and
//! [`on_change`](Tabs::on_change) hears the user's picks.
//!
//! # Composed, not hand-drawn
//! The segments are **[`Choice`] children**, given with `.child(..)` as any children are (also a
//! list that changes) — the same option primitive [`Select`](super::Select) holds as its dropdown
//! rows — so a tab can be anything: a word, an icon + a label, a label with
//! a count [`Badge`](super::Badge). `Tabs` owns only the strip's own chrome: the sliding underline
//! and the focus ring. Each tab draws itself and tints its own content.
//!
//! The underline slides between the **selected child's real bounds**. It follows whatever the tab
//! actually is — no monospace metrics, no segment arithmetic — so it is correct for a tab that
//! holds an icon or a badge, which a char-count could never have measured.
//!
//! **Keyboard nav is host-configured, not hardcoded** (`widget-keys-config`): as a **horizontal**
//! selector it moves selection on the semantic [`Event::Widget`] intents `ItemPrevious`/`ItemNext`
//! (left/right). The host resolves the configurable `item_previous`/`item_next` keys into it
//! (defaults ←/`Ctrl+h` → previous, →/`Ctrl+l` → next). Reuses
//! [`BaseFields::disabled`](crate::component::Base) and the focus-visible ring; the strip is **one
//! Tab stop** ([`BaseFields::focus_barrier`](crate::component::Base)), and the underline animates
//! via [`FrameWalk::tick`](crate::FrameWalk::tick). A tab hears its own click and the library gives
//! it its hover, so the strip never asks which tab is under the pointer. The strip finds its tabs
//! by their type at each layout ([`options`](super::options)).

use crate::builders::{LayoutExt, Parent};
use crate::component::{Base, Component, Event, Handled, PaintCx, WidgetIntent};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Align, Space};
use crate::widgets::choice::Choice;
use crate::widgets::options::{OptionGroup, OptionLook, Options};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate};
use std::rc::Rc;

/// The underline's thickness — the theme's, at the strip's own size.
const UNDERLINE_HEIGHT: heca_theme::BorderToken =
    heca_theme::Token::Theme(crate::measure!(widgets.tabs.underline_height));

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A segmented tab selector over [`Choice`] tabs.
///
/// ```ignore
/// // Sugar — plain text tabs (each becomes a `Choice::labeled(text, text)`).
/// Tabs::from(["FILES", "SEARCH"]).default_value("SEARCH").on_change(|tab| println!("{tab}"))
///
/// // Composed — a tab is a value plus any content.
/// Tabs::new()
///     .child(Choice::new("files").child(Icon::new(Glyph::Folder)).child(Label::new("FILES")))
///     .child(Choice::new("issues").child(Label::new("ISSUES")).child(Badge::new("3")))
/// ```
pub struct Tabs {
    base: Base,
    /// Which tab is chosen, and the tabs it is one of.
    options: Options,
    group: Rc<OptionGroup>,
    /// **Where the underline belongs**: the selected tab's x (relative to the strip's origin, so it
    /// survives a scroll) and width, as the last layout placed the tabs. `None` before the first.
    target: Signal<Option<(f64, f64)>>,
    /// The underline as drawn — the library's transition toward `target`: it slides between tabs,
    /// and appears in place the first time (from `None` it jumps).
    underline: crate::animation::Animated<Option<(f64, f64)>>,
}

#[heca_grid_ui_macros::props]
impl Tabs {
    /// An empty tab strip — give it tabs with [`child`](Parent::child).
    pub fn new() -> Self {
        let mut base = Base::new()
            .radius(heca_theme::RadiusToken::CONTROL)
            .dims_when_disabled(true)
            .tab_stop(true);
        // One control = one Tab stop: focus never descends into the tabs.
        base.focus_barrier = true;
        let options = Options::new(&base);
        let group = Self::group(&options, base.disabled);
        // The tab shown chosen moves the underline, whoever moved it — a click, a key, the caller.
        let shown = options.clone();
        base.on_change::<Self, Option<String>>(move || shown.shown(), |tabs, _| tabs.place());
        let target = heca_reactive::signal(None);
        let underline = base.animate(
            target,
            crate::animation::Transition::new(heca_theme::Timing::theme(|theme| {
                theme.widgets.tabs.anim_duration
            })),
        );
        use heca_theme::{Calc, Term};
        Self {
            base,
            options,
            group,
            target,
            underline,
        }
        // Hug the tabs instead of stretching to fill a column parent (the width is `Auto`, and the
        // default cross-axis alignment is `Stretch`).
        .align_self(Align::Start)
        .gap(Space::theme(crate::measure!(widgets.tabs.tab_gap)))
        // **The underline band is the strip's own bottom padding**: the strip measures to "the
        // tallest tab + the band", the tabs fill the rest, and the underline sits under them.
        .padding_bottom(Space::Calc(Calc::add(
            Term::Theme(crate::measure!(widgets.tabs.underline_height)),
            Term::Theme(crate::measure!(widgets.tabs.underline_gap)),
        )))
    }

    /// New tabs from plain-text `labels`.
    ///
    /// Sugar: each string becomes a [`Choice::labeled`] child whose **value is the text itself** —
    /// exactly the children a caller would give with [`child`](Parent::child).
    pub fn from(labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::new().child(
            labels
                .into_iter()
                .map(|label| {
                    let text: String = label.into();
                    Choice::labeled(text.clone(), text)
                })
                .collect::<Vec<_>>(),
        )
    }

    /// **The font size** — a text step (`TextSize::Sm`), a theme measure, or pixels; see
    /// [`StyleExt::font_size`](crate::builders::StyleExt::font_size).
    #[heca_grid_ui_macros::prop]
    pub fn font_size(mut self, size: impl Into<crate::style::TextToken>) -> Self {
        crate::builders::set_font_size(&mut self, size);
        self
    }

    /// **Which tab is shown — the caller's value** (React's controlled `value`): the chosen tab's
    /// `value`. A `Signal<String>` is shared both ways: a click on a tab writes it. A fixed or
    /// derived value is shown as it is: a click only tells [`on_change`](Self::on_change). A value
    /// naming no tab shows the first.
    ///
    /// ```ignore
    /// let shown = signal(String::from("FILES"));
    /// Tabs::from(["FILES", "SEARCH"]).value(shown)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn value(self, value: impl crate::builders::IntoLive<String>) -> Self {
        self.options.control(value, &self.base);
        self
    }

    /// **Where it starts, then its own** (React's `defaultValue`): the strip keeps its tab from
    /// here, and [`on_change`](Self::on_change) hears each click. Unset, the first tab.
    #[heca_grid_ui_macros::prop]
    pub fn default_value(self, value: impl Into<String>) -> Self {
        self.options.start_at(value.into(), &self.base);
        self
    }

    /// **What to do when the user picks a tab**, with its `value`. Not told when the caller moves
    /// the value.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(self, f: impl Fn(String) + 'static) -> Self {
        self.options.on_change(f);
        self
    }

    /// **How a tab belongs to the strip**: shown chosen from the strip's value, and its own click
    /// picks it — unless the strip is disabled.
    fn group(options: &Options, disabled: Signal<bool>) -> Rc<OptionGroup> {
        let (shown, picks) = (options.clone(), options.clone());
        Rc::new(OptionGroup {
            owner: options.owner(),
            chosen: Rc::new(move |value| shown.shown().as_deref() == Some(value)),
            cursor: None,
            pick: Some(Rc::new(move |node| {
                if !disabled.get_untracked() {
                    picks.pick_node(node);
                }
            })),
            look: OptionLook::Own,
        })
    }

    fn refresh_options(&mut self) {
        self.options
            .refresh(&mut self.base, &self.group, &mut |_, _| {});
    }

    /// **Find the tabs, and say where the underline belongs** — under the chosen tab, read
    /// straight off its **bounds** (relative to the strip, so it survives a scroll), so the
    /// indicator matches whatever the tab is. After a layout, and when the choice moves; the
    /// underline slides there on its own.
    fn place(&mut self) {
        let strip = self.base.bounds;
        let mut target = None;
        self.options
            .gather(&mut self.base, &self.group, &mut |tab, chosen| {
                let b = tab.base().bounds;
                if chosen && b.size.w > 0.0 {
                    target = Some((b.loc.x - strip.loc.x, b.size.w));
                }
            });
        if self.target.get_untracked() != target {
            self.target.set(target);
        }
    }
}

impl Default for Tabs {
    fn default() -> Self {
        Self::new()
    }
}

/// The tabs are children: `.child(..)` gives them, as any children are.
impl Parent for Tabs {}

impl Component for Tabs {
    crate::builders::retain_value!(options);

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// The tabs have just been (re)laid out: the underline belongs under the selected one, where
    /// it now is.
    fn on_layout(&mut self) {
        self.place();
    }

    /// The tabs paint themselves: their pill, their hover tint, and their content in the state
    /// color the `Choice` publishes (accent when selected). The strip adds its own chrome over
    /// them.
    fn paint_over(&self, cx: &mut PaintCx) {
        let disabled = self.base.disabled.get_untracked();
        let (accent, glow_c) = {
            let t = cx.theme();
            (cx.accent(), t.colors.glow)
        };
        let b = self.base.bounds;

        // Animated underline under the active tab — sized and placed from that tab's real bounds.
        if let Some((x, w)) = self.underline.get() {
            let underline = Rectangle::new(
                Point::new(
                    b.loc.x + x,
                    b.loc.y + b.size.h - f64::from(self.base.resolve(UNDERLINE_HEIGHT)),
                ),
                Size::new(w, f64::from(self.base.resolve(UNDERLINE_HEIGHT))),
            );
            let glow = (!disabled).then_some(Glow {
                color: glow_c,
                radius: (metrics().tabs.glow_radius.resolve(self.base.font) * metrics().tabs.glow),
                intensity: metrics().tabs.glow_intensity,
            });
            cx.rect(underline, accent, None, 0.0, glow);
        }
    }

    /// The strip is **one Tab stop**: the keyboard's moves arrive here. A click is each tab's own,
    /// and so is its hover.
    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        if self.base.disabled.get_untracked() {
            return Handled::No;
        }
        let step = match ev {
            // A click can land on a departing tab while it still draws. A hint also runs
            // the target's click after capture. Both use the same current set as navigation.
            Event::Click(_) | Event::Hint(_) => {
                self.refresh_options();
                return Handled::No;
            }
            // Host-resolved navigation: a **horizontal** selector, so it moves on the
            // `ItemPrevious`/`ItemNext` intents (left/right — ←/→, `Ctrl+h`/`Ctrl+l`), not the
            // vertical `Menu*`. No literal keys live here; the host maps `[keys.widgets]` to this.
            Event::Widget(WidgetIntent::ItemPrevious) => -1,
            Event::Widget(WidgetIntent::ItemNext) => 1,
            _ => return Handled::No,
        };
        self.refresh_options();
        if !self.options.is_pending() {
            self.options.step(step);
        }
        Handled::Yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FrameWalk as _;

    #[test]
    fn next_skips_repeated_labels() {
        let mut tabs = Tabs::from(["A", "A", "B"]);
        crate::LayoutEngine::new().compute(&mut tabs, crate::Size::new(400., 100.));
        tabs.options.step(1);
        assert_eq!(tabs.options.shown().as_deref(), Some("B"));
    }

    /// Which tab shows as the chosen one, by each tab's own chosen state.
    fn shown(tabs: &mut Tabs) -> Vec<bool> {
        tabs.base
            .children
            .iter_mut()
            .filter_map(|tab| tab.as_mut().as_any_mut().downcast_mut::<Choice>())
            .map(|choice| choice.state().get_untracked())
            .collect()
    }

    /// **A value the caller moves is shown**, given to the strip once or again: the strip follows
    /// whatever value it holds now, with one follower, not one per hand-over.
    #[test]
    fn the_tab_the_caller_moves_to_is_shown() {
        let first = heca_reactive::signal(String::from("A"));
        let second = heca_reactive::signal(String::from("A"));
        let mut tabs = Tabs::from(["A", "B", "C"]).value(first).value(second);
        crate::LayoutEngine::new().compute(&mut tabs, crate::Size::new(400.0, 100.0));
        second.set("C".into());
        let _ = tabs.tick(crate::testing::FRAME_SECONDS);
        assert_eq!(shown(&mut tabs), [false, false, true]);
    }
}

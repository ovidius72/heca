//! [`Tabs`] — a horizontal segmented selector with an **animated underline** that slides to the
//! active tab. A change widget: selecting a tab emits
//! `Action::value("tab-change", SignalData::Usize(index))`.
//!
//! # Composed, not hand-drawn
//! The segments are **[`Choice`] children** — the same option primitive [`Select`](super::Select)
//! mounts as its dropdown rows — so a tab can be anything: a word, an icon + a label, a label with a
//! count [`Badge`](super::Badge). `Tabs` owns only the strip's own chrome: the sliding underline and
//! the focus ring. Each tab draws itself and tints its own content.
//!
//! The underline slides between the **selected child's real bounds**. It follows whatever the tab
//! actually is — no monospace metrics, no segment arithmetic — so it is correct for a tab that
//! holds an icon or a badge, which a char-count could never have measured.
//!
//! **Keyboard nav is host-configured, not hardcoded** (`widget-keys-config`): as a **horizontal**
//! selector it moves selection on the semantic [`Event::Widget`] intents `ItemPrevious`/`ItemNext`
//! (left/right). The host resolves the configurable `item_previous`/`item_next` keys into it
//! (defaults ←/`Ctrl+h` → previous, →/`Ctrl+l` → next). Reuses
//! [`Base::disabled`](crate::component::Base) and the focus-visible ring; the strip is **one Tab
//! stop** ([`Base::focus_barrier`](crate::component::Base)), and the underline animates via
//! [`FrameWalk::tick`](crate::FrameWalk::tick). A tab hears its own click and the library gives it
//! its hover, so the strip never asks which tab is under the pointer.

use crate::action::{Action, SignalData};
use crate::builders::{EventExt, LayoutExt};
use crate::component::{Base, Component, Event, Handled, PaintCx, WidgetIntent};
use crate::layout::metrics;
use crate::reactive::{Signal, SignalGet, SignalUpdate, signal};
use crate::scene::Glow;
use crate::style::SpaceExt as _;
use crate::style::{Align, Length};
use crate::widgets::choice::Choice;
use heca_core::layout::{Point, Rectangle, Size};
use std::cell::RefCell;
use std::rc::Rc;

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// A segmented tab selector over [`Choice`] tabs.
///
/// ```ignore
/// // Sugar — plain text tabs (each becomes a `Choice::labeled(text, text)`).
/// Tabs::new(["FILES", "SEARCH"]).selected(1).on_change(|a| { /* … */ })
///
/// // Composed — a tab is a value plus any content.
/// Tabs::empty()
///     .tab(Choice::new("files").child(Icon::new(Glyph::Folder)).child(Label::new("FILES")))
///     .tab(Choice::new("issues").child(Label::new("ISSUES")).child(Badge::new("3")))
/// ```
pub struct Tabs {
    base: Base,
    /// Which tab is selected, shared with every tab's own click handler.
    selection: Selection,
    /// Animated underline (x + width, relative to the strip's origin so it survives a scroll).
    /// `None` until the first layout has given the tabs their bounds — then it snaps to the
    /// selected one instead of sliding in from nowhere.
    underline: Option<(f64, f64)>,
}

/// What [`Tabs::on_change`] keeps.
type ChangeHandler = Box<dyn Fn(Action)>;

/// **The selection, shared by the strip and each tab's own click.** A tab hears its own click —
/// the event's target is the tab, exactly as a DOM tab button's is — and selects itself through
/// this; the strip never asks which tab is under the pointer.
///
/// Shared rather than owned by the strip because the change handler can be set after the tabs are
/// added (`Tabs::new([..]).on_change(..)`), and each tab's handler must see it.
#[derive(Clone)]
struct Selection {
    selected: Signal<usize>,
    /// Selected-state signal of each tab, captured when the [`Choice`] is added (afterwards the
    /// tabs are `crate::WidgetModel` and their type — with this signal — is out of reach). Keeping
    /// them is what lets the strip flip the selection **in place**, with no rebuild.
    tabs: Rc<RefCell<Vec<Signal<bool>>>>,
    on_change: Rc<RefCell<Option<ChangeHandler>>>,
}

impl Selection {
    fn new() -> Self {
        Self {
            selected: signal(0),
            tabs: Rc::default(),
            on_change: Rc::default(),
        }
    }

    fn count(&self) -> usize {
        self.tabs.borrow().len()
    }

    /// Push the selection down into the tabs: exactly one carries the selected state, and it tints
    /// its own content (accent) through the [`Choice`]. Idempotent — it writes only on a real
    /// change, so every path that could have moved the selection can just call it.
    fn sync(&self) {
        let selected = self.selected.get_untracked();
        for (i, state) in self.tabs.borrow().iter().enumerate() {
            let want = i == selected;
            if state.get_untracked() != want {
                state.set(want);
            }
        }
    }

    fn select(&self, i: usize) {
        if i == self.selected.get_untracked() || i >= self.count() {
            return;
        }
        self.selected.set(i);
        self.sync();
        if let Some(f) = self.on_change.borrow().as_ref() {
            // syntax-ok: kept until the widgets take their value from the caller
            f(Action::value("tab-change", SignalData::Usize(i)));
        }
    }
}

#[heca_grid_ui_macros::props]
impl Tabs {
    /// An empty tab strip — add tabs with [`tab`](Tabs::tab).
    pub fn empty() -> Self {
        let mut base = Base::new();
        base.focusable = true; // keyboard-focusable when enabled (Component::focusable)
        // One control = one Tab stop: focus never descends into the tabs.
        base.focus_barrier = true;
        base.style.layout.gap = crate::style::Space::theme("widgets.tabs.tab_gap");
        // Hug the tabs instead of stretching to fill a column parent (the width is `Auto`, and the
        // default cross-axis alignment is `Stretch`).
        base.style.layout.align_self = Some(Align::Start);
        let mut tabs = Self {
            base,
            selection: Selection::new(),
            underline: None,
        };
        tabs.remeasure();
        tabs
    }

    /// New tabs from plain-text `labels`; the first is selected.
    ///
    /// Sugar: each string becomes a [`Choice::labeled`] child whose **value is the text itself**. It
    /// builds exactly the tree [`tab`](Tabs::tab) would — there is one tab model, not a "simple
    /// mode".
    pub fn new(labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let mut tabs = Self::empty();
        for label in labels {
            let text: String = label.into();
            tabs = tabs.tab(Choice::labeled(text.clone(), text));
        }
        tabs
    }

    /// Append a composed tab.
    ///
    /// Typed to [`Choice`] on purpose — the strip keeps the tab's selected
    /// [signal](Choice::state) so it can drive it in place, and a `crate::WidgetModel` would have
    /// thrown it away. It is also the contract: the segments of a tab strip **are** options.
    ///
    /// The tab selects **itself** on its own click; its hover is the library's, as every widget's.
    #[heca_grid_ui_macros::host_only("a composed value, not a scalar — built from `children`")]
    pub fn tab(mut self, choice: Choice) -> Self {
        let index = self.selection.count();
        self.selection.tabs.borrow_mut().push(choice.state());
        let selection = self.selection.clone();
        let disabled = self.base.disabled;
        let choice = choice.on_click(move |_| {
            if !disabled.get_untracked() {
                selection.select(index);
            }
        });
        self.base.children.push(crate::WidgetModel::new(choice));
        self.selection.sync();
        self
    }

    /// **The font size** — a text step (`TextSize::Sm`), a theme measure, or pixels; see
    /// [`StyleExt::font_size`](crate::builders::StyleExt::font_size).
    #[heca_grid_ui_macros::prop]
    pub fn font_size(mut self, size: impl Into<crate::style::TextToken>) -> Self {
        crate::builders::set_font_size(&mut self, size);
        self.remeasure();
        self
    }

    /// Select an initial tab (clamped to the tab count). Call it **after** the tabs.
    #[heca_grid_ui_macros::prop]
    pub fn selected(self, index: usize) -> Self {
        let i = index.min(self.count().saturating_sub(1));
        self.selection.selected.set(i);
        self.selection.sync();
        self
    }

    /// Set the change handler. Receives `Action::value("tab-change",
    /// SignalData::Usize(index))` when the active tab changes.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(self, f: impl Fn(Action) + 'static) -> Self {
        *self.selection.on_change.borrow_mut() = Some(Box::new(f));
        self
    }

    /// The selected-index signal — bind UI to it reactively.
    pub fn state(&self) -> Signal<usize> {
        self.selection.selected
    }

    /// The currently selected index (untracked read).
    pub fn index(&self) -> usize {
        self.selection.selected.get_untracked()
    }

    /// The selected tab's text — its [accessible name](Component::text_summary), computed from the
    /// tab's content. Empty when the tab has no text (an icon-only tab).
    pub fn selected_label(&self) -> String {
        self.base
            .children
            .get(self.selection.selected.get_untracked())
            .and_then(|c| c.text_summary())
            .unwrap_or_default()
    }

    /// Number of tabs.
    fn count(&self) -> usize {
        self.base.children.len()
    }

    /// The underline's target for the selected tab: `(x relative to the strip, width)` — read
    /// straight off that tab's **bounds**, so the indicator matches whatever the tab is.
    fn underline_target(&self) -> Option<(f64, f64)> {
        let tab = self
            .base
            .children
            .get(self.selection.selected.get_untracked())?;
        let b = tab.base().bounds;
        (b.size.w > 0.0).then_some((b.loc.x - self.base.bounds.loc.x, b.size.w))
    }
}

impl Component for Tabs {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// The strip **hugs its tabs** in both axes: the engine measures them (each [`Choice`] hugs its
    /// own content, icons and badges included), so there is no width to compute here and no
    /// char-count estimate to get wrong.
    ///
    /// The underline band is reserved as the strip's own **bottom padding**: the strip measures to
    /// "the tallest tab + the band", the tabs fill the rest, and the underline sits under them.
    fn remeasure(&mut self) {
        self.base.style.layout.width = Length::Auto;
        self.base.style.layout.height = Length::Auto;
        self.base.style.layout.gap = self.base.sized(&metrics().tabs.tab_gap).into();
        let band = self.base.sized(&metrics().tabs.underline_height)
            + self.base.sized(&metrics().tabs.underline_gap);
        self.base.style.layout.padding_bottom = Some(band.into());
    }

    /// The tabs have just been (re)laid out — snap the underline to the selected one if it has never
    /// been placed (a first frame should not animate in from the origin).
    fn on_layout(&mut self) {
        if self.underline.is_none() {
            self.underline = self.underline_target();
        }
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let disabled = self.base.disabled.get_untracked();
        let (accent, glow_c) = {
            let t = cx.theme();
            (cx.accent(), t.colors.glow)
        };
        let b = self.base.bounds;

        // The tabs paint themselves: their pill, their hover tint, and their content in the state
        // color the `Choice` publishes (accent when selected). The strip adds only its own chrome.
        for tab in &self.base.children {
            crate::component::paint_child(tab.as_ref(), cx);
        }

        // Animated underline under the active tab — sized and placed from that tab's real bounds.
        if let Some((x, w)) = self.underline {
            let underline = Rectangle::new(
                Point::new(
                    b.loc.x + x,
                    b.loc.y + b.size.h
                        - f64::from(self.base.sized(&metrics().tabs.underline_height)),
                ),
                Size::new(
                    w,
                    f64::from(self.base.sized(&metrics().tabs.underline_height)),
                ),
            );
            let glow = (!disabled).then_some(Glow {
                color: glow_c,
                radius: (metrics().tabs.glow_radius.resolve(self.base.font) * metrics().tabs.glow),
                intensity: metrics().tabs.glow_intensity,
            });
            cx.rect(underline, accent, None, 0.0, glow);
        }

        if disabled {
            cx.dim(b, 0.0);
        }
        if !disabled && self.base.shows_focus_ring() && cx.theme().colors.show_focus_border {
            let ring = cx.theme().colors.effective_focus_ring();
            let r = cx.theme().control_radius();
            cx.focus_ring(b, ring, r);
        }
    }

    /// The strip is **one Tab stop**: the keyboard's moves arrive here. A click is each tab's own
    /// (see [`tab`](Tabs::tab)), and so is its hover.
    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        if self.base.disabled.get_untracked() {
            return Handled::No;
        }
        match ev {
            // Host-resolved navigation: a **horizontal** selector, so it moves on the
            // `ItemPrevious`/`ItemNext` intents (left/right — ←/→, `Ctrl+h`/`Ctrl+l`), not the
            // vertical `Menu*`. No literal keys live here; the host maps `[keys.widgets]` to this.
            Event::Widget(WidgetIntent::ItemPrevious) => {
                self.selection
                    .select(self.selection.selected.get_untracked().saturating_sub(1));
                Handled::Yes
            }
            Event::Widget(WidgetIntent::ItemNext) => {
                let next = (self.selection.selected.get_untracked() + 1)
                    .min(self.count().saturating_sub(1));
                self.selection.select(next);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }

    // syntax-ok: kept until this widget follows its values through the library
    fn advance(&mut self, dt: f32) -> bool {
        let (Some((tx, tw)), Some((x, w))) = (self.underline_target(), self.underline) else {
            return false;
        };
        if (x - tx).abs() < 0.5 && (w - tw).abs() < 0.5 {
            self.underline = Some((tx, tw));
            return false;
        }
        let t = (dt / metrics().tabs.anim_duration).min(1.0) as f64;
        self.underline = Some((x + (tx - x) * t, w + (tw - w) * t));
        // Damage just our own rect so the underline slide doesn't force a full redraw.
        self.base.mark_needs_paint();
        true
    }
}

impl LayoutExt for Tabs {}

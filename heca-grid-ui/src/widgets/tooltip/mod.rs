//! **The tooltip — a property of every widget, and the bubble the framework draws for it.**
//!
//! A tooltip is a *declaration*: `Button::from("Close").tooltip("Close the pane")`. It is
//! [`BaseFields::tooltip`](crate::component::BaseFields::tooltip), so every widget takes one on the
//! same terms, and the framework does the rest — it times the reveal from the hover clock the
//! pointer router already keeps, and paints the bubble in [`paint_child`], beside the hint letter
//! and the drag feedback. **No widget opts in, and no host paints on their behalf.**
//!
//! It used to be a wrapper you put *around* a widget, which meant the rule lived in every caller's
//! discipline: the showcase wraps four buttons in four tooltips in a row, and a widget held inside
//! a typed container (a [`ButtonGroup`](super::ButtonGroup) takes `Button` children) could not be
//! wrapped at all without changing what it was. Same move the pick declaration made when it left
//! [`KeyHint`](super::KeyHint) for every widget.
//!
//! [`Tooltip`] survives for exactly what `KeyHint` survives for — **a region that is not a widget
//! you can put a builder on** — and is implemented in terms of the property, so there is one
//! reveal, one placement and one bubble rather than two that can drift.
//!
//! Placement is **viewport-aware on all four sides**: the bubble centers on the chosen
//! [`TooltipSide`] of the target, but flips to the opposite side when there isn't room
//! (`Top`↔`Bottom`, `Left`↔`Right`), and its cross-axis is clamped to the viewport so it never
//! spills off-screen. None of that is implemented here: the bubble is an [`Overlay`] placed
//! [`beside`](Overlay::beside) the widget — the shared four-sided rule
//! ([`place_beside`](crate::widgets::place_beside)) — and framed by the overlay's panel chrome, so
//! the user's `overlay_border_style` governs the tooltip exactly as it governs a dialog or a
//! dropdown, and a long tip wraps inside the window instead of running off it.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::builders::{IntoComponent, LayoutExt, Parent, StyleExt};
use crate::component::{Base, Component, PaintCx, paint_child};
use crate::style::{Fill, Length, Space, Spacing};
use crate::widgets::overlay::{BesideSide, OverlayPosition, PanelElevation};
use crate::widgets::{Flex, Label, Overlay};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, SignalWith, signal};
use heca_theme::{Motion, Timing};

/// Smallest rect containing both `a` and `b` (widget bounds ∪ bubble rect).
fn union(a: Rectangle, b: Rectangle) -> Rectangle {
    let x0 = a.loc.x.min(b.loc.x);
    let y0 = a.loc.y.min(b.loc.y);
    let x1 = (a.loc.x + a.size.w).max(b.loc.x + b.size.w);
    let y1 = (a.loc.y + a.size.h).max(b.loc.y + b.size.h);
    Rectangle::new(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0))
}

/// Which side of the target the bubble appears on.
///
/// This is [`BesideSide`] — the shared four-sided placement vocabulary — re-exported under the name
/// that reads better at a call site (`.tooltip_side(TooltipSide::Bottom)`). One type, so the
/// tooltip and [`place_beside`](crate::widgets::place_beside) can never disagree about what `Top`
/// means.
pub type TooltipSide = BesideSide;

/// How long the pointer must rest before the bubble shows, until the host says otherwise with
/// [`set_default_delay`] — heca does, from the user's `[appearance] tooltip_delay`.
// syntax-ok: the shipped default the host replaces from `[appearance] tooltip_delay`
pub const DEFAULT_DELAY: Motion = Motion::Time(std::time::Duration::from_millis(500));

/// **How much of the default a quick tip waits** — a share, not a time: a quick tip is always this
/// part of whatever the default is, so a user who shortens the delay shortens it too. For a tip
/// that is the point of the thing it sits on (a value cut short on purpose) that the reader goes to
/// the pointer for. See [`TooltipExt::tooltip_quick`](crate::builders::TooltipExt::tooltip_quick).
// syntax-ok: a share of the default delay, not a measure — the time itself is the theme's
pub const QUICK_SHARE: f32 = 0.5;

thread_local! {
    /// The default rest — one value for every tooltip that did not ask for its own.
    static DEFAULT: std::cell::Cell<Timing> = const { std::cell::Cell::new(Timing::Motion(DEFAULT_DELAY)) };
}

/// **How long every tooltip waits by default** — set once by the host (heca reads the user's
/// config, at start and on reload), so no widget and no caller passes a delay. A tooltip that asked
/// for its own ([`TooltipExt::tooltip_delay`](crate::builders::TooltipExt::tooltip_delay)) keeps
/// it; a quick one ([`tooltip_quick`](crate::builders::TooltipExt::tooltip_quick)) waits
/// [`QUICK_SHARE`] of this.
pub fn set_default_delay(delay: impl Into<Timing>) {
    let delay = delay.into();
    DEFAULT.with(|d| d.set(delay));
}

/// The current default rest, in seconds in the window's theme ([`set_default_delay`]).
pub fn default_delay() -> f32 {
    crate::layout::metrics().seconds(DEFAULT.with(std::cell::Cell::get))
}

/// How long a tooltip waits: the default, a share of it, or its own.
#[derive(Clone, Copy, Debug)]
enum Delay {
    /// [`default_delay`], read when the pointer rests — so a changed setting reaches every tip.
    Default,
    /// [`QUICK_SHARE`] of [`default_delay`].
    Quick,
    /// Its own.
    Own(Timing),
}
/// The air between the target and the bubble, and inside the bubble around what it holds — steps
/// of the theme's rhythm, so they follow the font like every other space.
const GAP: Spacing = Spacing::S2;
const PAD_X: Spacing = Spacing::S2;
const PAD_Y: Spacing = Spacing::S2;
/// The bubble's halo is the theme's own, one level lighter: a hover bubble should read as a light
/// surface, not a panel demanding attention. The user's `glow_size` still scales it on top, as it
/// does every glow.
const BUBBLE_GLOW: crate::theme::GlowLevel = crate::theme::GlowLevel::Thin;

/// A container may refresh its own fallback, never a tooltip owned by the child.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Explicit,
    Widget,
    ClippedSegment,
}

/// **What a widget says on hover** — the declaration held in
/// [`BaseFields::tooltip`](crate::component::BaseFields::tooltip).
///
/// Built by [`TooltipExt::tooltip`](crate::builders::TooltipExt::tooltip) from words, a live
/// signal or a whole widget ([`IntoTip`]); a widget that declares none has `None` here and costs
/// nothing.
///
/// **The bubble is widgets, laid out by the engine** — a panel holding the content, padded with
/// steps of the theme's rhythm — so anything fits: two lines, a segmented [`Tag`](super::Tag), a
/// row of parts. Words are a wrapping [`Label`] that keeps their line breaks.
#[derive(Clone)]
pub struct Tip {
    /// The words — what the bubble's [`Label`] shows, followed live. Empty for a tip whose content
    /// is a widget, and an empty word tip shows nothing.
    pub text: Signal<String>,
    /// Which side of the widget to anchor to. Flipped automatically when there is no room.
    pub side: TooltipSide,
    /// How long the pointer must rest before the bubble appears ([`delay`](Self::delay)).
    delay: Delay,
    origin: Origin,
    /// Whether the content is a widget rather than the words.
    widget: bool,
    /// The bubble — a light layer beside the widget, kept across reveals: laid out and painted only
    /// while it shows.
    bubble: Rc<RefCell<Overlay>>,
    position: Signal<OverlayPosition>,
    measured: Rc<RefCell<Option<BubbleLayout>>>,
    paint_viewport: Rc<std::cell::Cell<Option<PaintViewport>>>,
    /// Where the bubble was last **painted** (`None`: not painted) — what is on screen once that
    /// frame is shown.
    drawn: Rc<std::cell::Cell<Option<Rectangle>>>,
    /// What a repaint was last told about ([`damage`]). Appearing, moving and going are each a
    /// change to repaint — with every place it was or is included — in any host that repaints only
    /// what changed, whether it paints before or after it asks.
    announced: Rc<RefCell<Announcement>>,
}

#[derive(Clone, Copy)]
struct PaintViewport {
    laid_out: Size,
    target: Size,
}

struct BubbleLayout {
    position: OverlayPosition,
    viewport: Size,
    font: f32,
    theme: Weak<heca_theme::Theme>,
    panel: Option<Rectangle>,
}

/// A word change can leave the painted rectangle identical.
#[derive(Default)]
struct Announcement {
    rect: Option<Rectangle>,
    words: String,
}

impl Tip {
    /// **A tip of words**, with the default side and delay — fixed words, or words that change (a
    /// `Signal<String>`, a `Memo<String>`), followed in place for as long as the bubble lives.
    pub fn new(text: impl crate::builders::IntoLive<String>) -> Self {
        // The words, followed from `text` in the label's own scope and then shown by it; the tip
        // reads them to know whether there is anything to show. Followed before the label shows
        // them, so the first words are part of building it and ask for no frame.
        let label = Label::new(String::new())
            .wrap(true)
            .preserve_whitespace(true);
        let words = label.base().scoped(|| signal(String::new()));
        text.into_live().show_in(words, label.base());
        let label = label.text(words);
        Self::holding(words, false, label.into_component())
    }

    /// A tip whose bubble holds `content` — any widget.
    pub fn of(content: impl IntoComponent) -> Self {
        let content = content.into_component();
        let words = content.base().scoped(|| signal(String::new()));
        Self::holding(words, true, content)
    }

    fn holding(text: Signal<String>, widget: bool, content: crate::WidgetModel) -> Self {
        // A light layer that leaves the keyboard and the page alone; it hugs what it holds, and its
        // frame is the accent edge and halo of a hover bubble, lifted just off its target.
        let panel = Flex::column()
            .padding_x(PAD_X)
            .padding_y(PAD_Y)
            .child(content);
        let position = panel.base().scoped(|| {
            signal(OverlayPosition::Beside {
                anchor: Rectangle::from_size(Size::new(0.0, 0.0)),
                gap: Space::Step(GAP),
                side: BesideSide::default(),
            })
        });
        let layer = Overlay::new()
            .blocking(false)
            .keyboard(false)
            .follow_floating_position(position)
            .panel_edge(Fill::theme("accent").alpha("tooltip_border"))
            .panel_glow(BUBBLE_GLOW)
            .panel_elevation(PanelElevation::Hover)
            .panel(panel)
            .default_open(true);
        Self {
            text,
            side: TooltipSide::default(),
            delay: Delay::Default,
            origin: Origin::Explicit,
            widget,
            bubble: Rc::new(RefCell::new(layer)),
            position,
            measured: Rc::default(),
            paint_viewport: Rc::default(),
            drawn: Rc::default(),
            announced: Rc::default(),
        }
    }

    /// **The whole text of a label that had to cut it** — what a [`Label`] declares on itself while
    /// its text does not fit, and drops when it fits again. Shown after the quick rest: the reader
    /// came to the pointer for it. Any tooltip written by hand — on the label, or on a widget
    /// holding it — wins over this one.
    pub(crate) fn cut_text(text: impl crate::builders::IntoLive<String>) -> Self {
        let mut tip = Self::new(text);
        tip.delay = Delay::Quick;
        tip.origin = Origin::Widget;
        tip
    }

    /// **The words of a button showing only its icon** — offered on hover while the words are not
    /// on screen, dropped when they are back. Like [`cut_text`](Self::cut_text), a tooltip written
    /// by hand wins over it.
    pub(crate) fn hidden_words(text: impl crate::builders::IntoLive<String>) -> Self {
        let mut tip = Self::new(text);
        tip.origin = Origin::Widget;
        tip
    }

    /// A label is laid out before its container. Its own truncation takes precedence
    /// immediately, even when the previous frame only needed the container fallback.
    pub(crate) fn update_label(slot: &mut Option<Self>, cut: bool, text: Signal<String>) {
        match (slot.as_ref().map(|tip| tip.origin), cut) {
            (None | Some(Origin::ClippedSegment), true) => *slot = Some(Self::cut_text(text)),
            (Some(Origin::Widget), false) => *slot = None,
            _ => {}
        }
    }

    /// The fallback for content cut by its container, distinct from a child's own tip.
    pub(crate) fn clipped_segment(text: String) -> Self {
        let mut tip = Self::cut_text(text);
        tip.origin = Origin::ClippedSegment;
        tip
    }

    pub(crate) fn is_clipped_segment(&self) -> bool {
        self.origin == Origin::ClippedSegment
    }

    pub(crate) fn is_automatic(&self) -> bool {
        self.origin != Origin::Explicit
    }

    /// **Seconds the pointer must rest before the bubble appears** — its own delay, or the current
    /// default ([`default_delay`]), or [`QUICK_SHARE`] of it for a quick tip.
    pub fn delay(&self) -> f32 {
        match self.delay {
            Delay::Default => default_delay(),
            Delay::Quick => default_delay() * QUICK_SHARE,
            Delay::Own(timing) => crate::layout::metrics().seconds(timing),
        }
    }

    /// Wait `delay` before showing, whatever the default is.
    pub fn set_delay(&mut self, delay: impl Into<Timing>) {
        self.delay = Delay::Own(delay.into());
    }

    /// Wait [`QUICK_SHARE`] of the default before showing.
    pub fn set_quick(&mut self) {
        self.delay = Delay::Quick;
    }

    /// Whether there is anything to show: a widget, or words that are not empty.
    pub(crate) fn says_something(&self) -> bool {
        self.widget || !self.text.get_untracked().is_empty()
    }
}

/// **What `.tooltip(..)` takes** — the same door for words, live words and a whole widget:
///
/// ```ignore
/// Button::from("Close").tooltip("Close the pane");               // words
/// Label::new(path).tooltip(full_path);                          // a Signal<String>: followed live
/// row.tooltip(Tag::new().segment(program).segment(folder));     // a widget
/// ```
///
/// An `Option` of any of these is taken too: `None` gives no tooltip and leaves the widget as it
/// was.
pub trait IntoTip {
    /// The tip this makes.
    fn into_tip(self) -> Tip;

    /// The tip this makes, or `None` when there is none to give — what the builder reads, so an
    /// `Option` can say "nothing". Every other kind always has one.
    fn into_tip_if_any(self) -> Option<Tip>
    where
        Self: Sized,
    {
        Some(self.into_tip())
    }
}

impl<T: IntoTip> IntoTip for Option<T> {
    /// `None` reads as an empty tip, which shows no bubble.
    fn into_tip(self) -> Tip {
        self.map_or_else(|| Tip::new(""), IntoTip::into_tip)
    }

    fn into_tip_if_any(self) -> Option<Tip> {
        self.map(IntoTip::into_tip)
    }
}

/// **Words, each through the one door for a live text** ([`Tip::new`], which takes
/// `impl IntoLive<String>`). Listed by type because a tip also takes any widget, and Rust cannot
/// accept both "anything that is words" and "anything that is a widget" as two blanket doors — a
/// type could be both.
macro_rules! words_tip {
    ($($ty:ty),* $(,)?) => {$(
        impl IntoTip for $ty {
            fn into_tip(self) -> Tip {
                Tip::new(self)
            }
        }
    )*};
}

words_tip!(
    &str,
    String,
    &String,
    Signal<String>,
    heca_reactive::Memo<String>,
    crate::builders::LiveValue<String>
);

impl<C: IntoComponent> IntoTip for C {
    fn into_tip(self) -> Tip {
        Tip::of(self)
    }
}

/// The font a bubble is drawn at: **the surface's, not the control's**. A bubble is a small panel
/// beside the widget rather than part of it, so an emphasized button must not get emphasized words
/// floating over it.
fn surface_font(base: &Base) -> f32 {
    if base.root_font > 0.0 {
        base.root_font
    } else {
        base.font
    }
}

/// A hovered explicit tooltip silences the automatic fallbacks in its own subtree.
pub(crate) fn hand_tip_here(base: &Base) -> bool {
    base.hovered()
        && base
            .tooltip
            .as_ref()
            .is_some_and(|tip| !tip.is_automatic() && tip.says_something())
}

/// The hovered tooltip that can reveal, and the remaining delay before it does.
fn pending(base: &Base, hand_tip_above: bool) -> Option<(&Tip, f32)> {
    let tip = base.tooltip.as_ref()?;
    let rested = base.pointer.hovered_for()?;
    if !base.visible.get_untracked()
        || base.is_hidden()
        || (hand_tip_above && tip.is_automatic())
        || !tip.says_something()
        || base
            .children
            .iter()
            .any(|child| owns_hover_tip(child.as_ref()))
    {
        return None;
    }
    Some((tip, (tip.delay() - rested).max(0.0)))
}

/// A descendant's specific explanation takes priority over its ancestor's general help,
/// including while its reveal delay is pending. Automatic fallbacks do not take precedence.
fn owns_hover_tip(c: &dyn Component) -> bool {
    c.is_shown()
        && c.base().hovered()
        && (hand_tip_here(c.base())
            || c.base()
                .children
                .iter()
                .any(|child| owns_hover_tip(child.as_ref())))
}

/// Resolve the visible bubble's geometry through the shared layout engine when a layout input
/// changes. Repaints and damage probes use the same measured panel.
fn bubble_bounds(base: &Base, tip: &Tip, viewport: Size) -> Option<Rectangle> {
    let font = surface_font(base);
    let position = OverlayPosition::Beside {
        anchor: base.bounds,
        gap: Space::Step(GAP),
        side: tip.side,
    };
    let theme = Rc::downgrade(&crate::layout::laid_out().1);
    let mut layer = tip.bubble.borrow_mut();
    let mut measured = tip.measured.borrow_mut();
    if let Some(last) = measured.as_ref()
        && last.position == position
        && last.viewport == viewport
        && last.font == font
        && last.theme.ptr_eq(&theme)
        && !crate::component::take_needs_layout(&*layer)
        && !crate::component::has_before_measure_work(&*layer)
    {
        return last.panel;
    }
    tip.position.set(position);
    let mut engine = crate::LayoutEngine::new().base_font(font);
    engine.compute(&mut *layer, viewport);
    // A wide bubble may be narrowed during layout and need a second pass.
    if crate::component::take_needs_layout(&*layer) {
        engine.compute(&mut *layer, viewport);
    }
    let rect = layer.panel_bounds();
    let panel = (rect.size.w > 0.0).then_some(rect);
    *measured = Some(BubbleLayout {
        position,
        viewport,
        font,
        theme,
        panel,
    });
    panel
}

/// **Draw the widget's tooltip, if it has one and the pointer has rested on it.**
///
/// Called from [`paint_child`] for every widget in the tree, beside the hint letter and drag
/// feedback, so nothing opts in.
pub(crate) fn paint_tooltip(c: &dyn Component, cx: &mut PaintCx) {
    let base = c.base();
    if let Some(tip) = &base.tooltip {
        let viewport = cx.viewport();
        tip.paint_viewport.set(Some(PaintViewport {
            laid_out: base.viewport,
            target: viewport,
        }));
        let rect = bubble_now(base, true, cx.hand_tip_above);
        tip.drawn.set(rect);
        // The host may draw several placements before collecting damage. The
        // declaration itself may already be gone when that collection runs.
        if let Some(current) = rect {
            let footprint = match base.last_bubble.get() {
                Some(previous) if previous != current => union(previous, current),
                _ => current,
            };
            base.last_bubble.set(Some(footprint));
        }
        if rect.is_some() {
            paint_child(&*tip.bubble.borrow(), cx);
        }
    }
}

/// Seconds until a tooltip needs to be drawn or erased.
pub(crate) fn wake(base: &Base, hand_tip_above: bool) -> Option<f32> {
    let tip = base.tooltip.as_ref()?;
    let expected = match pending(base, hand_tip_above) {
        Some((_, rest)) if rest > 0.0 => return Some(rest),
        Some((tip, _)) => bubble_bounds(base, tip, tooltip_viewport(base, tip)),
        None => None,
    };
    (expected != tip.drawn.get()).then_some(0.0)
}

fn bubble_now(base: &Base, visible: bool, hand_tip_above: bool) -> Option<Rectangle> {
    if !visible {
        return None;
    }
    let (tip, rest) = pending(base, hand_tip_above)?;
    (rest == 0.0)
        .then(|| bubble_bounds(base, tip, tooltip_viewport(base, tip)))
        .flatten()
}

fn tooltip_viewport(base: &Base, tip: &Tip) -> Size {
    tip.paint_viewport
        .get()
        .filter(|last| last.laid_out == base.viewport)
        .map_or(base.viewport, |last| last.target)
}

/// Whether the bubble appeared, moved, changed words or went since the last repaint.
pub(crate) fn bubble_changed(base: &Base, visible: bool, hand_tip_above: bool) -> bool {
    let Some(tip) = base.tooltip.as_ref() else {
        return base.last_bubble.get().is_some();
    };
    let drawn = tip.drawn.get();
    let announced = tip.announced.borrow();
    drawn != base.last_bubble.get()
        || drawn != announced.rect
        || bubble_now(base, visible, hand_tip_above) != drawn
        || (drawn.is_some()
            && !tip.widget
            && tip.text.with_untracked(|words| *words != announced.words))
}

/// Add the current and previous bubble extents to the widget's damage.
pub(crate) fn damage(
    base: &Base,
    visible: bool,
    hand_tip_above: bool,
    bounds: Rectangle,
) -> Rectangle {
    let Some(tip) = base.tooltip.as_ref() else {
        return base
            .last_bubble
            .take()
            .map_or(bounds, |old| union(bounds, old));
    };
    let now = bubble_now(base, visible, hand_tip_above);
    let drawn = if visible {
        tip.drawn.get()
    } else {
        tip.drawn.take()
    };
    let mut announced = tip.announced.borrow_mut();
    announced.rect = visible.then_some(drawn).flatten();
    let before = base.last_bubble.replace(announced.rect);
    if drawn.is_some() && !tip.widget {
        tip.text
            .with_untracked(|words| announced.words.clone_from(words));
    }
    [now, drawn, before]
        .into_iter()
        .flatten()
        .fold(bounds, union)
}

/// **A tooltip on a region that is not a widget you can put a builder on.**
///
/// The declaration belongs on the widget — `Button::from("Close").tooltip("Close the pane")` — and
/// every widget takes one, so reach for this only when there is no widget to declare it on. It is
/// the same role [`KeyHint`](super::KeyHint) kept when the pick declaration moved onto every
/// widget, and for the same reason.
///
/// It is a **transparent wrapper**: it forwards layout and events to its child untouched, and
/// carries the tip on its own base, so the reveal, the placement and the bubble are the framework's
/// one implementation rather than a second copy.
pub struct Tooltip {
    base: Base,
}

#[heca_grid_ui_macros::props]
impl Tooltip {
    /// Wrap `child`, showing `text` on hover — fixed words, or words that change (a
    /// `Signal<String>`, a `Memo<String>`), followed in place.
    pub fn new(
        child: impl crate::builders::IntoComponent,
        text: impl crate::builders::IntoLive<String>,
    ) -> Self {
        Self::wrap(child.into_component(), Tip::new(text))
    }

    fn wrap(child: crate::WidgetModel, tip: Tip) -> Self {
        let mut base = Base::container();
        crate::component::wrap_transparently(&mut base, child.as_ref());
        base.tooltip = Some(tip);
        Self {
            base: base.child(child),
        }
        // Hug the child so the wrapper's bounds match it — the anchor is the wrapper's box, and
        // hover is already true here whenever it is true on the child (the CSS rule: a control is
        // hovered when what is inside it is).
        .width(Length::Auto)
        .height(Length::Auto)
    }

    /// Which side of the target to anchor to (default [`TooltipSide::Top`]).
    #[heca_grid_ui_macros::prop]
    pub fn side(mut self, side: TooltipSide) -> Self {
        if let Some(tip) = self.base.tooltip.as_mut() {
            tip.side = side;
        }
        self
    }

    /// How long the pointer rests before the bubble appears: a step, a time with its unit, or a
    /// theme field (default: the host's `[appearance] tooltip_delay`).
    #[heca_grid_ui_macros::prop]
    pub fn delay(mut self, delay: impl Into<Timing>) -> Self {
        if let Some(tip) = self.base.tooltip.as_mut() {
            tip.set_delay(delay);
        }
        self
    }
}

impl Component for Tooltip {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl StyleExt for Tooltip {}
impl Parent for Tooltip {}

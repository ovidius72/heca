//! [`Toast`] — a compact **notification card**: a bracket-framed surface with a
//! severity-colored leading [`Icon`], a strong title, optional small
//! body text, an optional inline **action** button, and an optional **×** dismiss
//! affordance.
//!
//! This is a **presentation widget only** — it holds *no* queue, timer, or global
//! state. Lifecycle (when a toast appears, how long it lives, auto-dismiss policy,
//! deduplication, sound) is the **host application's** job; the widget merely
//! *renders* one notification and *reports interactions* back via callbacks
//! (`on_click` from [`EventExt`], [`action`](Toast::action),
//! [`on_dismiss`](Toast::on_dismiss)). The host removes it from its own store.
//!
//! Because it is an ordinary in-tree component (not overlay-drawn), it is equally
//! usable **inline** — e.g. as a notification row in a sidebar — as it will be
//! inside the overlay stack manager built on top of it. Severity maps to theme
//! tokens (`accent`/`success`/`warning`/`danger`), never baked-in literals.
//!
//! # Content is children
//! The card paints only its own chrome — the tinted surface, the bracket frame, the action's
//! button face, the press flash, the focus ring — and the **layout engine places the content**:
//! the leading icon, the text column, and the × are real children. When it measured and placed them
//! itself, a card squeezed narrower than its own icon column then laid
//! its title out past its right edge, because a constant column width cannot consult the width the
//! card was actually given. Nothing here computes a position any more, and the card's sub-regions
//! are found the way every other widget finds them: the engine's bounds, and the pointer's own
//! routing.

mod position;
mod severity;
mod spec;
mod stack;

pub use position::ToastPosition;
pub use severity::ToastSeverity;
pub use spec::{ToastAction, ToastSpec};
pub use stack::ToastStack;

use crate::animation::Animation;
use crate::builders::ToneExt as _;
use crate::builders::{EventExt, LayoutExt, Parent, PlaceExt};
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::TextAlign;
use crate::style::SpaceExt as _;
use crate::style::{Align, Direction, Length, Space, Spacing, WidgetSize};
use crate::theme::FrameStyle;
use crate::widgets::{Flex, Glyph, Icon, IconButton, Label};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
use std::rc::Rc;
use std::time::Duration;

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// The card's parts, found by name: the leading icon, the text column and the × — and, within the
/// column, the title, the body and the actions.
const ICON_AREA: &str = "icon";
const COLUMN_AREA: &str = "column";
const DISMISS_AREA: &str = "dismiss";

/// Put `part` in the slot named `area` of `base`, keeping the name.
fn set_part(base: &mut Base, area: &str, part: crate::WidgetModel) {
    if let Some(slot) = base.child_in_area(area) {
        *slot = part.area(area);
    }
}

/// Within the column: the title, then the two slots a builder fills in later.
const TITLE_AREA: &str = "title";
const BODY_AREA: &str = "body";
const ACTION_AREA: &str = "action";

/// A compact notification card. Presentation only — the host owns lifecycle.
pub struct Toast {
    base: Base,
    severity: ToastSeverity,
    /// Leading glyph; defaults to the severity glyph, `None` hides the icon.
    icon: Option<Glyph>,
    show_icon: bool,
    /// The title child's text signal (the child owns the text; this is the handle callers get).
    title: Signal<String>,
    /// The line cap the title and `body_text` labels share.
    max_lines: Signal<Option<usize>>,
    /// Whether a slot has been filled — an empty one is removed from layout entirely, so it costs
    /// neither space nor a gap.
    has_body: bool,
    has_actions: bool,
    /// Whether the × dismiss affordance is shown (default `true`).
    dismissible: bool,
    on_dismiss: Option<Rc<dyn Fn()>>,
    /// **Show a countdown bar that depletes over the toast's lifetime** (default off). Opt-in, per
    /// [`progress`](Toast::progress): the card draws a hairline that empties as the timer runs down,
    /// so a timed toast shows how long it has left. A sticky toast sets no `countdown` and shows
    /// none even with this on.
    progress: bool,
    /// The lifetime the bar depletes over, in seconds (`None` = no timer, so no bar). Set from the
    /// host's auto-dismiss duration via [`countdown`](Toast::countdown).
    countdown_secs: Option<f32>,
    /// Seconds of un-paused time since the card appeared — the bar's position is `1 - elapsed/total`.
    countdown_elapsed: f32,
    /// **Hold the bar while the pointer rests on the stack.** The host owns the hover fact (the
    /// stack reports it) and the lifetime freeze that goes with it; the bar reads the same signal so
    /// it stops with the deadline rather than draining under a card the user is reading.
    countdown_paused: Option<Signal<bool>>,
    // **How it arrives and leaves, and whether it is up, are both on `Base` now** — the same two
    // things every component carries. They were a `Presence` and a `Signal<bool>` of this widget's
    // own, which is what made showing and closing a capability only a card and an overlay had.
}

#[heca_grid_ui_macros::props]
impl Toast {
    /// A new info toast showing `title`. Add body text with [`body`](Toast::body),
    /// an action with [`action`](Toast::action), severity via the convenience
    /// constructors, and wire dismissal with [`on_dismiss`](Toast::on_dismiss).
    /// The text is fixed or one that changes — the values [`Label::new`](crate::widgets::Label::new) takes.
    pub fn new(title: impl crate::builders::IntoLive<String>) -> Self {
        let mut base = Base::new()
            .outline(Outline::of(Edge::Theme).style(FrameStyle::Bracketed))
            // A card: the surfaces' corner, not a control's.
            .radius(heca_theme::RadiusToken::theme(crate::measure!(
                border_radius
            )))
            // Its press — a click on the card, or the keyboard's — flashes at its own strength.
            .press_strength(Some(|theme| theme.colors.widgets.toast.flash));
        base.style.layout.direction = Direction::Row;
        // Centre the row's items vertically: the leading icon, the text column and the × line up on
        // their shared middle, so a one-line card reads centred instead of pinned to the top when
        // the × (a larger control) makes the row taller than the text.
        base.style.layout.align = Align::Center;
        // The card's air is steps of the theme's rhythm, so a theme can retune it: the padding is a roomy step, the gap between the icon and the text another.
        base.style.layout.padding = Space::Step(Spacing::S3);
        base.style.layout.gap = Space::Step(Spacing::S3);

        // The title is a real child, so the card composes like every other widget: the engine
        // lays the three columns out, each paints itself, and the text can be cut by the label's
        // own ellipsis instead of being drawn wherever a computed origin happened to land.
        // **It wraps, never cuts**: a notification is read once and gone, so a path or an error
        // shown as `/opt/example/projects/gleam/tu…` has failed at its one job. The title and the
        // body share one line cap, so a card cannot grow without bound.
        let max_lines = signal(None);
        let title = Label::new(title)
            .align(TextAlign::Start)
            .wrap(true)
            .with_max_lines_signal(max_lines);
        let title_signal = title.text_signal();
        let column = Flex::column()
            .grow(1.0)
            .gap(Spacing::S2)
            .child(title.area(TITLE_AREA))
            .child(Flex::empty().area(BODY_AREA))
            .child(Flex::empty().area(ACTION_AREA))
            .area(COLUMN_AREA);

        let base = base.child([
            crate::WidgetModel::new(Flex::empty().area(ICON_AREA)),
            crate::WidgetModel::new(column),
            crate::WidgetModel::new(Flex::empty().area(DISMISS_AREA)),
        ]);

        let mut toast = Self {
            base,
            severity: ToastSeverity::Info,
            icon: None,
            show_icon: true,
            title: title_signal,
            max_lines,
            has_body: false,
            has_actions: false,
            dismissible: true,
            on_dismiss: None,
            progress: false,
            countdown_secs: None,
            countdown_elapsed: 0.0,
            countdown_paused: None,
        };
        // A card built and put in a tree is on screen; a caller that wants it to arrive says
        // `.default_open(false)` and then `show()`.
        //
        // **A notification slides in by default**, because that is what a notification does: it
        // arrives from the edge it lives on rather than materialising in place. Any other gesture
        // is one builder away — `animation(Animation::Fade)`, `Animation::of(mine)` — and
        // `Animation::None` is the cut. Set on the gesture every component carries, which is where
        // it lives now rather than in a field of this widget's own.
        toast.base.presence.set_animation(Animation::Slide.build());
        toast.base.presence.assume_open(true);
        heca_reactive::SignalUpdate::set(&toast.base.open, true);
        toast.sync_icon();
        let mut toast = toast.declare_severity();
        toast.sync_dismiss();
        toast.remeasure();
        // Read from the theme at every layout, so a reloaded theme re-measures it.
        toast.width(Length::theme(crate::measure!(widgets.toast.default_width)))
    }

    /// Convenience constructors, one per severity.
    pub fn info(title: impl crate::builders::IntoLive<String>) -> Self {
        Self::new(title)
    }
    pub fn success(title: impl crate::builders::IntoLive<String>) -> Self {
        Self::new(title).severity(ToastSeverity::Success)
    }
    pub fn warning(title: impl crate::builders::IntoLive<String>) -> Self {
        Self::new(title).severity(ToastSeverity::Warning)
    }
    pub fn danger(title: impl crate::builders::IntoLive<String>) -> Self {
        Self::new(title).severity(ToastSeverity::Danger)
    }

    /// Set the severity (hue + default leading glyph).
    #[heca_grid_ui_macros::prop]
    pub fn severity(mut self, severity: ToastSeverity) -> Self {
        self.severity = severity;
        self.sync_icon();
        self.declare_severity()
    }

    /// Override the leading glyph (default: the severity glyph).
    #[heca_grid_ui_macros::prop]
    pub fn icon(mut self, glyph: Glyph) -> Self {
        self.icon = Some(glyph);
        self.show_icon = true;
        self.sync_icon();
        self
    }

    /// Hide the leading icon entirely.
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub fn no_icon(mut self) -> Self {
        self.show_icon = false;
        self.sync_icon();
        self
    }

    /// **The card's body — anything you composed.** A `Flex`, a `Grid`, a realized subtree: the
    /// card gives it the column under the title and lets the engine lay it out.
    ///
    /// The slot is painted under the theme's **muted** token, so unstyled text inside reads as
    /// secondary without the caller saying so — and content that carries its own colour keeps it,
    /// the same way a `.badge-danger` stays red inside a coloured parent.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn body(mut self, body: impl crate::builders::IntoComponent) -> Self {
        // The slot reads as secondary (CSS `color` on the slot): unstyled text inside inherits the
        // muted token, and a body that says its own colour keeps it.
        let body = Flex::column()
            .content_tone(crate::Tone::Muted)
            .child(body.into_component());
        self.has_body = true;
        if let Some(column) = self.column_mut() {
            set_part(column, BODY_AREA, crate::WidgetModel::new(body));
        }
        self
    }

    /// Sugar for the common body: small text that wraps onto as many lines as it needs, up to the
    /// card's [`max_lines`](Toast::max_lines). It builds the `Label` the caller would have built,
    /// so there is one code path and not two.
    /// The text is fixed or one that changes — the values [`Label::new`](crate::widgets::Label::new) takes.
    #[heca_grid_ui_macros::prop]
    pub fn body_text(self, body: impl crate::builders::IntoLive<String>) -> Self {
        let label = Label::new(body)
            .align(TextAlign::Start)
            .wrap(true)
            .with_max_lines_signal(self.max_lines)
            .size(WidgetSize::Small);
        self.body(label)
    }

    /// **Add an action — a real control, appended to the row under the body.**
    ///
    /// The caller says *what* the action is (`Button::outline("Retry").on_click(…)`); the card says
    /// where it sits and what hue it takes, publishing its severity so the control tones itself.
    /// Call it again for a second action: a notification that can be retried *and* inspected needs
    /// two, and nothing here counts them.
    ///
    /// **No pick declaration is needed.** Anything actionable is lettered by `prefix+/` already, so
    /// a button dropped in here is keyboard-reachable the moment the card is in the tree.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn action(mut self, action: impl crate::builders::IntoComponent) -> Self {
        let action = action.into_component();
        if !self.has_actions {
            self.has_actions = true;
            let row = crate::WidgetModel::new(
                Flex::row()
                    .gap(Spacing::S1_5)
                    // The row hugs its buttons — a column would otherwise stretch it edge to edge
                    // and the actions would read as a banner rather than as things to press.
                    .align_self("start")
                    // And when the card is too narrow for them all, they take a second line
                    // rather than being squeezed to ellipses or laid out past the edge.
                    .wrap(true)
                    // **One more gap above the actions than between the text lines.** The title and
                    // the body are one block of prose; the buttons are a different kind of thing,
                    // and sharing the prose spacing read as a third line of text.
                    .padding_top(Spacing::S1_5)
                    // **A notification's actions are compact controls.** Declared on the row, not on
                    // the button, because the size variant cascades: a caller who sizes their own
                    // button still wins, which is what keeps the choice theirs.
                    .size(WidgetSize::Small),
            );
            if let Some(column) = self.column_mut() {
                set_part(column, ACTION_AREA, row);
            }
        }
        if let Some(row) = self
            .column_mut()
            .and_then(|column| column.child_in_area(ACTION_AREA))
        {
            row.base_mut().children.push(action);
        }
        self
    }

    /// Where this card sits in the box that holds it — a corner or an edge, resolved to auto
    /// margins by the engine. Unset, it sits wherever its parent puts it.
    #[heca_grid_ui_macros::prop]
    pub fn position(mut self, position: ToastPosition) -> Self {
        let (left, right, top, bottom) = position.margins();
        let s = &mut self.base.style.layout;
        s.margin_left = left;
        s.margin_right = right;
        s.margin_top = top;
        s.margin_bottom = bottom;
        self
    }

    /// Whether the × dismiss affordance is shown (default `true`).
    #[heca_grid_ui_macros::prop]
    pub fn dismissible(mut self, on: bool) -> Self {
        self.dismissible = on;
        self.sync_dismiss();
        self
    }

    /// **Show a countdown bar that depletes over the toast's lifetime** (default `false`).
    ///
    /// A hairline along the card's bottom edge that empties as the timer runs down, so a timed
    /// toast shows how long it has left. It needs a [`countdown`](Toast::countdown) span to run
    /// over; with none (a sticky toast) the card shows no bar even when this is on. While the stack
    /// is held still under the pointer (see [`countdown_paused`](Toast::countdown_paused)) the bar
    /// pauses with the deadline.
    #[heca_grid_ui_macros::prop]
    pub fn progress(mut self, on: bool) -> Self {
        self.progress = on;
        self
    }

    /// **The lifetime the countdown bar depletes over.** Set by the host from its auto-dismiss
    /// duration; unset means no timer, so no bar. Data, not a live clock — the host owns the timer
    /// and the bar animates locally over this span, pausing while the stack is held still.
    #[heca_grid_ui_macros::host_only(
        "a lifetime span the host supplies, not a value static data carries"
    )]
    pub fn countdown(mut self, lifetime: Duration) -> Self {
        self.countdown_secs = Some(lifetime.as_secs_f32().max(0.0));
        self
    }

    /// **Bind the hold-still signal** the stack reports hover into, so the bar freezes with the
    /// deadline while the pointer rests on a card and resumes when it leaves.
    #[heca_grid_ui_macros::host_only("bound to a live host signal, which static data cannot drive")]
    pub fn countdown_paused(mut self, paused: Signal<bool>) -> Self {
        self.countdown_paused = Some(paused);
        self
    }

    /// The bar's current fill fraction (`1.0` full → `0.0` empty), or `None` when there is no bar
    /// to draw (off, or no lifetime).
    fn countdown_fraction(&self) -> Option<f32> {
        let total = self.countdown_secs?;
        if !self.progress {
            return None;
        }
        if total <= 0.0 {
            return Some(0.0);
        }
        Some((1.0 - self.countdown_elapsed / total).clamp(0.0, 1.0))
    }

    /// Whether the countdown is held still — the pointer is resting on the stack.
    /// Is the countdown bar draining now — shown, timed, with time left, not held under the pointer?
    fn countdown_running(&self) -> bool {
        self.countdown_secs.is_some_and(|total| {
            self.progress && total > 0.0 && !self.countdown_held() && self.countdown_elapsed < total
        })
    }

    fn countdown_held(&self) -> bool {
        self.countdown_paused
            .map(|p| p.get_untracked())
            .unwrap_or(false)
    }

    /// Set the callback fired when the × is clicked. The host removes the toast.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self.sync_dismiss();
        self
    }

    /// The most lines the title and the `body_text` may each take; text that needs more ends with
    /// `…`. Unset, they take as many as they need. A host reads this from config
    /// (`[settings.notification_system] max_lines`) — the card holds no number of its own.
    #[heca_grid_ui_macros::prop]
    pub fn max_lines(self, n: usize) -> Self {
        self.max_lines.set(Some(n.max(1)));
        self
    }

    /// The line-cap signal shared by the title and the `body_text` (set it to change the cap live).
    pub fn max_lines_signal(&self) -> Signal<Option<usize>> {
        self.max_lines
    }

    /// The title text signal (set it to update reactively).
    pub fn title_signal(&self) -> Signal<String> {
        self.title
    }

    /// Whether it starts on screen. Order-independent with
    /// [`animation`](Toast::animation), exactly as an `Overlay`'s is.
    #[heca_grid_ui_macros::prop]
    pub fn default_open(mut self, open: bool) -> Self {
        self.base.open.set(open);
        self.base.presence.assume_open(open);
        self
    }

    /// **The open-state signal a host binds.** Flipping it is the same act as calling
    /// [`show`](Component::show) / [`close`](Toast::close) — the arrival or the exit plays either
    /// way — so a host that keeps its state in signals drives the card without holding it.
    pub fn open_signal(&self) -> Signal<bool> {
        self.base.open
    }

    /// **How it arrives and leaves** — `Animation::Fade`, `ZoomFade`, or one of your own. Undeclared
    /// it cuts: on screen the frame it opens, gone the frame it hides.
    #[heca_grid_ui_macros::host_only(
        "an animation is a behaviour object, not a value static data carries"
    )]
    pub fn animation(mut self, animation: crate::animation::Animation) -> Self {
        self.base.presence.set_animation(animation.build());
        self
    }

    /// **Put it on screen.** With an animation declared it plays; already up, nothing happens; on
    /// its way out, it turns back from where it is.
    pub fn show(&mut self) {
        self.base.presence.enter();
        self.base.open.set(true);
    }

    /// **Dismiss it.** With an animation the card stays laid out, inert, until the gesture has
    /// played out — which is what lets a host drop it from a list only once it has actually gone.
    pub fn close(&mut self) {
        self.base.presence.leave();
        self.base.open.set(false);
    }

    /// Open it if it is closed, dismiss it if it is open.
    pub fn toggle(&mut self) {
        match self.base.presence.is_open() {
            true => self.close(),
            false => self.show(),
        }
    }

    /// Whether it is on screen — **including while it is leaving**, which is when it is still drawn
    /// and no longer interactive.
    pub fn is_showing(&self) -> bool {
        self.base.presence.is_open() || self.base.presence.is_leaving()
    }

    /// The text column, by name.
    fn column_mut(&mut self) -> Option<&mut Base> {
        self.base.child_in_area(COLUMN_AREA).map(|c| c.base_mut())
    }

    /// Rebuild the leading icon slot. The glyph is the card's own or the severity's; hiding it
    /// leaves an empty slot, which takes no width and no gap.
    fn sync_icon(&mut self) {
        let glyph = self.icon.unwrap_or_else(|| self.severity.default_glyph());
        let icon = if self.show_icon {
            crate::WidgetModel::new(Icon::new(glyph).size(crate::style::SizeToken::theme(
                crate::measure!(widgets.toast.icon_size),
            )))
        } else {
            crate::WidgetModel::new(Flex::empty())
        };
        set_part(&mut self.base, ICON_AREA, icon);
    }

    /// Rebuild the × slot — **a real [`IconButton`]**, so its hover frame, its
    /// press flash and its focus ring are its own. The card used to paint that face and read the
    /// child's hover state to decide how bright it was; a control already knows.
    fn sync_dismiss(&mut self) {
        let dismiss_part = if self.dismissible {
            let dismiss = self.on_dismiss.clone();
            // The × rests quiet in the muted token and lights up on its own.
            crate::WidgetModel::new(
                IconButton::new(Icon::new(Glyph::Close))
                    .content_tone(crate::Tone::Muted)
                    .on_click(move |_| {
                        if let Some(f) = &dismiss {
                            f();
                        }
                    }),
            )
        } else {
            crate::WidgetModel::new(Flex::empty())
        };
        set_part(&mut self.base, DISMISS_AREA, dismiss_part);
    }
}

impl Component for Toast {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// Focusable when the card itself is clickable (Enter/Space activates it).
    ///
    /// **The card's height is the engine's answer, not a sum written here.** It hugs its content:
    /// a body line or an action row makes it taller because those children exist, not because a
    /// formula was updated to account for them.
    /// **A closed card takes no space.** Not merely invisible: an inline card in a sidebar
    /// collapses rather than leaving a hole where it used to be. It stays laid out while it is
    /// *leaving*, which is what gives the exit something to play over.
    fn remeasure(&mut self) {
        self.base.set_hidden(!self.is_showing());
    }

    /// This surface's arrival and exit — what a host drives, and what it carries across a rebuild.
    fn show(&mut self) {
        Toast::show(self);
    }

    fn close(&mut self) {
        Toast::close(self);
    }

    /// **The card and what it holds, through the arrival/exit frame together** — so a fade or a
    /// zoom takes the whole card, chrome and content, rather than half of it.
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        let (surface, muted, card_radius, toast_tint) = {
            let t = cx.theme();
            (
                t.colors.surface,
                t.colors.muted,
                self.base.corner(t),
                t.colors.interaction.toast_tint,
            )
        };
        // The severity says which token; the token is read from the theme in front of us, so a
        // reload re-tones a card that is already on screen.
        let tone = self.severity.as_tone().resolve(cx.theme());
        let b = self.base.bounds;

        // Surface: severity-tinted fill + the shared Pane/DockFrame corner-bracket
        // reticle frame (GridCN fidelity — same as the Modal panel, #79). The theme
        // rest glow (`PaintCx::rest_glow`) keeps toasts scaling with `glow_size`
        // — in the THEME glow color, not the severity tone: the bracket
        // frame is always accent, and a danger-red halo under a blue frame blends
        // to a muddy purple fringe (user-reported).
        let glow = cx
            .rest_glow(metrics().toast.glow_radius.resolve(self.base.font) * metrics().toast.glow);
        let frame = self.base.presence.frame();
        frame.apply(cx, b.loc, |cx| {
            cx.rect(
                b,
                surface.lerp(tone, toast_tint as f32 / 255.0),
                None,
                card_radius,
                glow,
            );
            cx.bracket_frame(&self.base, b);

            // **Everything else is published, not painted.** The severity reaches the content as an
            // inherited colour and the controls as an inherited tone, so the icon, the title, the
            // actions and the × all take the card's hue without the card drawing any of them — and a
            // control's hover, press and focus ring are its own, which is what they are for. The
            // body's slot and the × say they are secondary themselves.
            cx.with_accent(tone, |cx| cx.with_content_color(tone, children));

            // Countdown bar: a thin capsule **inside** the card, near the bottom, that empties as
            // the timer runs down. It floats within the card's padding — inset from the rounded
            // corners on the sides and lifted off the bottom edge by the same margin — so it reads
            // as part of the toast's content, not a strip laid over its border. A pill (fully
            // rounded ends); the fill's leading edge is the countdown's front.
            if let Some(frac) = self.countdown_fraction() {
                let h = metrics().toast.progress_height.resolve(self.base.font) as f64;
                let m = card_radius as f64;
                let x = b.loc.x + m;
                let full = (b.size.w - m * 2.0).max(0.0);
                let y = b.loc.y + b.size.h - m - h;
                let r = metrics().toast.progress_height.resolve(self.base.font) / 2.0;
                let bar = |cx: &mut PaintCx, w: f64, c: crate::color::Color| {
                    cx.rect(
                        Rectangle::new(Point::new(x, y), Size::new(w, h)),
                        c,
                        None,
                        r,
                        None,
                    );
                };
                bar(cx, full, muted);
                if frac > 0.0 {
                    bar(cx, full * frac as f64, tone);
                }
            }
        });
    }

    /// A clicked card is a control: one keyboard stop, and a click on its action button or × is
    /// theirs, never also the card's.
    fn is_control(&self) -> bool {
        true
    }

    /// But not one click target: the action button and the × are children and take their own
    /// press.
    fn takes_whole_press(&self) -> bool {
        false
    }

    /// The bar's next step, as a timed wake, beside what the card's own feedback and children ask.
    // syntax-ok: kept until this widget follows its values through the library
    fn own_redraw(&self) -> Option<f32> {
        self.countdown_running().then(|| {
            let total = self.countdown_secs.unwrap_or_default();
            let left = (total - self.countdown_elapsed).max(0.0);
            (total / metrics().toast.countdown_steps)
                .min(left)
                .max(f32::EPSILON)
        })
    }

    // syntax-ok: kept until this widget follows its values through the library
    fn advance(&mut self, dt: f32) -> bool {
        // Drain the countdown bar, unless it is held still under the pointer. **It does not keep
        // the frame loop going**: the bar moves in `widgets.toast.countdown_steps` steps, each on a timed wake
        // (`next_redraw`) — a few frames a second instead of every frame. Fifty toasts used to
        // hold the whole window at 60 frames a second until the last bar emptied.
        if self.countdown_running() {
            let total = self.countdown_secs.unwrap_or_default();
            self.countdown_elapsed = (self.countdown_elapsed + dt).min(total);
            self.base.mark_needs_paint();
        }
        false
    }
}

impl Toast {
    /// **What its severity declares on its base**: the tone of its focus ring, so the ring is the
    /// card's hue shifted for contrast, as its frame and content are.
    fn declare_severity(mut self) -> Self {
        self.base = self.base.focus_ring_tone(Some(self.severity.as_tone()));
        self
    }
}

impl LayoutExt for Toast {}

#[cfg(test)]
mod countdown_tests {
    use super::*;
    use crate::component::FrameWalk as _;
    use heca_reactive::signal;

    #[test]
    fn a_timed_toast_depletes_its_bar_and_a_sticky_one_shows_none() {
        // Progress off by default: no bar even with a lifetime.
        let off = Toast::info("x").countdown(Duration::from_secs(4));
        assert_eq!(off.countdown_fraction(), None, "off by default");

        // Progress on + a lifetime: full at the start, draining as time passes.
        let mut t = Toast::info("x")
            .progress(true)
            .countdown(Duration::from_secs(4));
        assert_eq!(t.countdown_fraction(), Some(1.0));
        t.tick(2.0);
        let half = t.countdown_fraction().expect("a bar");
        assert!(
            (half - 0.5).abs() < 0.05,
            "about half after half its life: {half}"
        );
        t.tick(2.0);
        assert_eq!(t.countdown_fraction(), Some(0.0), "empty at the end");

        // Progress on but no lifetime (a sticky card): no bar.
        let sticky = Toast::info("x").progress(true);
        assert_eq!(sticky.countdown_fraction(), None, "no span, no bar");
    }

    /// **The bar does not keep the window drawing**: a draining bar asks for no continuous frames
    /// (`tick` says nothing is animating) — it asks for a timed wake a step away instead, a small
    /// part of its life. Held under the pointer or empty, it asks for nothing.
    #[test]
    fn the_bar_drains_on_timed_wakes_not_every_frame() {
        let paused = signal(false);
        let mut t = Toast::info("x")
            .progress(true)
            .countdown(Duration::from_secs(4))
            .countdown_paused(paused);
        assert!(!t.tick(0.016), "draining is not a continuous animation");
        let step = t.next_redraw().expect("a timed wake while it drains");
        assert!(
            step > 0.05 && step <= 4.0 / metrics().toast.countdown_steps + 1e-3,
            "a step away: {step}"
        );
        paused.set(true);
        assert_eq!(t.next_redraw(), None, "held: no wake");
        paused.set(false);
        t.tick(4.0);
        assert_eq!(t.next_redraw(), None, "empty: no wake");
    }

    #[test]
    fn the_bar_holds_still_while_the_pointer_rests_on_the_stack() {
        let paused = signal(false);
        let mut t = Toast::info("x")
            .progress(true)
            .countdown(Duration::from_secs(4))
            .countdown_paused(paused);
        t.tick(1.0);
        let before = t.countdown_fraction().unwrap();
        paused.set(true);
        t.tick(2.0); // held: no drain
        assert_eq!(t.countdown_fraction().unwrap(), before, "frozen while held");
        paused.set(false);
        t.tick(1.0); // resumes
        assert!(
            t.countdown_fraction().unwrap() < before,
            "resumes draining after release"
        );
    }
}

#[cfg(test)]
mod open_signal_tests {
    use super::*;
    use crate::component::FrameWalk as _;

    /// **A host flipping the open signal dismisses and brings back the card**, as `close` and
    /// `show` do — in the frame after the flip, with no step reading the signal in between.
    #[test]
    fn the_open_signal_is_as_good_as_a_call() {
        let mut toast = Toast::info("saved").animation(crate::animation::Animation::None);
        let open = toast.open_signal();
        // Nothing follows its flag before it is laid out: a card on screen has been.
        crate::layout::LayoutEngine::new()
            .compute(&mut toast, heca_core::layout::Size::new(400.0, 200.0));
        toast.tick(0.0);
        open.set(false);
        toast.tick(0.0);
        assert!(
            !toast.base().presence.is_open(),
            "a host's false dismisses it"
        );
        open.set(true);
        toast.tick(0.0);
        assert!(
            toast.base().presence.is_open(),
            "and its true brings it back"
        );
    }
}

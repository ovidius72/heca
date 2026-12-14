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
use crate::builders::{EventExt, LayoutExt, Parent, PlaceExt, PresenceExt};
use crate::component::{Base, Component, PaintCx};
use crate::component::{Edge, Outline};
use crate::layout::metrics;
use crate::scene::TextAlign;
use crate::style::SpaceExt as _;
use crate::style::{Align, Direction, Length, Space, Spacing, WidgetSize};
use crate::theme::FrameStyle;
use crate::widgets::{Flex, Glyph, Icon, IconButton, Label};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, SignalWith as _, signal};
use std::rc::Rc;
use std::time::Duration;

// Per-widget glow, intended: this widget's own measure, still scaled by `glow_size`.

/// The card's parts, found by name: the leading icon, the text column and the × — and, within the
/// column, the title, the body and the actions.
const ICON_AREA: &str = "icon";
const COLUMN_AREA: &str = "column";
const DISMISS_AREA: &str = "dismiss";

/// Within the column: the title, then the body and the actions a builder fills.
const TITLE_AREA: &str = "title";
const BODY_AREA: &str = "body";
const ACTION_AREA: &str = "action";
/// The slots a caller fills, by name: the body holds one thing, the actions any number.
const BODY_SLOT: &str = "body";
const ACTIONS_SLOT: &str = "actions";

/// What the × does, said by [`on_dismiss`](Toast::on_dismiss) and read when it is pressed.
type DismissSlot = Rc<std::cell::RefCell<Option<Rc<dyn Fn()>>>>;

/// A compact notification card. Presentation only — the host owns lifecycle.
pub struct Toast {
    base: Base,
    /// Its hue and its default leading glyph.
    severity: Signal<ToastSeverity>,
    /// Leading glyph; `None` takes the severity's.
    icon: Signal<Option<Glyph>>,
    /// Whether the leading icon is shown.
    show_icon: Signal<bool>,
    /// The line cap the title and `body_text` labels share.
    max_lines: Signal<Option<usize>>,
    /// Whether a part has been filled — an empty one is hidden, so it costs neither space nor a
    /// gap.
    has_body: Signal<bool>,
    has_actions: Signal<bool>,
    /// Whether the × dismiss affordance is shown (default `true`).
    dismissible: Signal<bool>,
    /// What the × does — said by [`on_dismiss`](Toast::on_dismiss), read when it is pressed.
    on_dismiss: DismissSlot,
    /// **Show a countdown bar that depletes over the toast's lifetime** (default off). Opt-in, per
    /// [`progress`](Toast::progress): the card draws a hairline that empties as the timer runs
    /// down, so a timed toast shows how long it has left. A sticky toast sets no `countdown` and
    /// shows none even with this on.
    progress: bool,
    /// **How much of its lifetime is left**, `1.0` to `0.0` — the library's stepped cycle over the
    /// lifetime [`countdown`](Toast::countdown) gives (`None`: no timer, so no bar). It moves in
    /// `widgets.toast.countdown_steps` steps, each on a timed wake — a few frames a second, never
    /// every frame: fifty toasts once held the window at 60 frames a second until the last bar
    /// emptied.
    countdown: Option<crate::animation::Cycling<f32>>,
    /// **Hold the bar while the pointer rests on the stack.** The host owns the hover fact (the
    /// stack reports it) and the lifetime freeze that goes with it; the bar reads the same signal
    /// so it stops with the deadline rather than draining under a card the user is reading.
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
    /// The text is fixed or one that changes — the values
    /// [`Label::new`](crate::widgets::Label::new) takes.
    pub fn new(title: impl crate::builders::IntoLive<String>) -> Self {
        let base = Base::new()
            // A clicked card is a control: one keyboard stop — but not one click target: its action
            // button and × are children and take their own press.
            .control(true)
            .whole_press(false)
            .outline(Outline::of(Edge::Theme).style(FrameStyle::Bracketed))
            // A card: the surfaces' corner, not a control's.
            .radius(heca_theme::RadiusToken::theme(crate::measure!(
                border_radius
            )))
            // Its press — a click on the card, or the keyboard's — flashes at its own strength.
            .press_strength(Some(|theme| theme.colors.widgets.toast.flash));
        // The title is a real child, so the card composes like every other widget: the engine
        // lays the three columns out, each paints itself, and the text can be cut by the label's
        // own ellipsis instead of being drawn wherever a computed origin happened to land.
        // **It wraps, never cuts**: a notification is read once and gone, so a path or an error
        // shown as `/opt/example/projects/gleam/tu…` has failed at its one job. The title and the
        // body share one line cap, so a card cannot grow without bound.
        let max_lines = signal(None);
        let title = Label::new(title)
            .text_align(TextAlign::Start)
            .wrap(true)
            .max_lines(max_lines);
        let (severity, icon, show_icon) = (signal(ToastSeverity::Info), signal(None), signal(true));
        let (has_body, has_actions, dismissible) = (signal(false), signal(false), signal(true));
        let on_dismiss: DismissSlot = Rc::default();
        // **Every part is there from the start**, hidden until it has something to show: the
        // builders fill them and say so, and nothing is put in or taken out of the tree by hand.
        let column = Flex::column()
            .grow(1.0)
            .gap(Spacing::S2)
            .child(title.area(TITLE_AREA))
            .child(body_part().area(BODY_AREA).hidden(move || !has_body.get()))
            .child(
                actions_part()
                    .area(ACTION_AREA)
                    .hidden(move || !has_actions.get()),
            )
            .area(COLUMN_AREA);
        // The glyph is the card's own or the severity's.
        let leading = Icon::new(Glyph::Info)
            .glyph(move || icon.get().unwrap_or_else(|| severity.get().default_glyph()))
            .size(crate::style::SizeToken::theme(crate::measure!(
                widgets.toast.icon_size
            )))
            .hidden(move || !show_icon.get())
            .area(ICON_AREA);
        // **A real [`IconButton`]**, so its hover frame, its press flash and its focus ring are its
        // own; it rests quiet in the muted token and lights up on its own.
        let pressed = on_dismiss.clone();
        let close = IconButton::new(Icon::new(Glyph::Close))
            .content_tone(crate::Tone::Muted)
            .on_click(move |_| {
                let dismiss = pressed.borrow().clone();
                if let Some(f) = dismiss {
                    f();
                }
            })
            .hidden(move || !dismissible.get())
            .area(DISMISS_AREA);

        let mut base = base
            // Its focus ring reads in its severity's hue, whatever the severity becomes.
            .focus_ring_tone(Some(ToastSeverity::Info.as_tone()))
            .child([
                crate::WidgetModel::new(leading),
                crate::WidgetModel::new(column),
                crate::WidgetModel::new(close),
            ])
            .single_content_area(BODY_SLOT, BODY_AREA)
            .named_content_area(ACTIONS_SLOT, ACTION_AREA);
        // Its hue is painted from its severity.
        base.repaint_on(severity);
        base.on_change(
            move || severity.get(),
            |toast: &mut Self, severity| toast.base.focus_ring_tone = Some(severity.as_tone()),
        );

        let mut toast = Self {
            base,
            severity,
            icon,
            show_icon,
            max_lines,
            has_body,
            has_actions,
            dismissible,
            on_dismiss,
            progress: false,
            countdown: None,
            countdown_paused: None,
        }
        .direction(Direction::Row)
        // Centre the row's items vertically: the leading icon, the text column and the × line up on
        // their shared middle, so a one-line card reads centred instead of pinned to the top when
        // the × (a larger control) makes the row taller than the text.
        .align(Align::Center)
        // The card's air is steps of the theme's rhythm, so a theme can retune it: the padding is a
        // roomy step, the gap between the icon and the text another.
        .padding(Space::Step(Spacing::S3))
        .gap(Space::Step(Spacing::S3));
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

    /// Set the severity (hue + default leading glyph) — fixed, or a value that changes, followed.
    #[heca_grid_ui_macros::prop]
    pub fn severity(mut self, severity: impl crate::builders::IntoLive<ToastSeverity>) -> Self {
        let severity = severity.into_live();
        // The ring's hue now; a later change reaches it through the card's own follow.
        self.base.focus_ring_tone = Some(severity.now_untracked().as_tone());
        severity.show_in(self.severity, &self.base);
        self
    }

    /// Override the leading glyph — fixed, or a value that changes; `None` is the severity's.
    #[heca_grid_ui_macros::prop]
    pub fn icon(self, glyph: impl crate::builders::IntoLive<Option<Glyph>>) -> Self {
        glyph.into_live().show_in(self.icon, &self.base);
        self.show_icon.set(true);
        self
    }

    /// Hide the leading icon entirely.
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub fn no_icon(self) -> Self {
        self.show_icon.set(false);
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
        self.has_body.set(true);
        self.base
            .fill_content(Some(BODY_SLOT), body.into_component());
        self
    }

    /// Sugar for the common body: small text that wraps onto as many lines as it needs, up to the
    /// card's [`max_lines`](Toast::max_lines). It builds the `Label` the caller would have built,
    /// so there is one code path and not two. The text is fixed or one that changes — the values
    /// [`Label::new`](crate::widgets::Label::new) takes.
    #[heca_grid_ui_macros::prop]
    pub fn body_text(self, body: impl crate::builders::IntoLive<String>) -> Self {
        // **No words, no body**: the part leaves the column, and its gap with it, while the words
        // are empty, and comes back when they arrive.
        let words = signal(String::new());
        body.into_live().show_in(words, &self.base);
        let label = Label::new(words)
            .text_align(TextAlign::Start)
            .wrap(true)
            .max_lines(self.max_lines)
            .size(WidgetSize::Small);
        let has_body = self.has_body;
        let toast = self.body(label);
        crate::builders::LiveValue::live(move || !words.with(String::is_empty))
            .show_in(has_body, &toast.base);
        toast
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
        self.has_actions.set(true);
        self.base
            .fill_content(Some(ACTIONS_SLOT), action.into_component());
        self
    }

    /// Where this card sits in the box that holds it — a corner or an edge, resolved to auto
    /// margins by the engine. Unset, it sits wherever its parent puts it.
    #[heca_grid_ui_macros::prop]
    pub fn position(self, position: ToastPosition) -> Self {
        // The sides that give the card its place take the slack (auto margins); the others none.
        let (left, right, top, bottom) = position.margins();
        let side = |margin: Option<Length>| margin.unwrap_or(Length::ZERO);
        self.margin_left(side(left))
            .margin_right(side(right))
            .margin_top(side(top))
            .margin_bottom(side(bottom))
    }

    /// Whether the × dismiss affordance is shown (default `true`) — fixed, or a value that changes.
    #[heca_grid_ui_macros::prop]
    pub fn dismissible(self, on: impl crate::builders::IntoLive<bool>) -> Self {
        on.into_live().show_in(self.dismissible, &self.base);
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
        let steps = metrics().toast.countdown_steps.max(1.0) as u32;
        let left = self.base.cycle(
            1.0_f32,
            0.0,
            crate::animation::Cycle::new(heca_theme::Motion::Time(lifetime)).easing(
                crate::animation::Easing::Steps(crate::animation::Steps::End(steps)),
            ),
        );
        self.countdown = Some(match self.countdown_paused {
            Some(paused) => left.paused(paused),
            None => left,
        });
        self
    }

    /// **Bind the hold-still signal** the stack reports hover into, so the bar freezes with the
    /// deadline while the pointer rests on a card and resumes when it leaves.
    #[heca_grid_ui_macros::host_only("bound to a live host signal, which static data cannot drive")]
    pub fn countdown_paused(mut self, paused: Signal<bool>) -> Self {
        self.countdown_paused = Some(paused);
        self.countdown = self.countdown.map(|left| left.paused(paused));
        self
    }

    /// The bar's current fill fraction (`1.0` full → `0.0` empty), or `None` when there is no bar
    /// to draw (off, or no lifetime).
    fn countdown_fraction(&self) -> Option<f32> {
        self.countdown
            .filter(|_| self.progress)
            .map(|left| left.get())
    }

    /// Set the callback fired when the × is clicked. The host removes the toast.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_dismiss(self, f: impl Fn() + 'static) -> Self {
        *self.on_dismiss.borrow_mut() = Some(Rc::new(f));
        self
    }

    /// The most lines the title and the `body_text` may each take; text that needs more ends with
    /// `…`. Unset, they take as many as they need. A host reads this from config
    /// (`[settings.notification_system] max_lines`) — the card holds no number of its own.
    /// Fixed, or a value that changes, followed in place.
    #[heca_grid_ui_macros::prop]
    pub fn max_lines(mut self, n: impl crate::builders::IntoLive<usize>) -> Self {
        super::label::line_cap(n).layout_in(self.max_lines, &mut self.base);
        self
    }

    /// Whether it starts on screen. Order-independent with
    /// [`animation`](Toast::animation), exactly as an `Overlay`'s is.
    #[heca_grid_ui_macros::prop]
    pub fn default_open(mut self, open: bool) -> Self {
        self.base.open.set(open);
        self.base.presence.assume_open(open);
        self
    }

    /// **What keeps the card up** — your `Signal<bool>`, or the name of the action that opens it.
    /// Flipping the signal is the same act as calling [`show`](Component::show) /
    /// [`close`](Toast::close) — the arrival or the exit plays either way — and the card writes it
    /// `false` when it is dismissed. The same `.open` every surface takes — see
    /// [`IntoOpen`](crate::builders::IntoOpen).
    #[heca_grid_ui_macros::host_only("a described toast opens through its own `default_open`")]
    pub fn open(self, by: impl crate::builders::IntoOpen) -> Self {
        let own = self.base.open;
        by.into_open().apply(
            own,
            |mut toast: Self, open| {
                toast.base.open = open;
                toast
                    .base
                    .presence
                    .assume_open(heca_reactive::SignalGet::get_untracked(&open));
                toast
            },
            self,
        )
    }

    /// **How it arrives and leaves** — `Animation::Fade`, `ZoomFade`, or one of your own.
    /// Undeclared it cuts: on screen the frame it opens, gone the frame it hides.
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
    /// **The card's height is the engine's answer, not a sum written here.** It hugs its content: a
    /// body line or an action row makes it taller because those children exist, not because a
    /// formula was updated to account for them. **A closed card takes no space.** Not merely
    /// invisible: an inline card in a sidebar collapses rather than leaving a hole where it used to
    /// be. It stays laid out while it is *leaving*, which is what gives the exit something to play
    /// over.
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
        let tone = self.severity.get_untracked().as_tone().resolve(cx.theme());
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
            // actions and the × all take the card's hue without the card drawing any of them — and
            // a control's hover, press and focus ring are its own, which is what they are for. The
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
}

#[cfg(test)]
mod countdown_tests {
    use super::*;
    use crate::component::FrameWalk as _;
    use heca_reactive::signal;

    /// The card laid out and shown its first frame, as a stack shows it: what it moves starts then.
    fn shown(mut toast: Toast) -> Toast {
        crate::testing::frame(&mut toast, Size::new(360.0, 120.0));
        toast
    }

    #[test]
    fn a_timed_toast_depletes_its_bar_and_a_sticky_one_shows_none() {
        // Progress off by default: no bar even with a lifetime.
        let off = Toast::info("x").countdown(Duration::from_secs(4));
        assert_eq!(off.countdown_fraction(), None, "off by default");

        // Progress on + a lifetime: full at the start, draining as time passes.
        let mut t = shown(
            Toast::info("x")
                .progress(true)
                .countdown(Duration::from_secs(4)),
        );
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
        let mut t = shown(
            Toast::info("x")
                .progress(true)
                .countdown(Duration::from_secs(4))
                .countdown_paused(paused),
        );
        assert!(
            !t.tick(crate::testing::FRAME_SECONDS),
            "draining is not a continuous animation"
        );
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
        let mut t = shown(
            Toast::info("x")
                .progress(true)
                .countdown(Duration::from_secs(4))
                .countdown_paused(paused),
        );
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
mod open_tests {
    use super::*;
    use crate::component::FrameWalk as _;

    /// **A host flipping the open signal dismisses and brings back the card**, as `close` and
    /// `show` do — in the frame after the flip, with no step reading the signal in between.
    #[test]
    fn the_open_signal_is_as_good_as_a_call() {
        let open = heca_reactive::signal(true);
        let mut toast = Toast::info("saved")
            .animation(crate::animation::Animation::None)
            .open(open);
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

/// **The body's part** — read as secondary (CSS `color` on the slot): unstyled text inside inherits
/// the muted token, and a body that says its own colour keeps it.
fn body_part() -> Flex {
    Flex::column().content_tone(crate::Tone::Muted)
}

/// **The actions' part** — a row under the body.
fn actions_part() -> Flex {
    Flex::row()
        .gap(Spacing::S1_5)
        // The row hugs its buttons — a column would otherwise stretch it edge to edge and the
        // actions would read as a banner rather than as things to press.
        .align_self("start")
        // And when the card is too narrow for them all, they take a second line rather than being
        // squeezed to ellipses or laid out past the edge.
        .wrap(true)
        // **One more gap above the actions than between the text lines.** The title and the body
        // are one block of prose; the buttons are a different kind of thing, and sharing the prose
        // spacing read as a third line of text.
        .padding_top(Spacing::S1_5)
        // **A notification's actions are compact controls.** Declared on the row, not on the
        // button, because the size variant cascades: a caller who sizes their own button still
        // wins, which is what keeps the choice theirs.
        .size(WidgetSize::Small)
}

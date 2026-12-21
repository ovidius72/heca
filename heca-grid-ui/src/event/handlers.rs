//! What a handler is given and can say back — [`EventCx`], [`HandlerOutcome`] — and the handlers a
//! widget registers, [`Handlers`].

use super::{DragEvent, Event, EventKind, Handled, Modifiers, PointerEvent};
use heca_core::layout::Point;

/// **What a widget's handlers said about an event**: whether one of them took it, and whether one
/// of them asked the framework not to do its own thing afterwards.
///
/// Two answers rather than one because they are two questions. A widget that stops the walk is
/// saying nobody *else* should see this; a widget that prevents the default is saying the framework
/// should not act on it. Conflating them meant stopping the walk also cancelled a widget's own
/// declared context menu, silently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandlerOutcome {
    pub handled: Handled,
    pub default_prevented: bool,
    /// A handler called [`EventCx::capture_pointer`].
    pub captures_pointer: bool,
    /// The part a handler asked to click, by its area — [`EventCx::click_part`].
    pub clicks_part: Option<&'static str>,
}

impl HandlerOutcome {
    /// Nothing was said: no handler took the event, prevented its default or asked for anything.
    pub const NOTHING: Self = Self {
        handled: Handled::No,
        default_prevented: false,
        captures_pointer: false,
        clicks_part: None,
    };
}

/// What a [`Base`](crate::component::Base) handler is given: the event, and the one lever it has
/// over the walk.
///
/// A handler is not asked to return anything. Most of them do their work and let the event carry
/// on; the ones that own it say so, once, by name — which is the difference between "I did
/// something" and "nobody else should".
pub struct EventCx<'a> {
    event: &'a Event,
    stop: bool,
    prevented: bool,
    capture: bool,
    part: Option<&'static str>,
}

impl<'a> EventCx<'a> {
    /// Wrap `event` for delivery to a handler.
    pub fn new(event: &'a Event) -> Self {
        Self {
            event,
            stop: false,
            prevented: false,
            capture: false,
            part: None,
        }
    }

    /// The event being delivered.
    pub fn event(&self) -> &'a Event {
        self.event
    }

    /// **Do something, by name.** The way a handler acts without a callback handed to it.
    ///
    /// ```ignore
    /// .on_click(|ev| {
    ///     if ev.modifiers().shift { return; }
    ///     ev.dispatch(Intent::new("focus_pane").arg("pane_id", id));
    /// })
    /// ```
    ///
    /// A widget used to be able to act only through a function its host passed in, so every
    /// composition that did anything carried a struct of callbacks — plumbing in the middle of what
    /// should read as a declaration. Naming the action instead means a plugin writes the identical
    /// line, and the act goes through the same gate a keypress does: the same permission rules, and
    /// the same confirmation on anything destructive.
    ///
    /// A no-op until a host installs a sink, so widget code and headless tests can always call it.
    pub fn dispatch(&self, intent: heca_view::Intent) {
        crate::intent::dispatch(intent);
    }

    /// The pointer payload, if this event has one.
    pub fn pointer(&self) -> Option<&PointerEvent> {
        self.event.pointer()
    }

    /// The drag payload, if this event has one.
    pub fn drag(&self) -> Option<&DragEvent> {
        self.event.drag()
    }

    /// Where it happened, for the events that happen somewhere.
    ///
    /// The common read at a call site — `on_right_click(|e| menu_at(e.pos()))` — so it is one call
    /// rather than a match on the payload.
    pub fn pos(&self) -> Option<Point> {
        self.event.position()
    }

    /// The modifiers held when it happened: what the event recorded when it carries a pointer or a
    /// drag, and otherwise what is [held right now](super::modifiers) — a key press with Shift down
    /// says Shift, never "nothing".
    pub fn modifiers(&self) -> Modifiers {
        self.event
            .pointer()
            .map(|p| p.modifiers)
            .or_else(|| self.event.drag().map(|d| d.modifiers))
            .unwrap_or_else(super::modifiers)
    }

    /// **This widget owns the event**: no ancestor sees it, and the widget's own
    /// [`on_event`](crate::component::Component::on_event) does not run.
    ///
    /// The named opt-out, deliberately: the walk used to be capture-first-wins with nothing able to
    /// stop it on purpose or let it continue on purpose, which is how a `Row` swallowed an `Enter`
    /// meant for the list it sits in.
    pub fn stop_propagation(&mut self) {
        self.stop = true;
    }

    /// **Keep the pointer until the button is up — without taking the press.** The browser's
    /// `setPointerCapture`. Called from a [`PointerDown`](crate::event::Event::PointerDown)
    /// handler, it sends this widget every move and the release wherever the pointer goes, and an
    /// [`EdgeScroll`](crate::event::Event::EdgeScroll) every frame while it is outside the widget —
    /// but the press still carries on to everything else, so a window gesture on the same press is
    /// not stolen. A widget that consumes the press captures anyway; this is for one that must not.
    ///
    /// ```ignore
    /// .on(EventKind::PointerDown, |ev| ev.capture_pointer())
    /// .on_edge_scroll(|ev| scroll_by(ev.pointer().and_then(|p| p.delta_pixels)))
    /// ```
    pub fn capture_pointer(&mut self) {
        self.capture = true;
    }

    /// Whether a handler called [`stop_propagation`](Self::stop_propagation).
    pub fn stopped(&self) -> bool {
        self.stop
    }

    /// **Do not do the thing the framework would have done.** The browser's `preventDefault`.
    ///
    /// The only default that exists today is opening the
    /// [`context_menu`](crate::builders::MenuExt::context_menu) a widget declared, on a
    /// right-click. So a widget that wants to answer a right-click *and* show its own menu instead
    /// of the declared one says this, and one that just wants to react says nothing.
    ///
    /// **It is separate from [`stop_propagation`](Self::stop_propagation) because they are
    /// different questions**, and one word doing both was a trap: stopping the walk — to keep
    /// something behind from also reacting — silently switched a widget's own declared menu off,
    /// with nothing failing and no warning. Stopping the walk is about who
    /// *else* sees the event; this is about what happens afterwards.
    pub fn prevent_default(&mut self) {
        self.prevented = true;
    }

    /// Whether a handler called [`prevent_default`](Self::prevent_default).
    pub fn default_prevented(&self) -> bool {
        self.prevented
    }

    /// **Click this widget's part `name`, as a click on it would** — the DOM's
    /// `label.control.click()`, what a `<label>` does for the input it names. The part is the child
    /// placed in the area `name` ([`area`](crate::builders::PlaceExt::area)), found by that name and
    /// never by its position; after this widget's handlers have run, the library clicks it through
    /// the one programmatic click ([`click`](crate::component::click)) — so the part is used exactly
    /// as the mouse would use it: refused while disabled, flashed, bubbled — and it takes the
    /// keyboard, not visibly, as a clicked label focuses its input.
    ///
    /// **Nothing happens when a control already used this click** — a click on the part itself,
    /// rising through this widget, or the forwarded click coming back up — the DOM's rule that a
    /// label does not re-click the control the click came from, so nothing is used twice and
    /// nothing loops. A name with no part is a defect, said loudly: it stops a debug build and every
    /// test, and a release build says so on standard error.
    ///
    /// ```ignore
    /// // a checkbox: its box is the control, and a click on its label clicks the box
    /// Flex::row()
    ///     .child([box_part.area("box"), Label::new("Wrap lines")])
    ///     .on_click(|ev| ev.click_part("box"))
    /// ```
    pub fn click_part(&mut self, name: &'static str) {
        self.part = Some(name);
    }
}

/// One registered handler: a callback that may take the event.
type Handler = Box<dyn FnMut(&mut EventCx<'_>)>;

struct Entry {
    kind: EventKind,
    owner: Option<std::any::TypeId>,
    handler: Handler,
}

/// A widget's registered event handlers, keyed by [`EventKind`].
///
/// Lives behind an `Option<Box<…>>` on [`Base`](crate::component::Base), so a widget that registers none costs one null
/// pointer. Several handlers may share a kind; they run in registration order, and the first to
/// call [`EventCx::stop_propagation`] ends the walk (the rest of *this* widget's handlers for that
/// kind still run — they were registered by the same author, on the same widget).
#[derive(Default)]
pub struct Handlers {
    entries: Vec<Entry>,
}

impl Handlers {
    /// Register `f` for `kind`.
    pub fn add(&mut self, kind: EventKind, f: impl FnMut(&mut EventCx<'_>) + 'static) {
        self.entries.push(Entry {
            kind,
            owner: None,
            handler: Box::new(f),
        });
    }

    pub(crate) fn add_owned<K: 'static>(
        &mut self,
        kind: EventKind,
        f: impl FnMut(&mut EventCx<'_>) + 'static,
    ) {
        self.entries.push(Entry {
            kind,
            owner: Some(std::any::TypeId::of::<K>()),
            handler: Box::new(f),
        });
    }

    /// Remove one framework owner's handlers. Author-supplied handlers are independent of them.
    /// Returns whether there are no handlers left.
    pub(crate) fn remove_owned<K: 'static>(&mut self) -> bool {
        let owner = std::any::TypeId::of::<K>();
        self.entries.retain(|entry| entry.owner != Some(owner));
        self.entries.is_empty()
    }

    pub(crate) fn activates_widget(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.kind.activates_widget())
    }

    pub(crate) fn presses_widget(&self) -> bool {
        self.entries.iter().any(|entry| entry.kind.presses_widget())
    }

    /// Whether anything is registered for `kind` — the cheap check the router makes before
    /// building an event nobody wants.
    pub fn has(&self, kind: EventKind) -> bool {
        self.entries.iter().any(|entry| entry.kind == kind)
    }

    /// Run every handler registered for this event's kind. Returns [`Handled::Yes`] if one of them
    /// stopped propagation.
    pub fn run(&mut self, ev: &Event) -> HandlerOutcome {
        let kind = ev.kind();
        let mut cx = EventCx::new(ev);
        for entry in &mut self.entries {
            if entry.kind == kind {
                (entry.handler)(&mut cx);
            }
        }
        HandlerOutcome {
            handled: if cx.stopped() {
                Handled::Yes
            } else {
                Handled::No
            },
            default_prevented: cx.default_prevented(),
            captures_pointer: cx.capture,
            clicks_part: cx.part,
        }
    }
}

impl std::fmt::Debug for Handlers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kinds: Vec<_> = self.entries.iter().map(|entry| entry.kind).collect();
        f.debug_struct("Handlers").field("kinds", &kinds).finish()
    }
}

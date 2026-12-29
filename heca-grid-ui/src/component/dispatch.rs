//! **Events reaching the tree**: the one walk that delivers them, and the focus path keys take.

use super::*;
use heca_reactive::SignalUpdate as _;

/// Combine two "seconds until next redraw" requests, keeping the sooner one
/// (`None` means "no request").
pub fn soonest_redraw(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, None) => x,
        (None, y) => y,
    }
}

/// Collect the earliest deadline for this widget and its descendants.
pub fn subtree_next_redraw(base: &crate::Base) -> Option<f32> {
    redraw_with_ancestor_tip(base, false, true)
}

fn redraw_with_ancestor_tip(base: &crate::Base, hand_tip_above: bool, shown: bool) -> Option<f32> {
    if base.is_hidden() || !base.visible.get_untracked() {
        return None;
    }
    if shown
        && !base.runs_stepped
        && (base.presence.is_animated() || base.active_runs().any(|run| run.starts_on_mount()))
    {
        return Some(0.);
    }
    // A closed surface can still supply an image to a visible trigger. Tick clears
    // hidden pulses, so only a placement actually painted since then can request a wake.
    let mut soonest = None;
    for run in base.paint_runs() {
        soonest = soonest_redraw(soonest, run.wake());
    }
    if shown {
        soonest = soonest_redraw(soonest, crate::widgets::tooltip::wake(base, hand_tip_above));
        for run in base.active_runs() {
            soonest = soonest_redraw(soonest, run.wake());
        }
    }
    let hand_tip_above = hand_tip_above || (shown && crate::widgets::tooltip::hand_tip_here(base));
    for child in &base.children {
        soonest = soonest_redraw(
            soonest,
            redraw_with_ancestor_tip(child.base(), hand_tip_above, shown && child.is_shown()),
        );
    }
    soonest
}

/// Deliver `ev` to `node` and its subtree. **The only child walk in this library.**
///
/// Three steps, and a widget takes part by implementing at most two of them:
///
/// 1. [`on_event_capture`](Component::on_event_capture) — the widget's chance to take the event
///    away from its own subtree. `Yes` stops here.
/// 2. **the children**, last-added first so the top of the z-order wins. No widget writes this.
/// 3. [`on_event`](Component::on_event) — what the widget does with what nobody below wanted.
///
/// Step 2 is the point. It used to live inside each container's `event`, which meant every
/// container decided, one `match` arm at a time, which kinds of event its children were allowed to
/// see — and a container that only cared about presses silently stranded any child that needed the
/// wheel or a release. That is not a mistake anyone makes on purpose; it is what a hand-written
/// list does over time. Now there is no list.
pub fn dispatch(node: &mut dyn Component, ev: &Event) -> Handled {
    let _window = super::intrinsic::enter_tree(node);
    new_click();
    // Children that follow a value are put in step first, as the layout pass does, so an event
    // reaches the tree its values describe — not the one from the last frame.
    let settle = |node: &mut dyn Component| {
        // Both the root and a newly inserted range can receive input before
        // their first layout. Only walk the tree again when something joined.
        if crate::builders::apply_bound_tree(node) {
            super::lifecycle::mount_tree(node);
        }
    };
    settle(node);
    if super::intrinsic::context().effects.flush() {
        settle(node);
    }
    // An action after a value changed (`on_change`) that is still waiting runs before the event, as
    // a browser has run the last `input` listener before the next key: what the event meets is the
    // tree its values describe.
    super::reaction::run_due_tree(node);
    // **What is held down is remembered here, once.** It is an announcement about the device, so it
    // is recorded before it is passed on and everything else reads it from
    // [`event::modifiers`](crate::event::modifiers) — instead of each widget keeping a private copy
    // of the same broadcast and each pointer call site remembering to attach it.
    if let Event::ModifiersChanged(m) = ev {
        crate::event::remember_modifiers(*m);
    }
    // The raw pointer stream is not delivered: it is resolved, once, and what it *means* is
    // delivered instead — to the widget under the pointer and then up its ancestors.
    if let Event::Raw(raw) = ev {
        return crate::pointer::route(node, raw);
    }
    // **Dropped files go to what they were dropped on**, as a click does: the widget under the
    // point, then up its ancestors. Nothing under it (outside every widget) is nobody's drop.
    if let Event::FilesDropped { pos, .. } = ev {
        let Some(path) = crate::pointer::hit_test(node, *pos) else {
            return Handled::No;
        };
        return deliver_to_path(node, &path, ev);
    }
    deliver(node, ev)
}

/// Deliver an event that carries no position: a key, typed text, a semantic intent, a modifier
/// change, a mount.
///
/// **Keyboard events go to the focused widget and bubble**, exactly as they do in a browser: the
/// walk goes down the ancestor chain of whatever holds focus (each ancestor may take it away in
/// capture), reaches the focus owner, and comes back up through the same chain. Nothing is
/// declared, nothing is forwarded, and a widget that does not hold focus — or contain the thing
/// that does — is not offered the key at all.
///
/// That last clause used to be three separate flags. A container said `routes_own_subtree` to take
/// over the walk, `takes_raw_keys` to be offered keys without focus, and `takes_text_input` to be
/// offered typed text; each was a question about the widget asked so the framework could route,
/// and each had to be answered right by every author. Focus already says all three: a
/// [`FocusScope`](crate::widgets::FocusScope) that does not hold the keyboard is simply not on the
/// path, so it neither hears the key nor has to decline it.
///
/// Everything else still broadcasts — a modifier change is an announcement to the whole tree, and
/// a resolved pointer event a caller delivers by hand carries its own target.
pub fn deliver(node: &mut dyn Component, ev: &Event) -> Handled {
    if is_keyboard(ev) {
        // **Nothing focused, nothing delivered.** A keyboard event with no owner belongs to no
        // widget, and handing it to the tree anyway is the whole family of bugs this replaced: the
        // first row in a list answering an Enter meant for the cursor, an unfocused dock answering
        // an intent aimed at its neighbour. A host that wants a key to reach a surface focuses the
        // surface — which it already does, because that is what the focus ring means.
        crate::focus::settle(node);
        let Some(path) = focus_path(node) else {
            return Handled::No;
        };
        let handled = deliver_to_path(node, &path, ev);
        // Finish focus changes while a closing modal is still mounted. The event
        // keeps its original target; only the next event uses the restored focus.
        crate::focus::settle(node);
        return handled;
    }
    broadcast(node, ev)
}

/// Whether `node` is a control a press can use: it listens to clicks and a use reaches it.
fn is_pressable(node: &dyn Component) -> bool {
    let base = node.base();
    node.base().is_control() && base.activatable && base.usable()
}

/// Press `node`: a real click at its centre, through the same rules a mouse click goes through.
fn press(node: &mut dyn Component) -> Handled {
    new_click();
    let b = node.base().bounds;
    let at = heca_core::layout::Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    let _ = react(
        node,
        &Event::Click(crate::event::PointerEvent::at(at).with_target_bounds(b)),
    );
    Handled::Yes
}

/// **Use the widget as a click would** — the DOM's `el.click()`: a real [`Event::Click`] at its
/// centre, delivered down to it and bubbling back up through the handlers it and its containers
/// registered. Every programmatic press goes through here — a dialog's primary button, a
/// collapsed button in a group's overflow row, Enter on a focused control — so none of them can
/// drift from what the mouse does. `Handled::Yes` when the click was delivered, `Handled::No` when
/// the widget is not something a click uses (nothing listens, or it is disabled).
pub fn click(root: &mut dyn Component, path: &[usize]) -> Handled {
    click_at(root, path)
}

fn click_at(root: &mut dyn Component, path: &[usize]) -> Handled {
    new_click();
    let Some(target) = super::node_at(root, path) else {
        return Handled::No;
    };
    let base = target.base();
    if !base.activatable || !base.usable() {
        return Handled::No;
    }
    let b = base.bounds;
    let at = heca_core::layout::Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    let ev = Event::Click(crate::event::PointerEvent::at(at).with_target_bounds(b));
    // Used, whatever its handlers did with it: the click bubbles on to its containers as a mouse
    // click does, but the key that became it is spent — it must not also reach a dialog's primary.
    let _ = deliver_to_path(root, path, &ev);
    Handled::Yes
}

/// Events that follow keyboard focus rather than the whole tree.
///
/// [`Event::Widget`] is one of them: a semantic intent is what a key **resolved to**, so it belongs
/// to whoever the key would have gone to. Delivering it any wider is how one dock answered for
/// another.
fn is_keyboard(ev: &Event) -> bool {
    matches!(
        ev,
        Event::Key { .. } | Event::TextInput(_) | Event::Widget(_)
    )
}

/// **Does anything in this subtree hold the keyboard?**
///
/// The public form of `focus_path` — a host asking "is this surface the one taking keys" gets the
/// same answer the event walk uses, rather than inventing a predicate beside it. A surface that
/// wants keys holds focus (`Overlay`, `ContextMenu` and `CommandPalette` follow their open signal
/// for it), so an open layer answers `true` by being open.
///
/// Hidden and invisible subtrees are skipped, so a dismissed surface that still carries the focus
/// flag its field had when it closed does not answer `true`.
pub fn holds_keyboard(node: &dyn Component) -> bool {
    focus_path(node).is_some()
}

/// The path from `node` to the widget in it that owns the keyboard, or `None` when nothing in this
/// tree does. See [`focus::holder_path`](crate::focus::holder_path) for how a holder is chosen.
pub(crate) fn focus_path(node: &dyn Component) -> Option<Vec<usize>> {
    crate::focus::holder_path(node)
}

/// Capture down `path`, then handlers and [`on_event`](Component::on_event) back up — the same
/// target-and-bubble walk the pointer uses, for an event whose target is the focus owner.
///
/// An empty path means `node` **is** the target, and the walk turns around there. **A key and typed
/// text never visit its children**: the target is the widget that answers, exactly as it is for the
/// pointer, and the event bubbles back up from it. The difference is only in how each one is found
/// — hit-testing walks to the deepest widget under the cursor, and focus is asserted by the deepest
/// widget that holds it.
///
/// **A [`Event::Widget`] intent is the one exception**: at the target it is offered to the target's
/// subtree, children last-first, before bubbling — an intent is a capability named out loud
/// (`ScrollPageDown`, `Dismiss`), addressed to the focused region, and whichever widget in there
/// owns it answers. A [`Event::Hint`] runs the target's own pick and nothing below it.
pub(crate) fn deliver_to_path(node: &mut dyn Component, path: &[usize], ev: &Event) -> Handled {
    deliver_with_parent(node, path, ev, None)
}

pub(crate) fn deliver_to_root_path(
    node: &mut dyn Component,
    path: &[usize],
    ev: &Event,
) -> Handled {
    deliver_with_parent(node, path, ev, Some(None))
}

fn deliver_with_parent(
    node: &mut dyn Component,
    path: &[usize],
    ev: &Event,
    layout_parent: Option<Option<u64>>,
) -> Handled {
    if let (Some(parent), Some(actual)) = (node.base().layout_parent, layout_parent) {
        parent.set(actual);
    }
    if own_capture(node, ev) == Handled::Yes {
        return Handled::Yes;
    }
    if let Some((head, rest)) = path.split_first() {
        let layout_parent = node
            .base()
            .layout_parent_for_children(layout_parent.flatten())
            .map(Some)
            .or(layout_parent);
        let from_subtree = match node.base_mut().children.get_mut(*head) {
            Some(child) => deliver_with_parent(child.as_mut(), rest, ev, layout_parent),
            None => Handled::No,
        };
        after_subtree(node, ev, from_subtree);
        if from_subtree == Handled::Yes {
            return Handled::Yes;
        }
    } else if matches!(ev, Event::Widget(crate::event::WidgetIntent::Activate))
        && is_pressable(node)
    {
        // **`activate` presses the control that holds the keyboard** — a button, a row — the way a
        // browser's Enter presses a focused `<button>` and not a `<div>`. The keys are the
        // config's (`[keys.widgets] activate`), never written here; and only the control the
        // keyboard is on, never one somewhere inside a focused region, so a dock holding the
        // keyboard leaves `activate` to its own keys.
        return press(node);
    } else if matches!(ev, Event::Widget(_)) {
        // **An intent enters the focused region.** It is not a key — it is what a key *resolved
        // to*, a capability named out loud (`ScrollPageDown`, `Dismiss`), so it is addressed to the
        // focused region and whichever widget in there owns that capability answers. A raw key
        // stops at the owner, which is what keeps the first row in a list from eating an Enter
        // meant for the cursor.
        let mut from_subtree = Handled::No;
        for child in node.base_mut().children.iter_mut().rev() {
            if broadcast(child.as_mut(), ev) == Handled::Yes {
                from_subtree = Handled::Yes;
                break;
            }
        }
        after_subtree(node, ev, from_subtree);
        if from_subtree == Handled::Yes {
            return Handled::Yes;
        }
    } else if matches!(ev, Event::Hint(_)) {
        // **A pick acts on the widget it named, and on nothing else**. This is the
        // target phase, and it is the only place a widget's own declaration runs — what continues
        // up the chain is the *event*, which is the delegation seam.
        //
        // The divergence from a click is deliberate: clicking a child of a clickable box **is**
        // clicking the box, because the pointer is over both, while picking a row is **not**
        // picking the pane that holds it. A pick is nominal, not spatial. Without this, a pickable
        // pane holding pickable rows fires both and you land on the pane — and every such container
        // would hand-write the DOM's `e.target !== e.currentTarget` guard, which is N copies of a
        // rule that belongs here.
        run_pick(node);
    }
    react(node, ev)
}

/// **Do to `node` what picking it means**, in two cases and in this order:
///
/// 1. it **declared** what a pick does ([`BaseFields::hint`](crate::component::BaseFields::hint)) — run that. The override, for a region that
///    answers a pick differently from a click: heca's sidebar row activates the pane and leaves on
///    a click, and stays in the sidebar on a pick.
/// 2. otherwise **act on it as a click would**, because that is what a letter over an ordinary
///    button promises. Delivered as a real [`Event::Click`] at the widget's centre, through the
///    handlers it already registered — never a second path that could drift from what the mouse
///    does.
pub(crate) fn run_pick(node: &mut dyn Component) {
    // Capture can disable the target after delivery began. The scope was decided at collection.
    if !crate::hint::is_addressable(node) {
        return;
    }
    if let Some(hint) = &node.base().hint {
        crate::intent::dispatching_to(node.base().dispatch_to.clone(), || hint.run());
        // A picked control shows it was pressed, as a click on it does.
        if node.base().is_control() {
            node.base_mut().trigger_press();
        }
        return;
    }
    // The centre, so a handler reading the position lands inside the widget it was aimed at.
    let b = node.base().bounds;
    let at = heca_core::layout::Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    let click = Event::Click(crate::event::PointerEvent::at(at).with_target_bounds(b));
    let _ = react(node, &click);
}

thread_local! {
    /// Which kind of use a control already took in the event being delivered — see [`react`]. A
    /// kind, not a yes/no: the second click of a pair arrives as a `Click` and then a
    /// `DoubleClick` in one dispatch, and each is used once.
    static CLICK_TAKEN: std::cell::Cell<Option<crate::event::EventKind>> = const { std::cell::Cell::new(None) };
    /// Whether a part is being clicked for a widget that asked to — see [`click_part`]. A click it
    /// forwards that rises back into a widget asking again is refused, never forwarded twice.
    static FORWARDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While alive, a forwarded click is under way; it ends when this drops, however the click ended.
struct Forwarding;

impl Forwarding {
    fn start() -> Self {
        FORWARDING.with(|f| f.set(true));
        Self
    }
}

impl Drop for Forwarding {
    fn drop(&mut self) {
        FORWARDING.with(|f| f.set(false));
    }
}

/// A new click is about to be delivered: nothing has used it yet.
pub(crate) fn new_click() {
    CLICK_TAKEN.with(|c| c.set(None));
}

/// **A widget answers an event**: its registered handlers, then its own event code.
///
/// **Each use is made by one control.** The innermost control that listens to a click (of any
/// button, or a run of them — [`EventKind::uses_widget`]) uses it and shows it was pressed; the
/// controls around it that listen to the same kind do not, so closing a notification does not also
/// open it. The event still rises: containers that are not controls hear it — a dock focuses
/// itself on any click inside it — and a control that does not listen to that kind lets it through
/// to the one that does. Written here once, so no control stops propagation by hand.
pub(crate) fn react(node: &mut dyn Component, ev: &Event) -> Handled {
    let kind = ev.kind();
    let used = kind.uses_widget()
        && node.base().is_control()
        && node.base().usable()
        && node.base().handlers.as_ref().is_some_and(|h| h.has(kind));
    if used {
        if CLICK_TAKEN.with(std::cell::Cell::get) == Some(kind) {
            return Handled::No;
        }
        CLICK_TAKEN.with(|c| c.set(Some(kind)));
        node.base_mut().trigger_press();
    }
    let said = node.base_mut().run_handlers(ev);
    if let Some(part) = said.clicks_part {
        click_part(node, part);
    }
    if said.handled == Handled::Yes {
        return Handled::Yes;
    }
    own_event(node, ev)
}

/// **Click `node`'s part `name`**, as [`EventCx::click_part`](crate::event::EventCx::click_part)
/// asked: found by its area, clicked through the one programmatic click, given the keyboard —
/// unless a control already used this click.
fn click_part(node: &mut dyn Component, name: &str) {
    if CLICK_TAKEN.with(std::cell::Cell::get).is_some() {
        return;
    }
    // The click being forwarded came back up to a widget forwarding again: the used-click rule
    // above should have stopped it, so it is a defect — said, and refused, never a loop.
    if FORWARDING.with(std::cell::Cell::get) {
        let key = node.base().key.clone().unwrap_or_default();
        crate::defect(format_args!(
            "a forwarded click came back to a widget (key `{key}`) asking to click its part `{name}`"
        ));
        return;
    }
    let Some(at) = node
        .base()
        .children
        .iter()
        .position(|child| child.base().grid_area.as_deref() == Some(name))
    else {
        let key = node.base().key.clone().unwrap_or_default();
        crate::defect(format_args!(
            "a widget (key `{key}`) has no part in the area `{name}` to click"
        ));
        return;
    };
    if let Some(part) = node.base().children.get(at)
        && part.focusable()
    {
        part.base().focus(false);
    }
    let _forwarding = Forwarding::start();
    let _ = click(node, &[at]);
}

/// **What the widget makes of its subtree's answer, as that widget** — a container reporting
/// what happened inside it (a dock frame's fold) sends its action from here, so it takes the
/// container's route like its handlers and its own event code do.
pub(crate) fn after_subtree(node: &mut dyn Component, ev: &Event, handled: Handled) {
    let route = node.base().dispatch_to.clone();
    crate::intent::dispatching_to(route, || node.after_subtree(ev, handled));
}

/// **The widget's own event code, as that widget** — a dispatch it makes there takes its route
/// (`BaseFields::dispatch_to`). Every walk calls a widget through this, so no widget, and no walk,
/// has to remember it.
pub(crate) fn own_event(node: &mut dyn Component, ev: &Event) -> Handled {
    let route = node.base().dispatch_to.clone();
    crate::intent::dispatching_to(route, || node.on_event(ev))
}

/// **The widget's capture code, as that widget** — the way in, before the target. A widget that
/// answers there (a grid choosing the card under its cursor on `Activate`) sends from its own
/// route, like its handlers and its own event code do; without it, what a capture sends fell
/// through to the host with no origin, and a layer's action was refused as an act on the page
/// behind it. Every walk calls a widget's capture through this.
pub(crate) fn own_capture(node: &mut dyn Component, ev: &Event) -> Handled {
    let route = node.base().dispatch_to.clone();
    crate::intent::dispatching_to(route, || node.on_event_capture(ev))
}

/// Capture down, children last-first, bubble up — for the events that are addressed to everything
/// rather than to one widget.
fn broadcast(node: &mut dyn Component, ev: &Event) -> Handled {
    if own_capture(node, ev) == Handled::Yes {
        return Handled::Yes;
    }
    let mut from_subtree = Handled::No;
    for child in node.base_mut().children.iter_mut().rev() {
        if broadcast(child.as_mut(), ev) == Handled::Yes {
            from_subtree = Handled::Yes;
            break;
        }
    }
    after_subtree(node, ev, from_subtree);
    if from_subtree == Handled::Yes {
        return Handled::Yes;
    }
    react(node, ev)
}

/// The first request in [`reveal_requests_in`] — the one a scroll region brings into view.
pub(crate) fn reveal_target_in<'a>(
    children: impl IntoIterator<Item = &'a crate::WidgetModel>,
) -> Option<Rectangle> {
    reveal_requests_in(children).first().map(|(_, rect)| *rect)
}

/// All outstanding requests to be kept in view, deepest first, in tree order: a focused row inside
/// a marked group is the thing to reveal, not the group. A lower-priority request remains the same
/// request when the one before it lets go, so a scroll region must remember it too.
///
/// **An open layer is not looked into.** A `Select`'s list, a dialog, a menu draw over the page,
/// so the row chosen inside one is brought into view by the layer's own scrolling — the page under
/// it does not move to it (`position: fixed` content does not scroll the page in a browser either).
pub(crate) fn reveal_requests_in<'a>(
    children: impl IntoIterator<Item = &'a crate::WidgetModel>,
) -> Vec<(u64, Rectangle)> {
    fn collect(node: &dyn Component, requests: &mut Vec<(u64, Rectangle)>) {
        if node.overlay_active() {
            return;
        }
        for child in &node.base().children {
            collect(child.as_ref(), requests);
        }
        if node.base().wants_visible() {
            requests.push((node.base().focus_id(), node.base().bounds));
        }
    }
    let mut requests = Vec::new();
    for child in children {
        collect(child.as_ref(), &mut requests);
    }
    requests
}

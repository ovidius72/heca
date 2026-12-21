//! **One table between the event names a description binds and the events a native widget
//! listens to** — so a plugin's node reaches every event the native API has, by the same name, and
//! the two cannot drift apart: both functions match exhaustively, so a new event on either side
//! does not compile until it is placed here.

use heca_grid_ui::EventKind;
use heca_view::ViewEvent;

/// The native event a described name listens to. `None` for the names that are not one native
/// event — `press` is a click plus a pick, `change` is a value — which each widget realizes itself.
pub fn native(event: ViewEvent) -> Option<EventKind> {
    use EventKind as K;
    use ViewEvent as V;
    match event {
        V::DoubleClick => Some(K::DoubleClick),
        V::TripleClick => Some(K::TripleClick),
        V::RightClick => Some(K::RightClick),
        V::MiddleClick => Some(K::MiddleClick),
        V::PointerEnter => Some(K::PointerEnter),
        V::PointerLeave => Some(K::PointerLeave),
        V::FocusGained => Some(K::Focus),
        V::FocusLost => Some(K::Blur),
        V::Key => Some(K::Key),
        V::Scroll => Some(K::Scroll),
        V::EdgeScroll => Some(K::EdgeScroll),
        V::DragStart => Some(K::DragStart),
        V::Drag => Some(K::Drag),
        V::DragEnd => Some(K::DragEnd),
        V::DragEnter => Some(K::DragEnter),
        V::DragOver => Some(K::DragOver),
        V::DragLeave => Some(K::DragLeave),
        V::Drop => Some(K::Drop),
        // `press` is a left click, Enter/Space on the focused control and the prefix+/ letter
        // together, so it is not one native event: each widget realizes it.
        V::Press
        | V::Hint
        | V::Change
        | V::Submit
        | V::Toggle
        | V::Dismiss
        | V::Action
        | V::Activate
        | V::Move
        | V::Resize => None,
    }
}

/// The described name of a native event a widget author listens to. `None` for the framework's
/// own plumbing, which no author binds: for example, typed text and the raw pointer stream.
pub fn described(kind: EventKind) -> Option<ViewEvent> {
    use EventKind as K;
    use ViewEvent as V;
    match kind {
        K::DoubleClick => Some(V::DoubleClick),
        K::TripleClick => Some(V::TripleClick),
        K::RightClick => Some(V::RightClick),
        K::MiddleClick => Some(V::MiddleClick),
        K::PointerEnter => Some(V::PointerEnter),
        K::PointerLeave => Some(V::PointerLeave),
        K::Focus => Some(V::FocusGained),
        K::Blur => Some(V::FocusLost),
        K::Key => Some(V::Key),
        K::Scroll => Some(V::Scroll),
        K::EdgeScroll => Some(V::EdgeScroll),
        K::DragStart => Some(V::DragStart),
        K::Drag => Some(V::Drag),
        K::DragEnd => Some(V::DragEnd),
        K::DragEnter => Some(V::DragEnter),
        K::DragOver => Some(V::DragOver),
        K::DragLeave => Some(V::DragLeave),
        K::Drop => Some(V::Drop),
        // A left click is bound as `press`, which is more than this one event.
        K::Click
        | K::TextInput
        | K::FilesDropped
        | K::ModifiersChanged
        | K::Widget
        | K::Hint
        | K::PointerDown
        | K::PointerUp
        | K::PointerMove
        | K::PointerRecheck
        | K::PointerDownOutside
        | K::DragInFlight
        | K::DragSettled => None,
    }
}

/// The native event a node's bound name listens to, if it is one.
pub(crate) fn native_by_name(name: &str) -> Option<EventKind> {
    ViewEvent::ALL
        .iter()
        .find(|event| event.name() == name)
        .and_then(|event| native(*event))
}

fn native_listeners(
    node: &heca_view::ViewNode,
) -> impl Iterator<Item = (EventKind, heca_view::Intent)> + '_ {
    node.events
        .iter()
        .filter_map(|(name, intent)| Some((native_by_name(name)?, intent.clone())))
}

pub(crate) fn bind(
    realized: &mut dyn heca_grid_ui::Component,
    node: &heca_view::ViewNode,
    emit: &crate::IntentEmitter,
) {
    for (kind, intent) in native_listeners(node) {
        let emit = emit.clone();
        heca_grid_ui::builders::listen(realized, kind, move |_| emit(intent.clone()));
    }
    bind_hint(realized, node, emit);
}

fn bind_hint(
    realized: &mut dyn heca_grid_ui::Component,
    node: &heca_view::ViewNode,
    emit: &crate::IntentEmitter,
) {
    // **What a leader-key pick does to this node**, read once here for every kind, like style.
    //
    // Written into the widget's own [`Base::hint`] slot. The native authoring surface is
    // `HintExt::on_hint` — on every widget — and the declarative one is
    // this event. Two authoring models, one slot, and the framework's collector sees no difference
    // between them: that is what makes a described row and a native row equally pickable. A wrapper
    // here would be a second widget in the tree that the description never asked for, sitting
    // between a node and its parent with its own layout.
    //
    // **The intent travels with the closure**, not only inside it: a host cannot ask its policy
    // about an opaque `Fn()`, and a candidate whose action would be refused must not be offered a
    // letter. A plugin's row therefore gets the same filtering heca's own rows do,
    // with nothing extra declared — which is the whole point of one slot.
    if let Some(carrier) = crate::intents::hint_intent(node) {
        let emit = emit.clone();
        let run = carrier.clone();
        realized.base_mut().hint = Some(heca_grid_ui::hint::Hint::of(carrier, move || {
            emit(run.clone())
        }));
    }
}

/// The transparent view root carries declaration listeners. The rendered children
/// own their native handlers independently.
pub(crate) fn bind_view(
    widget: &mut dyn heca_grid_ui::Component,
    node: &heca_view::ViewNode,
    emit: &crate::IntentEmitter,
) {
    heca_grid_ui::builders::bind_view_events(
        widget,
        crate::intents::press_intent(node),
        native_listeners(node),
        emit,
    );
    widget.base_mut().hint = None;
    bind_hint(widget, node, emit);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every name that is a native event comes back to the same name: one table, read both ways.
    #[test]
    fn every_native_name_is_read_back_the_same_way() {
        for event in ViewEvent::ALL {
            if let Some(kind) = native(*event) {
                assert_eq!(described(kind), Some(*event), "{event:?} ↔ {kind:?}");
            }
        }
    }
}

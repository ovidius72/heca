use super::builders::DismissFn;
use super::*;
use crate::builders::{PlaceExt, PresenceExt as _, ToneExt as _};
use crate::widgets::{Flex, Label, Overlay};
use heca_reactive::{Signal, SignalGet};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// **Compose the dialog**: the overlay that owns the layer and the keyboard, over the panel of
/// title, body and actions. A part the dialog does not have is out of the layout: an empty title
/// at once, the body and the action row while nothing is in them.
pub(super) fn surface(
    title: String,
    open: Signal<bool>,
    danger: Signal<bool>,
    (panel_style, primary): (
        &Rc<RefCell<crate::style::Style>>,
        &Rc<RefCell<Option<String>>>,
    ),
    dismissible: &Rc<Cell<bool>>,
    on_dismiss: &DismissFn,
) -> Overlay {
    let untitled = title.is_empty();
    let layout = Flex::column()
        .grow(1.0)
        .gap(DIALOG_GAP)
        .area(LAYOUT_AREA)
        .child(Label::new(title).area(TITLE_AREA).hidden(untitled))
        // The body lays its children out the CSS way: each as wide as the panel (the column's
        // stretch) and the dialog's gap between them. A destructive dialog's words read in danger
        // (CSS `color` on the body): unstyled text inside inherits it.
        .child(
            Flex::column()
                .gap(DIALOG_GAP)
                .area(BODY_AREA)
                .content_tone(move || danger.get().then_some(crate::Tone::Danger))
                // The body is what gives way in a panel too small for it: it grows into the room
                // and cuts what does not fit, so the actions stay inside the panel.
                .grow(1.0)
                .overflow(crate::Overflow::Hidden)
                .hidden_while_empty(true),
        )
        .child(
            Flex::row()
                .gap(DIALOG_BTN_GAP)
                .justify("end")
                .area(ACTIONS_AREA)
                .hidden_while_empty(true)
                .child(Flex::row().area(PRIMARY_AREA).hidden_while_empty(true)),
        );
    let (esc, outside, dismissible) = (on_dismiss.clone(), on_dismiss.clone(), dismissible.clone());
    // **A dialog locks because it is a dialog.** It is asking a question, so nothing behind it is
    // reachable until you answer — the caller never says so, and cannot get it wrong.
    Overlay::new()
        .blocking(true)
        .lock(true)
        // Its controls are a row of buttons: the arrows across it move the keyboard.
        .item_keys(true)
        .panel(panel::DialogPanel::new(
            layout,
            panel_style.clone(),
            primary.clone(),
        ))
        .on_dismiss(move || {
            if let Some(f) = &*esc.borrow() {
                f();
            }
        })
        .on_outside_click(move || {
            if dismissible.get()
                && let Some(f) = &*outside.borrow()
            {
                f();
            }
        })
        .open(open)
}

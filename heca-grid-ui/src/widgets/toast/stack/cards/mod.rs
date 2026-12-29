use super::CardItem;
use crate::builders::{EventExt, LiveValue};
use crate::widgets::{Button, Toast};
use heca_reactive::{Signal, SignalWith};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// **What a card's action button reports** — which toast, and which of its actions by name.
///
/// Named because the shape is what a reader trips over, not the callback: `Rc<dyn Fn(u64, &str)>`
/// says nothing about which number is the toast and which string is the action.
type OnToastAction = Rc<dyn Fn(u64, &str)>;

/// **What a card's × reports** — which toast was dismissed.
type OnToastDismiss = Rc<dyn Fn(u64)>;

/// **What a card is built with** — the stack's callbacks and the signals it shares with the host,
/// written by the builders in any order and read as each card is made.
#[derive(Default)]
pub(super) struct Cards {
    pub(super) max_lines: RefCell<Option<crate::builders::LiveValue<usize>>>,
    pub(super) on_action: RefCell<Option<OnToastAction>>,
    pub(super) on_dismiss: RefCell<Option<OnToastDismiss>>,
    pub(super) hovered: Cell<Option<Signal<bool>>>,
}

impl Cards {
    /// Build a [`Toast`] from a spec, wiring its action/dismiss to the stack's
    /// id-tagged callbacks.
    ///
    /// **The stack does not choose how the action looks.** The spec carries the variant, so the
    /// developer raising a notification decides whether its action reads as primary, secondary or
    /// ghost — and one hardcoded face here cannot be wrong for every caller at once.
    pub(super) fn card(&self, item: Signal<CardItem>) -> Toast {
        // The words, the hue, the icon, the body and the × follow the host's spec, so a card already
        // up shows what its spec says now.
        let action_cb = self.on_action.borrow().clone();
        let id = item.with_untracked(|(s, _)| s.id);
        let mut t = Toast::new(move || item.with(|(s, _)| s.title.clone()))
            .severity(move || item.with(|(s, _)| s.severity))
            .icon(move || item.with(|(s, _)| s.icon))
            .dismissible(move || item.with(|(s, _)| s.dismissible))
            .body_text(move || item.with(|(s, _)| s.body.clone().unwrap_or_default()))
            .follow_countdown(LiveValue::live(move || {
                item.with(|(s, clock)| s.countdown.map(|total| (total, *clock)))
            }))
            .progress(true)
            .action(crate::BoundChildren::keyed(
                move || item.with(|(s, _)| s.actions.clone()),
                |action| action.key.clone(),
                move |action| {
                    let cb = action_cb.clone();
                    Button::from(move || action.with(|a| a.label.clone()))
                        .variant(move || action.with(|a| a.variant))
                        .on_click(move |_| {
                            if let Some(cb) = &cb {
                                // syntax-ok: read on click, not at build; release the borrow before the host callback.
                                let key = action.with_untracked(|a| a.key.clone());
                                cb(id, &key);
                            }
                        })
                },
            ));
        if let Some(max_lines) = &*self.max_lines.borrow() {
            t = t.max_lines(max_lines.clone());
        }
        // A timed toast shows a countdown bar; a sticky one (no `countdown`) shows none. The stack
        // turns the library prop on and hands the bar the stack's hold-still signal, so it freezes
        // with the deadline while the pointer rests on a card.
        if let Some(hovered) = self.hovered.get() {
            t = t.countdown_paused(hovered);
        }
        {
            let cb = self.on_dismiss.borrow().clone();
            t = t.on_dismiss(move || {
                if let Some(f) = &cb {
                    f(id);
                }
            });
        }
        t
    }
}

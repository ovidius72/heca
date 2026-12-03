//! [`Keymap`] — the host-owned, config-populated map from a key chord to the semantic
//! [`WidgetIntent`]s it triggers.
//!
//! This is the single place key→intent resolution lives. A **host** (the heca app, the
//! showcase, a future detached-pane window) builds **one** `Keymap` — the app from the
//! `[keys.widgets]` config table, a config-less host from [`Keymap::with_defaults`] — stores
//! it, and rebuilds it on reload. On each key it resolves the chord to the intent(s) and
//! delivers `Event::Widget(intent)` to the focused/overlay widget (see [`Keymap::dispatch`]).
//!
//! The keymap is **owned by the host, not a global**: `heca-grid-ui` is single-threaded
//! (`Rc`, and live values that belong to the thread that made them), so each window/host owns its own `Keymap` — no shared static that
//! a second window or a detached pane would race or leave uninitialised.
//!
//! A chord may map to **several** intents in a defined order (e.g. `Ctrl+h` →
//! `EditDeleteBack` then `ItemPrevious`); [`dispatch`](Keymap::dispatch) delivers them in
//! order and stops at the first the focused widget consumes, so the overload disambiguates by
//! focus. Text-edit intents are bound first so a focused `Input` wins (field-first).

use crate::component::{Event, GridKey, Handled, Modifiers, WidgetIntent};
use std::collections::HashMap;

/// A key + modifier chord (renderer-agnostic). Letter keys are stored lowercase so
/// `Ctrl+h` and `Ctrl+H` resolve the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyChord {
    /// The (normalised) key.
    pub key: GridKey,
    /// Held modifiers.
    pub mods: Modifiers,
}

impl KeyChord {
    /// A chord from a key + modifiers (letters normalised to lowercase).
    pub fn new(key: GridKey, mods: Modifiers) -> Self {
        let key = match key {
            GridKey::Char(c) => GridKey::Char(c.to_ascii_lowercase()),
            other => other,
        };
        Self { key, mods }
    }
}

/// **One key press, as a surface has it**: the key, the text it committed (if any), and the
/// modifiers held. What [`Keymap::deliver_press`] turns into events.
///
/// The text is the platform's, not something derived from the key: `Shift+2` is
/// [`GridKey::Char('2')`](GridKey) here and `"@"` there, and only the platform knows which.
#[derive(Debug, Clone)]
pub struct KeyPress {
    /// The key itself — what a shortcut, a quick-pick letter or a caret motion reads.
    pub key: GridKey,
    /// The text the press committed, if it committed any. `None` for a bare `F5` or an arrow.
    pub text: Option<String>,
    /// The modifiers held.
    pub mods: Modifiers,
}

/// Host-owned map: a key chord → the [`WidgetIntent`]s it triggers, in delivery order.
#[derive(Clone, Debug, Default)]
pub struct Keymap {
    map: HashMap<KeyChord, Vec<WidgetIntent>>,
}

impl Keymap {
    /// An empty keymap — bind into it from config, or start from [`with_defaults`](Keymap::with_defaults).
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind `intent` to a chord. Appended, so a chord can trigger several intents; the
    /// **first bound is tried first** (bind edit intents before nav so a focused field wins).
    pub fn bind(&mut self, key: GridKey, mods: Modifiers, intent: WidgetIntent) {
        self.map
            .entry(KeyChord::new(key, mods))
            .or_default()
            .push(intent);
    }

    /// The intents a key + modifiers resolves to (in delivery order); empty if unbound.
    pub fn resolve(&self, key: GridKey, mods: Modifiers) -> &[WidgetIntent] {
        self.map
            .get(&KeyChord::new(key, mods))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Deliver a key to the focused widget **field-first**, then as semantic intents:
    ///
    /// 1. the raw `Event::Key` — so a focused widget's own keys (an `Input`'s typing / caret
    ///    motion / Backspace, a menu's quick-pick letter) are never stolen by a semantic intent
    ///    bound to the same chord (e.g. `←` moves an Input's caret rather than navigating);
    /// 2. then each `Event::Widget(intent)` the chord resolves to, in order (edit intents before
    ///    the nav overload), stopping at the first the widget consumes.
    ///
    /// Returns whether anything consumed the key. `deliver` is the host's target — a focused
    /// component, or an overlay's root (which forwards field-first to its own focused child).
    /// **Deliver a whole key press.** The one call a surface makes, and the only place the order
    /// is written: the text it committed, then the key, then the intents the key resolves to.
    ///
    /// A surface has two facts from the platform — the key, and the text it produced — and turning
    /// them into events is not a decision each surface should make privately. heca's app and its
    /// showcase each wrote this sequence out by hand, and the showcase's copy simply had no
    /// `TextInput` step: the identical [`CommandPalette`](crate::widgets::CommandPalette) typed in
    /// one surface and was deaf in the other, and nothing in either one was wrong to look at
    /// **A component author mounts a widget in a surface and types into it. This is why they never
    /// learn any of this.**
    ///
    /// `deliver` is the surface's target — a mounted tree, or an open layer's root.
    pub fn deliver_press(
        &self,
        press: &KeyPress,
        mut deliver: impl FnMut(&Event) -> Handled,
    ) -> Handled {
        // Typed text first, **as text**: the character the platform actually produced, case and
        // shifted symbols intact. A field types from this and from nothing else, so nothing has to
        // reconstruct a character from a chord.
        if let Some(text) = crate::event::typed_text(press.text.as_deref(), press.mods)
            && deliver(&Event::TextInput(text)) == Handled::Yes
        {
            return Handled::Yes;
        }
        self.dispatch(press.key, press.mods, deliver)
    }

    /// The other half of a keystroke: the key came **up**.
    ///
    /// A release is only ever the key itself — **no text and no intents**. Text is committed once,
    /// on the way down, and an intent is what a *press* resolved to, so resolving one again here
    /// would fire every `Activate` and `Dismiss` twice.
    ///
    /// A surface must deliver this as well as [`deliver_press`](Keymap::deliver_press), or
    /// [`on_key_up`](crate::builders::EventExt::on_key_up) is a builder that can never fire —
    /// which is exactly what heca's own window loop used to do: it returned at
    /// `event.state != Pressed`, so a widget's release handler was dead in the real app while a
    /// headless test that dispatched both halves passed.
    pub fn deliver_release(
        &self,
        key: crate::event::GridKey,
        mut deliver: impl FnMut(&Event) -> Handled,
    ) -> Handled {
        deliver(&Event::Key {
            key,
            pressed: false,
        })
    }

    pub fn dispatch(
        &self,
        key: GridKey,
        mods: Modifiers,
        mut deliver: impl FnMut(&Event) -> Handled,
    ) -> Handled {
        // A `Ctrl`/`Alt`/`Cmd`-modified key is a *command*, never typing or a quick-pick letter
        // (an `Event::Key` carries no modifiers, so a widget can't tell `Ctrl+j` from `j` — a menu
        // would eat `Ctrl+j` as the quick-pick `j`). So:
        //   • unmodified  → **field-first**: raw key first (typing / caret / quick-pick win), then
        //     the resolved intents;
        //   • modified    → intents first (the command), then the raw key as a fallback (e.g.
        //     `Ctrl+Arrow` word/line motion in an `Input`, which has no bound intent).
        // (`Shift` is not a command modifier — Shift+Tab and capital quick-pick letters stay raw.)
        let command = mods.ctrl || mods.alt || mods.meta;
        if !command && deliver(&Event::Key { key, pressed: true }) == Handled::Yes {
            return Handled::Yes;
        }
        for intent in self.resolve(key, mods) {
            if deliver(&Event::Widget(*intent)) == Handled::Yes {
                return Handled::Yes;
            }
        }
        if command {
            return deliver(&Event::Key { key, pressed: true });
        }
        Handled::No
    }

    /// The built-in, vim-friendly default bindings — for a host with no config file (the
    /// showcase). The heca app builds its own from `[keys.widgets]` instead.
    ///
    /// Horizontal `Item*` = ←/→, `Ctrl+h`/`Ctrl+l`, Tab/Shift+Tab. Vertical `Menu*` = ↑/↓,
    /// `Ctrl+k`/`Ctrl+j`. Shared `Activate` = Enter, `Dismiss` = Esc. Edits = `Ctrl+h`
    /// (delete back, bound before its `ItemPrevious` overload), `Ctrl+u`, `Ctrl+a`/`Cmd+a`.
    pub fn with_defaults() -> Self {
        use GridKey::*;
        use WidgetIntent::*;
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        let meta = Modifiers {
            meta: true,
            ..Default::default()
        };
        let none = Modifiers::default();

        let mut km = Keymap::new();
        // Text edits first — so a focused Input consumes `Ctrl+h` as delete before its
        // `ItemPrevious` overload is offered.
        km.bind(Char('h'), ctrl, EditDeleteBack);
        km.bind(Char('u'), ctrl, EditDeleteToLineStart);
        km.bind(Char('a'), ctrl, EditSelectAll);
        km.bind(Char('a'), meta, EditSelectAll);
        km.bind(
            Backspace,
            Modifiers {
                meta: true,
                shift: true,
                ..Default::default()
            },
            ClearInput,
        );
        km.bind(
            Backspace,
            Modifiers {
                ctrl: true,
                shift: true,
                ..Default::default()
            },
            ClearInput,
        );
        // Horizontal navigation. An unconsumed Tab continues normal focus traversal;
        // completion-capable widgets may consume its Complete intent instead.
        km.bind(ArrowLeft, none, ItemPrevious);
        km.bind(ArrowRight, none, ItemNext);
        km.bind(Char('h'), ctrl, ItemPrevious);
        km.bind(Char('l'), ctrl, ItemNext);
        // Vertical navigation (up/down).
        km.bind(ArrowUp, none, MenuUp);
        km.bind(ArrowDown, none, MenuDown);
        km.bind(Tab, none, Complete);
        km.bind(Char('k'), ctrl, MenuUp);
        km.bind(Char('j'), ctrl, MenuDown);
        // Shared.
        // The same two keys heca ships under `[keys.widgets] activate`.
        km.bind(Enter, none, Activate);
        km.bind(Space, none, Activate);
        km.bind(Escape, none, Dismiss);
        km
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bindings_resolve_by_axis() {
        let km = Keymap::with_defaults();
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        let none = Modifiers::default();
        // Horizontal = item_*, vertical = menu_*.
        assert_eq!(
            km.resolve(GridKey::ArrowRight, none),
            &[WidgetIntent::ItemNext]
        );
        assert_eq!(
            km.resolve(GridKey::Char('l'), ctrl),
            &[WidgetIntent::ItemNext]
        );
        assert_eq!(
            km.resolve(GridKey::ArrowDown, none),
            &[WidgetIntent::MenuDown]
        );
        assert_eq!(
            km.resolve(GridKey::Char('j'), ctrl),
            &[WidgetIntent::MenuDown]
        );
        assert_eq!(
            km.resolve(GridKey::Char('k'), ctrl),
            &[WidgetIntent::MenuUp]
        );
    }

    #[test]
    fn ctrl_h_offers_edit_before_nav() {
        // The overload: Ctrl+h is delete-back first (a focused Input wins), then ItemPrevious.
        let km = Keymap::with_defaults();
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        assert_eq!(
            km.resolve(GridKey::Char('h'), ctrl),
            &[WidgetIntent::EditDeleteBack, WidgetIntent::ItemPrevious],
        );
    }

    #[test]
    fn letter_case_is_normalised() {
        let mut km = Keymap::new();
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        km.bind(GridKey::Char('H'), ctrl, WidgetIntent::ItemPrevious);
        assert_eq!(
            km.resolve(GridKey::Char('h'), ctrl),
            &[WidgetIntent::ItemPrevious]
        );
    }

    #[test]
    fn dispatch_modified_key_offers_intents_before_raw() {
        use std::cell::RefCell;
        let km = Keymap::with_defaults();
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        // Ctrl+h is a COMMAND: intents are offered first (so a menu never eats it as the
        // quick-pick letter `h`). A widget consuming ItemPrevious (like Tabs) sees the edit intent
        // (ignored) then the nav intent (consumed); the raw key is never reached.
        let seen = RefCell::new(Vec::new());
        let handled = km.dispatch(GridKey::Char('h'), ctrl, |ev| {
            seen.borrow_mut().push(ev.clone());
            if *ev == Event::Widget(WidgetIntent::ItemPrevious) {
                Handled::Yes
            } else {
                Handled::No
            }
        });
        assert_eq!(handled, Handled::Yes);
        assert_eq!(
            *seen.borrow(),
            vec![
                Event::Widget(WidgetIntent::EditDeleteBack),
                Event::Widget(WidgetIntent::ItemPrevious),
            ],
            "modified key: intents offered first, nav consumed, raw never reached",
        );
    }

    #[test]
    fn dispatch_modified_key_falls_back_to_raw() {
        use std::cell::RefCell;
        let km = Keymap::with_defaults();
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        // Ctrl+ArrowLeft has no bound intent, so after the (empty) intent pass it falls back to
        // the raw key — this is how an Input keeps Ctrl+Arrow word/line caret motion.
        let seen = RefCell::new(Vec::new());
        km.dispatch(GridKey::ArrowLeft, ctrl, |ev| {
            seen.borrow_mut().push(ev.clone());
            Handled::No
        });
        assert_eq!(
            *seen.borrow(),
            vec![Event::Key {
                key: GridKey::ArrowLeft,
                pressed: true
            }],
            "no intent bound → raw key delivered as the fallback",
        );
    }

    #[test]
    fn dispatch_field_first_lets_the_widget_keep_its_raw_key() {
        // A focused Input consumes the raw `←` for caret motion, so the `ItemPrevious` bound to
        // it is never offered — navigation does not steal the field's own key.
        let km = Keymap::with_defaults();
        let none = Modifiers::default();
        let mut offered_intent = false;
        let handled = km.dispatch(GridKey::ArrowLeft, none, |ev| match ev {
            Event::Key { .. } => Handled::Yes, // the field consumes the raw key
            Event::Widget(_) => {
                offered_intent = true;
                Handled::No
            }
            _ => Handled::No,
        });
        assert_eq!(handled, Handled::Yes);
        assert!(
            !offered_intent,
            "the raw key was consumed, so no intent was offered"
        );
    }
}

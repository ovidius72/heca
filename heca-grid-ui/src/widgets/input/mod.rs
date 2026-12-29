//! [`Input`] — a single- or multi-line text field: the first widget with an editable text
//! buffer and a blinking caret. Its text is controlled or uncontrolled, as in React and as a
//! [`Toggle`](super::Toggle)'s state: [`value`](Input::value) takes the caller's text,
//! [`default_value`](Input::default_value) where it starts on its own, and
//! [`on_change`](Input::on_change) hears every edit the user makes.
//!
//! Editing keys (delivered to the focused field): printable
//! [`Char`](crate::component::GridKey::Char)/Space insert at the caret;
//! Backspace/Delete remove; Left/Right move the caret; Home/End jump to the line
//! ends (Ctrl/Cmd/Alt on these keys widen the granularity to line/word). A pointer
//! press places the caret by x. Monospace advance (`font_size * MONO_ADVANCE_RATIO`)
//! drives both caret placement and click hit-testing.
//!
//! The readline/select-all **shortcuts** are host-configured, not baked in (`widget-keys-config`):
//! Ctrl+h (delete back), Ctrl+u (delete to line start), and Ctrl/Cmd+A (select all) and
//! Cmd+Shift+Backspace / Ctrl+Shift+Backspace (empty the field) arrive as the semantic
//! [`Event::Widget`] intents `EditDeleteBack` / `EditDeleteToLineStart` / `EditSelectAll` /
//! `ClearInput`, which the host resolves from the configurable `[keys.widgets]` `edit_delete_back`
//! / `edit_delete_to_line_start` / `edit_select_all` / `clear_input` bindings.
//! [`clearable`](Input::clearable) adds the mouse twin of `ClearInput`: an × at the right end.

use crate::builders::LayoutExt;
use crate::component::{Base, Component, Edge, Event, GridKey, Handled, PaintCx, WidgetIntent};
use crate::font::{MONO_ADVANCE_RATIO, MONO_LINE_RATIO};
use crate::style::Length;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

mod builders;
mod editing;
mod navigation;
use navigation::{Granularity, next_word_boundary, prev_word_boundary, word_bounds};
mod caret;
mod content;
mod suggest;
mod text_region;

/// An editable field. Single-line by default; [`multiline(true)`](Self::multiline) wraps and grows
/// to [`max_lines`](Self::max_lines), then scrolls. The default limit is
/// [`heca_theme::InputStyle::max_lines`]. [`LayoutExt::max_height`] can impose a smaller ceiling;
/// overflow stays inside the field. Its default minimum height keeps one complete font line and the
/// configured padding readable. An explicit height fills that height instead of applying the
/// automatic line cap; use
/// [`crate::Resizable`] to let the user choose the height with a grip.
///
/// Both modes share selection, configurable editing shortcuts and committed text handling. Enter
/// inserts a newline only in multi-line mode. [`on_submit`](Self::on_submit) handles the separate,
/// unbound-by-default [`WidgetIntent::EditSubmit`] intent. A field owns no caller content: its
/// Label and ScrollRegion provide the same text and scrolling behavior wherever it is mounted.
///
/// ```
/// use heca_grid_ui::{Input, LayoutExt};
/// use heca_reactive::signal;
/// let message = signal(String::new());
/// let input = Input::new().multiline(true).max_lines(6).max_height(180.0)
///     .placeholder("Write a message").placeholder_on_focus(true)
/// .value(message)                                  // the caller's text, written as it is typed
///     .on_change(|text| println!("{text}"));
/// ```
///
/// Plugins and RPC describe the same field. `text` is the value; `change` and `submit` intents
/// carry the full value. The shared `max_height` layout prop accepts pixels or percentages.
///
/// ```ignore
/// use heca_view::{ViewNode, WidgetId, PropValue, Intent};
/// let input = ViewNode::new(WidgetId::Input)
///     .prop("multiline", PropValue::Bool(true))
///     .prop("max_lines", PropValue::Int(6))
///     .prop("max_height", PropValue::Float(180.0))
///     .on("change", Intent::new("draft.change"))
///     .on("submit", Intent::new("draft.submit"));
/// ```
pub struct Input {
    base: Base,
    /// The text it shows, bound by [`Input::value`].
    text: Signal<String>,
    /// The text, the caller's or its own, and what hears the user's edits.
    value: crate::builders::Controlled<String>,
    /// Shown (muted) when empty and unfocused — a value that may change, which the field's own
    /// placeholder label follows (see [`placeholder`](Input::placeholder)).
    placeholder: Signal<String>,
    /// Keep an empty field's placeholder while focused — followed by the field's words.
    placeholder_on_focus: Signal<bool>,
    /// The text the selection belongs to. An echo of our own edit keeps its insertion point.
    caret_text: String,
    /// Caret position as a char index in `0..=text.chars().count()` (the moving
    /// head of a selection).
    cursor: Signal<usize>,
    /// The fixed end of an active selection. The selection spans `anchor..cursor`
    /// (ordered); `None` (or `anchor == cursor`) means no selection.
    anchor: Signal<Option<usize>>,
    /// **The blinking caret** — the library's stepped cycle, shared with the view: on for the
    /// first half of the theme's blink period, off for the second, while the field holds the
    /// keyboard; started over at every keystroke and click, so a caret being typed at stays on.
    caret: crate::animation::Cycling<f32>,
    /// Whether it is a growing, wrapping field — its text part scrolls down rather than across.
    multiline: Signal<bool>,
    max_lines: Option<usize>,
    view: std::rc::Rc<std::cell::RefCell<content::View>>,
    on_submit: Option<Box<dyn Fn(String)>>,
    /// Set by a [`clearable`](Input::clearable) field's × when it is clicked; the click then
    /// bubbles to the field, which empties itself — the × owns no text and the field no hit-test.
    clear_requested: std::rc::Rc<std::cell::Cell<bool>>,
    /// Suggestions under the caret, when the field has them ([`suggest`](Input::suggest)).
    suggest: Option<suggest::Suggest>,
}

impl Default for Input {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for Input {
    fn hand_to(&mut self, kept: &mut dyn Component) {
        if let Some(old) = kept.as_any_mut().downcast_mut::<Self>() {
            self.value.inherit(&old.value);
            if self.value.current() == old.caret_text {
                self.caret_text.clone_from(&old.caret_text);
                self.cursor.set(old.cursor.get_untracked());
                self.anchor.set(old.anchor.get_untracked());
            }
            crate::reconcile::refresh_native(self, old);
        }
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn remeasure(&mut self) {
        let mut view = self.view.borrow_mut();
        view.font = self.base.font;
        view.caret_width = self.base.input_style.caret_width.max(0.0);
        let lines = if self.multiline.get_untracked() {
            self.max_lines
                .unwrap_or(self.base.input_style.max_lines)
                .max(1)
        } else {
            1
        };
        view.region_max_height = if self.base.measurement_height() == Length::Auto {
            Length::Px(self.base.font * MONO_LINE_RATIO * lines as f32)
        } else {
            Length::Auto
        };
    }

    fn on_placed(&mut self) {
        self.hand_down_caret();
    }
    fn paint(&self, cx: &mut PaintCx) {
        let focused = self.base.focused.get_untracked();
        let radius = self.base.corner(cx.theme());
        let colors = &cx.theme().colors;
        let border = cx.edge(
            &self.base,
            Edge::Theme,
            if focused {
                cx.accent()
            } else {
                colors
                    .muted
                    .with_alpha(colors.interaction.control_rest_border)
            },
        );
        cx.rect(
            self.base.bounds,
            colors.surface,
            border,
            radius,
            cx.rest_glow(self.base.input_style.glow_radius),
        );
    }

    /// The scrolling child takes its thumb and track gestures first. Text presses and editing
    /// bubble here; the field remains the keyboard owner.
    ///
    /// **A field types because it is focused, and for no other reason.** It used to declare that it
    /// took raw keys and typed text whether or not it held focus; both flags are gone, along with
    /// the question they answered. Keys and typed text are delivered to the focus owner, so a
    /// mounted-but-unfocused field is silent without saying so, and a focused one hears everything
    /// without asking.
    fn on_event(&mut self, ev: &Event) -> Handled {
        if self.base.disabled.get_untracked() {
            return Handled::No;
        }
        // The × of a clearable field was clicked: its click bubbles here, and the field empties.
        if self.clear_requested.take() {
            self.clear();
            self.base.mark_needs_layout();
            return Handled::Yes;
        }
        if self.suggest.is_some() {
            self.follow_text(self.text.get_untracked());
        }
        // A suggestion row was clicked: its click bubbles here, and its item goes in.
        let picked = self
            .suggest
            .as_ref()
            .and_then(|suggest| Some((suggest.picked.get_untracked()?, suggest)));
        if let Some((insert, suggest)) = picked {
            suggest.picked.set(None);
            if let Some(index) = suggest.index_of(&insert) {
                self.choose_suggestion(index);
            }
            self.follow_suggestions();
            self.base.mark_needs_layout();
            return Handled::Yes;
        }
        let handled = match ev {
            // The open suggestion list has the keys it uses, and a press on one of its rows.
            Event::Key { key, pressed: true } if self.yields_to_suggestions(*key) => {
                return Handled::No;
            }
            Event::Widget(intent) if self.suggestion_intent(*intent) == Handled::Yes => {
                Handled::Yes
            }
            Event::Widget(WidgetIntent::EditSubmit) => {
                if let Some(submit) = &self.on_submit {
                    submit(self.value_str());
                    Handled::Yes
                } else {
                    Handled::No
                }
            }
            // The **click run comes with the event**. This widget kept its own clock and its own
            // counter to work out that a press was the second one; both are gone, and with them
            // the chance of a field that counts clicks differently from everything else.
            //
            // The caret lands on the press (so a drag-select would start from the right place),
            // and the selection cycle reads `click_count`: 1 = caret, 2 = word, 3 = all,
            // 4 = deselect and start again.
            Event::PointerDown(p) => {
                self.caret.restart();
                self.anchor.set(None);
                self.cursor
                    .set(self.view.borrow().index_at(p.pos, self.text_origin(), true));
                Handled::Yes
            }
            Event::DoubleClick(p) => {
                let chars = self.chars_vec();
                let idx = self
                    .view
                    .borrow()
                    .index_at(p.pos, self.text_origin(), false)
                    .min(chars.len().saturating_sub(1));
                let (s, e) = word_bounds(&chars, idx);
                self.anchor.set((e > s).then_some(s));
                self.cursor.set(e);
                Handled::Yes
            }
            Event::TripleClick(p) if p.click_count == 3 => {
                let n = self.char_count();
                self.anchor.set((n > 0).then_some(0));
                self.cursor.set(n);
                Handled::Yes
            }
            Event::TripleClick(p) => {
                // The fourth click and beyond: deselect, caret where the pointer is.
                self.anchor.set(None);
                self.cursor
                    .set(self.view.borrow().index_at(p.pos, self.text_origin(), true));
                Handled::Yes
            }
            // Typed text, IME commits and pastes: one event, whatever produced them. The field no
            // longer reconstructs a character from a key combo, and the host no longer patches the
            // key it sends so that reconstruction comes out right.
            Event::TextInput(text) => {
                let text = text.replace("\r\n", "\n").replace('\r', "\n");
                let text: String = text
                    .chars()
                    .filter(|ch| self.multiline.get_untracked() || *ch != '\n')
                    .collect();
                self.insert_text(&text);
                Handled::Yes
            }
            Event::Key { key, pressed: true } => self.handle_key(*key),
            // Host-resolved editing shortcuts (`[keys.widgets]` `edit_*` → `WidgetIntent`). The
            // plain keys stay in `handle_key`; only these shortcuts are configurable. Nav intents
            // (`Item*`/`Menu*`) are ignored so they fall through to any surrounding widget.
            Event::Widget(WidgetIntent::EditDeleteBack) => {
                self.backspace(Granularity::Char);
                Handled::Yes
            }
            Event::Widget(WidgetIntent::EditDeleteToLineStart) => {
                self.backspace(Granularity::Line);
                Handled::Yes
            }
            Event::Widget(WidgetIntent::EditSelectAll) => {
                self.select_all();
                Handled::Yes
            }
            Event::Widget(WidgetIntent::ClearInput) => {
                self.clear();
                Handled::Yes
            }
            _ => Handled::No,
        };
        if handled == Handled::Yes {
            self.follow_suggestions();
            self.base.mark_needs_layout();
        }
        handled
    }
}

impl Input {
    /// **Tell the suggestion list where the caret is on screen**, once layout has finished and the
    /// field is where it will be drawn: the text's start, plus the caret's row and column, less how
    /// far the text has scrolled. Whether the list is up, and where it goes — below, or above when
    /// there is no room — is the list's own.
    fn hand_down_caret(&mut self) {
        let Some(suggest) = &self.suggest else {
            return;
        };
        let caret = {
            let view = self.view.borrow();
            let (row, column) = view.position(self.cursor.get_untracked());
            let cell = f64::from(view.font * MONO_ADVANCE_RATIO);
            let line = f64::from(view.font * MONO_LINE_RATIO);
            let origin = self.text_origin();
            Rectangle::new(
                Point::new(
                    origin.x + column as f64 * cell - f64::from(view.offset_x.get_untracked()),
                    origin.y + row as f64 * line - f64::from(view.offset_y.get_untracked()),
                ),
                Size::new(cell, line),
            )
        };
        if suggest.caret.get_untracked() != caret {
            suggest.caret.set(caret);
        }
    }

    /// Whether the suggestion list is open with something in it.
    fn suggesting(&self) -> bool {
        self.suggest
            .as_ref()
            .is_some_and(|suggest| suggest.is_open())
    }

    /// **The field's own keys the open list needs**: the arrows, Enter, Tab and Escape would move
    /// the caret, add a line, move focus or leave — while the list is open the field declines them,
    /// so the keymap turns them into the list's intents (below) the way it does for any list.
    fn yields_to_suggestions(&self, key: GridKey) -> bool {
        let plain = {
            let m = crate::event::modifiers();
            !(m.ctrl || m.meta || m.alt || m.shift)
        };
        plain
            && self.suggesting()
            && matches!(
                key,
                GridKey::ArrowUp
                    | GridKey::ArrowDown
                    | GridKey::Enter
                    | GridKey::Tab
                    | GridKey::Escape
            )
    }

    /// **The open list answers the list intents**, whatever keys the user bound to them: up and
    /// down (`menu_up` / `menu_down` — the arrows, Ctrl+k / Ctrl+j) move the choice, `activate` and
    /// `complete` (Enter, Tab) put it in, `dismiss` (Escape) closes the list.
    fn suggestion_intent(&mut self, intent: WidgetIntent) -> Handled {
        if !self.suggesting() {
            return Handled::No;
        }
        let Some(suggest) = self.suggest.as_mut() else {
            return Handled::No;
        };
        match intent {
            WidgetIntent::MenuDown => suggest.step(true),
            WidgetIntent::MenuUp => suggest.step(false),
            WidgetIntent::Dismiss => suggest.dismiss(),
            WidgetIntent::Activate | WidgetIntent::Complete => {
                let chosen = suggest.selected.get_untracked();
                self.choose_suggestion(chosen);
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }

    /// **Put suggestion `index` in place of the open word** and close the list.
    fn choose_suggestion(&mut self, index: usize) {
        let Some((range, text)) = self
            .suggest
            .as_ref()
            .and_then(|suggest| suggest.replacement(index, self.cursor.get_untracked()))
        else {
            return;
        };
        let mut chars = self.chars_vec();
        let range = range.start.min(chars.len())..range.end.min(chars.len());
        self.anchor.set(None);
        self.cursor.set(range.start + text.chars().count());
        chars.splice(range, text.chars());
        self.commit(chars.into_iter().collect());
    }

    /// The suggestions follow the caret after anything that moved it or changed the text.
    fn follow_suggestions(&mut self) {
        let chars = self.chars_vec();
        let selecting = self.selection().is_some();
        let caret = self.cursor.get_untracked();
        if let Some(suggest) = self.suggest.as_mut() {
            suggest.follow(&chars, caret, selecting);
        }
    }

    /// Where the text starts on screen — the top-left of its scrolling part, which the pointer's
    /// position is read against.
    fn text_origin(&self) -> Point {
        self.base
            .child_area(text_region::REGION_AREA)
            .map_or(self.base.bounds.loc, |region| region.base().bounds.loc)
    }
}

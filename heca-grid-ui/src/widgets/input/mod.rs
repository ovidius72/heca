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
use crate::component::{Base, Component, Event, GridKey, Handled, PaintCx, WidgetIntent};
use crate::font::{MONO_ADVANCE_RATIO, MONO_LINE_RATIO};
use crate::style::Length;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

mod builders;
mod editing;
mod navigation;
use navigation::{Granularity, next_word_boundary, prev_word_boundary, word_bounds};
mod caret;
mod component;
mod content;
mod suggest;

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

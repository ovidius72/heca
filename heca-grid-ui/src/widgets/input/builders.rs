use super::*;
use crate::builders::{EventExt, Parent, PlaceExt, PresenceExt, ToneExt, TooltipExt};
use crate::component::{Edge, Outline};

/// The input's scrolling part, found by name: it holds the text and moves it.
pub(super) const REGION_AREA: &str = "region";

/// **The scrolling part around the text** — one line that scrolls sideways, or a growing block that
/// scrolls down when `multiline` — with the view following its offsets.
fn text_region(
    view: &std::rc::Rc<std::cell::RefCell<content::View>>,
    multiline: bool,
) -> crate::WidgetModel {
    let region = if multiline {
        crate::ScrollRegion::new()
    } else {
        crate::ScrollRegion::new().horizontal()
    };
    // It takes the field's width and the room left in it, and grows down only as far as the field's
    // lines allow — a value the field works out at every layout and the region follows.
    let limit = view.clone();
    let region = region
        .padding_y("0")
        .grow(1.0)
        .width(crate::style::Length::FULL)
        .max_height(move || limit.borrow().region_max_height);
    view.borrow_mut().offset_x = region.scroll_offset_x();
    view.borrow_mut().offset_y = region.scroll_offset();
    crate::WidgetModel::new(
        region
            .child(content::Content::new(view.clone()))
            .area(REGION_AREA),
    )
}

#[heca_grid_ui_macros::props]
impl Input {
    /// A new empty input.
    pub fn new() -> Self {
        let mut base = Base::container()
            .outline(Outline::of(Edge::Theme))
            .radius(heca_theme::RadiusToken::CONTROL)
            .tab_stop(true);
        let text = signal(String::new());
        let placeholder = signal(String::new());
        let placeholder_on_focus = signal(false);
        let view = std::rc::Rc::new(std::cell::RefCell::new(content::View::new(
            text,
            placeholder,
            base.focused,
            placeholder_on_focus,
        )));
        let (cursor, anchor, caret) = {
            let view = view.borrow();
            (view.cursor, view.anchor, view.caret)
        };
        // A caret that flips, moves or opens a selection draws the field again.
        base.repaint_on(caret);
        base.repaint_on(cursor);
        base.repaint_on(anchor);
        let base = base.child(text_region(&view, false));
        Self {
            base,
            text,
            placeholder,
            placeholder_on_focus,
            seen_text: String::new(),
            cursor,
            anchor,
            blink_origin: crate::clock::now(),
            caret,
            multiline: false,
            max_lines: None,
            view,
            on_change: None,
            on_submit: None,
            clear_requested: std::rc::Rc::new(std::cell::Cell::new(false)),
            suggest: None,
        }
    }

    /// **Suggestions under the caret.** Typing `trigger` at the start of a word opens a list of
    /// `items` under the caret, narrowed by fuzzy search as the word grows; each is drawn by `row`
    /// and, when chosen, `insert` gives the text that replaces the word (trigger included). While
    /// the list is open it answers the list intents, from whatever keys they are bound to: up /
    /// down (the arrows, Ctrl+k / Ctrl+j) move through it, `activate` / `complete` (Enter, Tab)
    /// choose, `dismiss` (Escape) closes it until the word changes; a click on an item chooses it.
    /// How many show at once and how narrow it may be are the theme's (`input_style.suggestions`,
    /// `input_style.suggestions_width`).
    ///
    /// `items` is a fixed list or one that changes (a `Signal`, a `Memo`, a function reading
    /// signals), followed while the list is open. An item's row is kept by the text it inserts, and
    /// `row` is handed the item **as a value that changes**: the row binds to it, so new data for
    /// that item reaches the same row in place. A row that reads the item once shows it as it was.
    ///
    /// ```ignore
    /// Input::new().multiline(true).suggest(
    ///     '@',
    ///     members,
    ///     |m| Label::new(move || m.get().name),
    ///     |m| format!("@{} ", m.handle),
    /// )
    /// ```
    #[heca_grid_ui_macros::host_only("closures cannot cross as static properties")]
    pub fn suggest<T, C>(
        mut self,
        trigger: char,
        items: impl crate::builders::IntoLive<Vec<T>>,
        row: impl Fn(Signal<T>) -> C + 'static,
        insert: impl Fn(&T) -> String + 'static,
    ) -> Self
    where
        T: Clone + PartialEq + 'static,
        C: crate::builders::IntoComponent,
    {
        let items = items.into_live();
        let insert: std::rc::Rc<dyn Fn(&T) -> String> = std::rc::Rc::new(insert);
        let (suggest, list) = suggest::Suggest::new(trigger, items, insert, row);
        self.base.children.push(crate::WidgetModel::new(list));
        self.suggest = Some(suggest);
        self
    }

    /// **The font size** — a text step (`TextSize::Sm`), a theme measure, or pixels; see
    /// [`StyleExt::font_size`](crate::builders::StyleExt::font_size).
    #[heca_grid_ui_macros::prop]
    pub fn font_size(mut self, size: impl Into<crate::style::TextToken>) -> Self {
        crate::builders::set_font_size(&mut self, size);
        self.remeasure();
        self
    }

    /// Set the initial text (caret lands at the end).
    #[heca_grid_ui_macros::prop]
    pub fn value(mut self, value: impl crate::builders::IntoLive<String>) -> Self {
        // A `Signal<String>` becomes the field's own, so what is typed is written into it; a fixed
        // or derived text is shown in it.
        value.into_live().bind(&self.text, &self.base);
        let text = self.text.get_untracked();
        self.cursor.set(text.chars().count());
        self.anchor.set(None);
        self.seen_text = text;
        self.base.mark_needs_layout();
        self
    }

    /// Replace the text at runtime (caret to end, selection cleared) — e.g. to
    /// reset a reused field. Does **not** fire `on_change` (it's a host action,
    /// not a user edit).
    pub fn set_value(&mut self, value: impl Into<String>) {
        let s = value.into();
        self.cursor.set(s.chars().count());
        self.anchor.set(None);
        self.seen_text.clone_from(&s);
        self.text.set(s);
        self.base.mark_needs_layout();
    }

    /// The placeholder text shown now (empty when unset).
    pub fn placeholder_str(&self) -> String {
        self.placeholder.get_untracked()
    }

    /// **The placeholder shown while empty and unfocused** — a fixed text, or one that changes
    /// (a `Signal<String>`, a `Memo`, a closure returning a `String`),
    /// which the field follows with nothing rebuilt: a search field whose hint names what it
    /// searches changes the hint, not the field.
    ///
    /// ```ignore
    /// let mode = signal("Search commands".to_string());
    /// Input::new().placeholder(mode)     // later: mode.set("Search panes".into())
    /// ```
    ///
    /// HTML `placeholder`.
    #[heca_grid_ui_macros::prop]
    pub fn placeholder(mut self, placeholder: impl crate::builders::IntoLive<String>) -> Self {
        placeholder
            .into_live()
            .layout_in(self.placeholder, &mut self.base);
        self
    }

    /// Keep an empty field's placeholder visible while focused (default false).
    #[heca_grid_ui_macros::prop]
    pub fn placeholder_on_focus(self, show: bool) -> Self {
        self.placeholder_on_focus.set(show);
        self
    }

    /// Set the change handler. Receives `Action::value("input-change",
    /// SignalData::String(new_text))` after every edit.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(mut self, f: impl Fn(Action) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// **An × at the field's right end that empties it** — shown while the field holds text, gone
    /// when it is empty, with the [`IconButton`](crate::widgets::IconButton)'s hover from the theme.
    /// A click empties the field and leaves the keyboard in it (the field
    /// [keeps the keyboard](crate::component::BaseFields::keeps_keyboard), so the × gets its click and
    /// not the keyboard), and reports the change through
    /// [`on_change`](Self::on_change) exactly as typing does. The keyboard twin is `clear_input` in
    /// `[keys.widgets]` (`WidgetIntent::ClearInput`), which works on every field, clearable or not.
    ///
    /// ```ignore
    /// Input::new().value(query).clearable(true).on_change(|action| search(action))
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn clearable(mut self, clearable: bool) -> Self {
        if !clearable {
            return self;
        }
        let text = self.text;
        let requested = self.clear_requested.clone();
        self.base.style.layout.align = "center".into();
        // The field keeps the keyboard: a press on the × clicks it and leaves the keyboard here.
        self.base.keeps_keyboard = true;
        self.base.children.push(crate::WidgetModel::new(
            crate::widgets::IconButton::new(
                crate::widgets::Icon::new(crate::widgets::Glyph::XCircle)
                    .content_tone(crate::Tone::Muted),
            )
            .size(crate::style::WidgetSize::Small)
            .tooltip("Clear")
            .hidden(move || text.get().is_empty())
            .on_click(move |_| requested.set(true)),
        ));
        self
    }

    /// Handle the configurable `EditSubmit` intent. Emits `input-submit` with the full value.
    /// No handler means the intent bubbles to the enclosing component. No key is bound by default.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_submit(mut self, f: impl Fn(Action) + 'static) -> Self {
        self.on_submit = Some(Box::new(f));
        self
    }

    /// The text signal — bind UI to it reactively.
    pub fn text_signal(&self) -> Signal<String> {
        self.text
    }

    /// The current text (untracked read).
    pub fn value_str(&self) -> String {
        self.text.get_untracked()
    }

    /// The selected char range `(start, end)` with `start < end`, if any.
    pub fn selection(&self) -> Option<(usize, usize)> {
        content::selection_between(self.anchor.get_untracked(), self.cursor.get_untracked())
    }

    /// The selected text, if any.
    pub fn selected_text(&self) -> Option<String> {
        self.selection().map(|(s, e)| {
            self.text
                .get_untracked()
                .chars()
                .skip(s)
                .take(e - s)
                .collect()
        })
    }

    /// Enable a growing, wrapping multi-line field (default false). Enter inserts a newline.
    #[heca_grid_ui_macros::prop]
    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self.base.children.clear();
        self.base.children.push(text_region(&self.view, multiline));
        self
    }

    /// Override the theme's maximum visible lines. At least one; extra content scrolls.
    #[heca_grid_ui_macros::prop]
    pub fn max_lines(mut self, lines: usize) -> Self {
        self.max_lines = Some(lines.max(1));
        self
    }
}

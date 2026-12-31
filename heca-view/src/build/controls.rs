use super::{Parent, Style};
use crate::{PropValue, ViewGlyph, ViewLabelSide, ViewNode, ViewVariant, WidgetId};

builder!(
    /// A theme-driven segment, optionally with arrowheads.
    Line => Line
);

builder!(
    /// A tab strip plus panel. Its tabs are [`Choice`] children.
    Tabs => Tabs
);

builder!(
    /// One selectable option: a `value` plus composed content. The child of a [`Select`] or
    /// [`Tabs`], and usable alone.
    Choice => Choice
);

builder!(
    /// A button. Its content is its children, or the `text`/`icon` sugar when it has none.
    Button => Button
);

builder!(
    /// An icon-only button.
    IconButton => IconButton
);

builder_text!(
    /// A clickable status chip.
    BadgeButton => BadgeButton
);

builder!(
    /// A text field.
    Input => Input
);

builder!(
    /// A dropdown. Its options are [`Choice`] children.
    Select => Select
);

builder!(
    /// An on/off switch.
    Toggle => Toggle
);

builder!(
    /// A checkbox with a label.
    Checkbox => Checkbox
);

builder!(
    /// A live viewport control, driven by serializable extents and offset.
    ScrollBar => ScrollBar
);

impl ScrollBar {
    /// How long the content is, in any unit. DOM `scrollHeight`.
    pub fn scroll_height(self, value: f32) -> Self {
        self.prop("scroll_height", value)
    }
    /// How much of the content is in view, in the same unit. DOM `clientHeight`.
    pub fn client_height(self, value: f32) -> Self {
        self.prop("client_height", value)
    }
    /// How far down the view is, from the top of the content (DOM `scrollTop`) — yours: a drag
    /// sends `change` with the new offset and the bar moves when you describe it again.
    pub fn value(self, value: f32) -> Self {
        self.prop("value", value)
    }
    /// Where the view starts; the bar then moves with the user's drags on its own.
    pub fn default_value(self, value: f32) -> Self {
        self.prop("default_value", value)
    }
}

builder!(
    /// **A row of actions that gets out of its own way.** Its children are [`Button`]s.
    ///
    /// As the room runs out it shows icons instead of words, and whatever still does not fit
    /// collapses into a ⋮ menu running the same actions — none of which you write. Give each button
    /// **both** `text` and `icon`: the text is its menu row and its words on hover, the icon is
    /// what it shows once there is no room for words.
    ButtonGroup => ButtonGroup
);

builder!(
    /// One cell of an icon rail.
    RailCell => RailCell
);

impl Parent for Tabs {}
impl Parent for Choice {}
impl Parent for Button {}
impl Parent for Select {}
impl Parent for ButtonGroup {}

impl Button {
    /// A leading icon.
    pub fn icon(self, glyph: ViewGlyph) -> Self {
        self.prop("icon", glyph)
    }
    /// Which visual variant — primary, destructive, and so on.
    pub fn variant(self, v: ViewVariant) -> Self {
        self.prop("variant", v)
    }
    /// A glow halo at rest.
    pub fn glowing(self, on: bool) -> Self {
        self.prop("glow", on)
    }
    /// Draw a border.
    pub fn bordered(self, on: bool) -> Self {
        self.prop("bordered", on)
    }
    /// **Held on** — a toggled status rather than a transient hover, painted as a persistent
    /// tone-tinted wash and a firm border under whatever the variant draws. The same state, and the
    /// same look, as an icon button's.
    pub fn current(self, on: bool) -> Self {
        self.prop("current", on)
    }
    /// **Show only the icon, keeping the words** — the label is not drawn and takes no space, and
    /// the button becomes square, since the horizontal room a button reserves exists for text. The
    /// words are still carried: they are what it says on hover, and what its row reads if a button
    /// group moves it into a menu. A button with no icon ignores it.
    pub fn icon_only(self, on: bool) -> Self {
        self.prop("icon_only", on)
    }
}

impl IconButton {
    /// The cell's square size in px.
    pub fn cell(self, px: f32) -> Self {
        self.prop("cell", px)
    }
    /// A glow halo.
    pub fn glowing(self, on: bool) -> Self {
        self.prop("glow", on)
    }
    /// Show as the current one.
    pub fn current(self, on: bool) -> Self {
        self.prop("current", on)
    }
}

impl BadgeButton {
    /// Which visual variant.
    pub fn variant(self, v: ViewVariant) -> Self {
        self.prop("variant", v)
    }
}

impl Input {
    /// **An × at the right end that empties the field** while it holds text — mirrors grid-ui
    /// `Input::clearable`. The keyboard twin, `clear_input`, works on every field.
    pub fn clearable(self, clearable: bool) -> Self {
        self.prop("clearable", clearable)
    }
    /// Keep an empty field's placeholder visible while focused (default false).
    pub fn placeholder_on_focus(self, show: bool) -> Self {
        self.prop("placeholder_on_focus", show)
    }

    /// Wrap and grow up to the configured line limit, then scroll. Enter inserts a newline.
    pub fn multiline(self, multiline: bool) -> Self {
        self.prop("multiline", multiline)
    }
    /// Override the maximum number of visible lines.
    pub fn max_lines(self, lines: u32) -> Self {
        self.prop("max_lines", PropValue::Int(i64::from(lines)))
    }

    /// The text shown when the field is empty.
    pub fn placeholder(self, text: impl Into<String>) -> Self {
        self.prop("placeholder", PropValue::Text(text.into()))
    }
    /// The text — yours (React's controlled `value`): an edit sends `change` and the field shows
    /// the new text when you describe it again.
    pub fn value(self, text: impl Into<String>) -> Self {
        self.prop("value", PropValue::Text(text.into()))
    }
    /// Where the text starts (React's `defaultValue`); the field then keeps what is typed.
    pub fn default_value(self, text: impl Into<String>) -> Self {
        self.prop("default_value", PropValue::Text(text.into()))
    }
    /// The name this field reports under when the form is submitted.
    pub fn name(self, name: impl Into<String>) -> Self {
        self.prop("name", PropValue::Text(name.into()))
    }
}

impl Select {
    /// Whether the dropdown is open. The description's value controls it.
    pub fn open(self, open: bool) -> Self {
        self.prop("open", open)
    }

    /// Whether the dropdown starts open. The user controls it after that.
    pub fn default_open(self, open: bool) -> Self {
        self.prop("default_open", open)
    }

    /// Which option is chosen, by its `value` — yours: a pick sends `change` with the option's
    /// value and the select shows it when you describe it again.
    pub fn value(self, value: impl Into<String>) -> Self {
        self.prop("value", PropValue::Text(value.into()))
    }
    /// Which option it starts on, by its `value`; the select then keeps the user's pick.
    pub fn default_value(self, value: impl Into<String>) -> Self {
        self.prop("default_value", PropValue::Text(value.into()))
    }
}

impl Tabs {
    /// Which tab is chosen, by its `value` — yours: a click sends `change` with the tab's value and
    /// the tab shows when you describe it again.
    pub fn value(self, value: impl Into<String>) -> Self {
        self.prop("value", PropValue::Text(value.into()))
    }
    /// Which tab it starts on, by its `value`; the strip then keeps the user's click.
    pub fn default_value(self, value: impl Into<String>) -> Self {
        self.prop("default_value", PropValue::Text(value.into()))
    }
}

impl Choice {
    /// What this option means, independently of what it shows.
    pub fn value(self, value: impl Into<String>) -> Self {
        self.prop("value", PropValue::Text(value.into()))
    }
    /// Show as chosen.
    pub fn selected(self, on: bool) -> Self {
        self.prop("selected", on)
    }
    /// Show the keyboard's cursor on this option — as a row's `nav_selected`.
    pub fn nav_selected(self, on: bool) -> Self {
        self.prop("nav_selected", on)
    }
}

impl Toggle {
    /// Whether it is on — yours: a flip sends `change` and the toggle moves when you describe it
    /// again.
    pub fn value(self, on: bool) -> Self {
        self.prop("value", on)
    }
    /// Whether it starts on; the toggle then keeps the user's flips.
    pub fn default_value(self, on: bool) -> Self {
        self.prop("default_value", on)
    }
}

impl Checkbox {
    /// Whether it is ticked — yours: a flip sends `change` and the box changes when you describe it
    /// again.
    pub fn value(self, on: bool) -> Self {
        self.prop("value", on)
    }
    /// Whether it starts ticked; the box then keeps the user's flips.
    pub fn default_value(self, on: bool) -> Self {
        self.prop("default_value", on)
    }
    /// The label beside the box.
    pub fn label(self, text: impl Into<String>) -> Self {
        self.prop("label", PropValue::Text(text.into()))
    }
    /// Which side the label sits on.
    pub fn label_side(self, side: ViewLabelSide) -> Self {
        self.prop("label_side", side)
    }
}

impl ButtonGroup {
    /// How wide each action is before the row starts collapsing (default
    /// [`IconOnly`](crate::ViewDisplayMode::IconOnly)).
    pub fn display_mode(self, mode: crate::ViewDisplayMode) -> Self {
        self.prop("display_mode", mode)
    }
    /// The look every action in the group takes, so it is said once rather than per button.
    pub fn variant(self, variant: ViewVariant) -> Self {
        self.prop("variant", variant)
    }
}

impl RailCell {
    /// The cell's square size in px.
    pub fn cell_size(self, px: f32) -> Self {
        self.prop("cell_size", px)
    }
    /// Show as the current one.
    pub fn current(self, on: bool) -> Self {
        self.prop("current", on)
    }
}

impl Line {
    /// Starting horizontal share (default zero).
    pub fn start_x(self, share: f32) -> Self {
        self.prop("start_x", share)
    }
    /// Starting vertical share (default one half).
    pub fn start_y(self, share: f32) -> Self {
        self.prop("start_y", share)
    }
    /// Ending horizontal share (default one).
    pub fn end_x(self, share: f32) -> Self {
        self.prop("end_x", share)
    }
    /// Ending vertical share (default one half).
    pub fn end_y(self, share: f32) -> Self {
        self.prop("end_y", share)
    }
    /// Arrowheads: none (default), start, end or both.
    pub fn arrows(self, arrows: impl Into<String>) -> Self {
        self.prop("arrows", PropValue::Text(arrows.into()))
    }
}

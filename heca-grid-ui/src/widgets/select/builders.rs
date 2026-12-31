//! The builder API: how a [`Select`] is constructed and configured.

use super::*;
use crate::builders::Parent;
use crate::builders::{FocusExt as _, LayoutExt, PlaceExt};
use crate::component::{Edge, Outline};
use crate::style::Fill;
use crate::style::{Align, Length, Space, Spacing};
use crate::widgets::choice::Choice;
use crate::widgets::options::{OptionGroup, OptionLook, Options};
use crate::widgets::{Flex, Grid, Overlay, ScrollRegion};
use heca_reactive::signal;
use std::rc::Rc;

#[heca_grid_ui_macros::props]
impl Select {
    /// An empty select — give it options with [`child`](Parent::child).
    pub fn new() -> Self {
        let mut base = Base::new()
            .outline(Outline::of(Edge::Theme))
            .radius(heca_theme::RadiusToken::CONTROL)
            .dims_when_disabled(true)
            .tab_stop(true);
        // One control = one Tab stop: focus never descends into the options.
        base.focus_barrier = true;
        let list_height = signal(Length::Auto);
        let open = crate::builders::Controlled::new(false);
        let shown_open = open.signal();
        base.dropdown_input(LIST_AREA, shown_open);
        let trigger = signal(heca_core::layout::Rectangle::from_size(Size::new(0.0, 0.0)));
        let options = Options::new(&base);
        // The chosen option, echoed in the trigger: drawn again whenever it changes, whoever moves
        // it.
        let shown = options.clone();
        base.repaint_on(move || {
            let _ = shown.shown();
        });
        // The open list: the options as a column the engine lays out, scrolling past
        // the height available for whole options.
        // An option is kept in view only after a key moved the cursor to it.
        let by_keyboard = signal(true);
        let highlight = signal(None);
        let cursor = options.cursor(&base, highlight);
        let group = Self::group(&options, shown_open, cursor);
        // ScrollRegion reveals during layout, including when a controlled selection
        // moves the cursor before the first explicit navigation.
        base.relayout_on(move || {
            if shown_open.get() && by_keyboard.get() {
                let _ = cursor.get();
            }
        });
        let list = ScrollRegion::new()
            .reveal_when(by_keyboard)
            // As wide scrolling or not: a list capped lower on opening never widens the control.
            .scrollbar_gutter(crate::widgets::ScrollbarGutter::Stable)
            // syntax-ok: a live Length measured from the laid-out options and available window space.
            .max_height(list_height)
            .padding_y(crate::style::Space::theme(crate::measure!(
                widgets.select.panel_padding
            )))
            .gap(Spacing::S0)
            .grow(1.0)
            .align_self(Align::Start)
            .area(LIST_AREA);
        // The list's layer: light, the keyboard left with the control, hung from the trigger, in
        // the accent edge and halo of an open control. In the control's flow for its WIDTH only —
        // the control is as wide as its widest option, and as tall as one line.
        let layer = Overlay::new()
            .blocking(false)
            .keyboard(false)
            .anchored_to(trigger)
            .in_flow()
            .panel_edge(Fill::theme("accent"))
            .panel_glow(list_glow())
            .open(move || shown_open.get())
            .panel(Flex::column().child(list));
        // **The trigger is one line plus its padding**, as a native `<select>` is: its value slot
        // is one line tall and stops short of the chevron, and the layer shares the slot's one cell
        // so it gives the width and takes no height. A tall option echoed in the slot is cut there.
        let value = Flex::row()
            .min_height(Length::LINE)
            .margin_right(Space::theme(crate::measure!(widgets.select.gutter)))
            .area(VALUE_AREA)
            .row(1)
            .column(1);
        let cell = Grid::new()
            .template_row("auto")
            .template_column("auto")
            .child(crate::WidgetModel::new(value))
            .child(crate::WidgetModel::new(layer.row(1).column(1)));
        let empty = options.clone();
        Self {
            base: base
                .child(crate::WidgetModel::new(cell))
                .content_area(LIST_AREA),
            options,
            group,
            open,
            highlight,
            cursor,
            by_keyboard,
            list_height,
            trigger,
            rows: Vec::new(),
        }
        // Hug the widest option instead of stretching to fill a column parent.
        .align_self(Align::Start)
        .padding_y(Space::theme(crate::measure!(widgets.select.padding_y)))
        // An empty select has nothing to hug, so it keeps the theme's width until it has options.
        .min_width(move || {
            if empty.count() == 0 {
                Length::theme(crate::measure!(widgets.select.empty_width))
            } else {
                Length::Auto
            }
        })
    }

    /// A new select over plain-text `options`.
    ///
    /// Sugar: each string becomes a [`Choice::labeled`] child whose **value is the text itself** —
    /// exactly the children a caller would give with [`child`](Parent::child).
    pub fn from(options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::new().child(
            options
                .into_iter()
                .map(|option| {
                    let text: String = option.into();
                    Choice::labeled(text.clone(), text)
                })
                .collect::<Vec<_>>(),
        )
    }

    /// **How an option belongs to the list**: shown chosen and under the cursor while the list is
    /// open, a row of the list. Its click is
    /// the control's: a press on the list picks the row under the pointer.
    fn group(
        options: &Options,
        open: heca_reactive::Signal<bool>,
        cursor: heca_reactive::Memo<Option<(usize, u64)>>,
    ) -> Rc<OptionGroup> {
        let shown = options.clone();
        Rc::new(OptionGroup {
            owner: options.owner(),
            chosen: Rc::new(move |value| open.get() && shown.shown().as_deref() == Some(value)),
            cursor: Some(Rc::new(move |node| {
                open.get() && cursor.get().is_some_and(|(_, current)| current == node)
            })),
            pick: None,
            look: OptionLook::ListRow,
        })
    }

    /// **The font size** — a text step (`TextSize::Sm`), a theme measure, or pixels; see
    /// [`StyleExt::font_size`](crate::builders::StyleExt::font_size).
    #[heca_grid_ui_macros::prop]
    pub fn font_size(mut self, size: impl Into<crate::style::TextToken>) -> Self {
        crate::builders::set_font_size(&mut self, size);
        self
    }

    /// **Which option is chosen — the caller's value** (React's controlled `value`): the chosen
    /// option's `value`. A `Signal<String>` is shared both ways: a pick writes it. A fixed or
    /// derived value is shown as it is: a pick only tells [`on_change`](Self::on_change), and the
    /// choice moves when the caller moves it. A value naming no option shows the first.
    ///
    /// ```ignore
    /// let level = signal(String::from("MEDIUM"));
    /// Select::from(["LOW", "MEDIUM", "HIGH"]).value(level)
    /// ```
    #[heca_grid_ui_macros::prop]
    pub fn value(self, value: impl crate::builders::IntoLive<String>) -> Self {
        self.options.control(value, &self.base);
        self
    }

    /// **Where it starts, then its own** (React's `defaultValue`): the select keeps its choice from
    /// here, and [`on_change`](Self::on_change) hears each pick. Unset, the first option.
    #[heca_grid_ui_macros::prop]
    pub fn default_value(self, value: impl Into<String>) -> Self {
        self.options.start_at(value.into(), &self.base);
        self
    }

    /// Whether the dropdown is open. A signal is shared with the caller, including dismissal.
    /// A fixed or derived value controls whether it shows.
    #[heca_grid_ui_macros::prop]
    pub fn open(self, open: impl crate::builders::IntoLive<bool>) -> Self {
        self.open.control(open, &self.base);
        self
    }

    /// Whether the dropdown starts open. The user controls it after that.
    #[heca_grid_ui_macros::prop]
    pub fn default_open(self, open: bool) -> Self {
        self.open.start_at(open, &self.base);
        self
    }

    /// **What to do when the user picks an option**, with its `value`. Not told when the caller
    /// moves the value.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(self, f: impl Fn(String) + 'static) -> Self {
        self.options.on_change(f);
        self
    }
}

impl Default for Select {
    fn default() -> Self {
        Self::new()
    }
}

/// The options are children: `.child(..)` puts them in the list, as any children are given.
impl Parent for Select {}

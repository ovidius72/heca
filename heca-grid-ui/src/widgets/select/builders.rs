//! The builder API: how a [`Select`] is constructed and configured, plus the
//! accessors a host reads (the selected index and its label).

use super::*;
use crate::builders::IntoChildren as _;
use crate::builders::Parent;
use crate::builders::{LayoutExt, PlaceExt};
use crate::component::{Edge, Outline};
use crate::style::Fill;
use crate::style::{Align, Length, Space, Spacing};
use crate::widgets::choice::Choice;
use crate::widgets::{Flex, Grid, Overlay, ScrollRegion};
use heca_reactive::signal;

#[heca_grid_ui_macros::props]
impl Select {
    /// An empty select — add options with [`option`](Select::option).
    pub fn empty() -> Self {
        let mut base = Base::new()
            .outline(Outline::of(Edge::Theme))
            .radius(heca_theme::RadiusToken::CONTROL)
            .dims_when_disabled(true)
            .tab_stop(true);
        // One control = one Tab stop: focus never descends into the options.
        base.focus_barrier = true;
        let vis_rows = signal(MAX_VISIBLE);
        let open = signal(false);
        let trigger = signal(heca_core::layout::Rectangle::from_size(Size::new(0.0, 0.0)));
        let options = signal(0_usize);
        // The open list: the options as a column the engine lays out, scrolling past
        // `vis_rows` rows.
        let list = ScrollRegion::new()
            .visible_children(vis_rows)
            .padding_y(crate::style::Space::theme(crate::measure!(
                widgets.select.panel_padding
            )))
            .gap(Spacing::S0)
            .grow(1.0)
            .align_self(Align::Start)
            .area(LIST_AREA);
        // The list's layer: light, the keyboard left with the control, hung from the trigger, in the
        // accent edge and halo of an open control. In the control's flow for its WIDTH only — the
        // control is as wide as its widest option, and as tall as one line.
        let layer = Overlay::new()
            .blocking(false)
            .keyboard(false)
            .anchored_to(trigger)
            .in_flow()
            .panel_edge(Fill::theme("accent"))
            .panel_glow(list_glow())
            .open(open)
            .panel(Flex::column().child(list));
        // **The trigger is one line plus its padding**, as a native `<select>` is: its value slot is
        // one line tall and stops short of the chevron, and the layer shares the slot's one cell so
        // it gives the width and takes no height. A tall option echoed in the slot is cut there.
        let value = Flex::row()
            .min_height(Length::Lh(1.0))
            .margin_right(Space::theme(crate::measure!(widgets.select.gutter)))
            .area(VALUE_AREA)
            .row(1)
            .column(1);
        let cell = Grid::new()
            .template_row("auto")
            .template_column("auto")
            .child(crate::WidgetModel::new(value))
            .child(crate::WidgetModel::new(layer.row(1).column(1)));
        Self {
            base: base.child(crate::WidgetModel::new(cell)),
            option_states: Vec::new(),
            option_cursors: Vec::new(),
            selected: signal(0),
            open,
            highlight: 0,
            by_keyboard: signal(true),
            vis_rows,
            trigger,
            natural_h: Vec::new(),
            options,
            on_change: None,
        }
        // Hug the widest option instead of stretching to fill a column parent.
        .align_self(Align::Start)
        .padding_y(Space::theme(crate::measure!(widgets.select.padding_y)))
        // An empty select has nothing to hug, so it keeps the theme's width until it has options.
        .min_width(move || {
            if options.get() == 0 {
                Length::theme(crate::measure!(widgets.select.empty_width))
            } else {
                Length::Auto
            }
        })
    }

    /// A new select over plain-text `options`; the first is selected.
    ///
    /// Sugar: each string becomes a [`Choice::labeled`] child whose **value is the text itself**.
    /// It builds exactly the tree [`option`](Select::option) would — there is one option model, not
    /// a "simple mode".
    pub fn new(options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let mut select = Self::empty();
        for option in options {
            let text: String = option.into();
            select = select.option(Choice::labeled(text.clone(), text));
        }
        select
    }

    /// Append a composed option.
    ///
    /// Typed to [`Choice`] on purpose: the control keeps the row's selected-state
    /// [`Signal`](Choice::state) so it can drive the selection in place, and a `crate::WidgetModel`
    /// would have thrown that away. It is also the contract — the rows of a select **are** options.
    #[heca_grid_ui_macros::host_only("a composed value, not a scalar — built from `children`")]
    pub fn option(mut self, choice: Choice) -> Self {
        // The row's box spans the whole list, so its pill, its hover tint and its hit rect reach the
        // edges; its content starts on the trigger's inset and stops short of the chevron and the
        // scrollbar lane.
        let choice = choice
            .reveal_when(self.by_keyboard)
            .align_self(Align::Stretch)
            .padding_left(Space::theme(crate::measure!(widgets.select.padding_x)))
            .padding_right(Space::Calc(heca_theme::Calc::add(
                heca_theme::Term::Theme(crate::measure!(widgets.select.gutter)),
                heca_theme::Term::Theme(crate::measure!(widgets.choice.base_padding)),
            )));
        self.option_states.push(choice.state());
        self.option_cursors.push(choice.cursor_state());
        if let Some(list) = self.list_mut() {
            crate::WidgetModel::new(choice).attach(list.base_mut());
        }
        self.options.update(|count| *count += 1);
        self.sync_option_states();
        self
    }

    /// **The font size** — a text step (`TextSize::Sm`), a theme measure, or pixels; see
    /// [`StyleExt::font_size`](crate::builders::StyleExt::font_size).
    #[heca_grid_ui_macros::prop]
    pub fn font_size(mut self, size: impl Into<crate::style::TextToken>) -> Self {
        crate::builders::set_font_size(&mut self, size);
        self
    }

    /// Select an initial option (clamped to the option count). Call it **after** the options.
    #[heca_grid_ui_macros::prop]
    pub fn selected(self, index: usize) -> Self {
        let i = index.min(self.count().saturating_sub(1));
        self.selected.set(i);
        self.sync_option_states();
        self
    }

    /// Set the change handler. Receives `Action::value("select-change",
    /// SignalData::Usize(index))` when the selection changes.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_change(mut self, f: impl Fn(Action) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// The selected-index signal — bind UI to it reactively.
    pub fn state(&self) -> Signal<usize> {
        self.selected
    }

    /// The currently selected index (untracked read).
    pub fn index(&self) -> usize {
        self.selected.get_untracked()
    }

    /// The selected option **as text** — its [accessible name](crate::component::Component::text_summary), computed
    /// from the option's content: for `Choice::labeled` it is the label; for an option composed of
    /// an `Icon` + `Label("HIGH")` it is `"HIGH"`. Empty when the option has no text at all (an
    /// icon-only option). Use it to report the current value; the trigger itself renders the option,
    /// not this.
    pub fn selected_label(&self) -> String {
        self.rows()
            .get(self.selected.get_untracked())
            .and_then(|c| c.text_summary())
            .unwrap_or_default()
    }
}

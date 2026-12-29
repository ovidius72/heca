//! [`List`] — **a long list that builds only what is on screen**, with a selection the arrows and
//! `Ctrl+j`/`Ctrl+k` move and Enter or a click chooses. React Native's `FlatList`, Flutter's
//! `ListView.builder`, SwiftUI's `List`.
//!
//! ```
//! use heca_grid_ui::widgets::{Label, List};
//! use heca_reactive::signal;
//!
//! let rooms = signal(vec!["lobby".to_string(), "kitchen".to_string()]);
//! let selected = signal(Some(0));
//! let list = List::new(rooms)
//!     .render_item(|room, _index| Label::new(room.clone()))   // any widget
//!     .selected(selected)                                     // the row the keyboard is on
//!     .on_choose(|index| println!("chose {index}"));          // Enter, or a click
//! ```
//!
//! - **`render_item(|item, index| …)`** makes the widget for one item — any widget. It is called only
//!   for the items in view and a few beyond each edge; scrolling builds the ones coming into view and
//!   drops the ones leaving it. An item equal to one already built keeps its widget.
//! - **The list draws the selection and the hover** round what `render_item` returned (a
//!   [`Row`]), so every item reads the same when selected and `render_item`
//!   draws only the item.
//! - **`selected`** is the selected position, held in a signal: yours, or the list's own. The arrows
//!   and `Ctrl+j`/`Ctrl+k` (`menu_down` / `menu_up` in `[keys.widgets]`) move it and bring it into
//!   view; pointing at a row selects it without scrolling; writing the signal selects that row and
//!   brings it into view.
//! - **`on_choose(|index| …)`** runs when a row is chosen: Enter on the selected one (`activate`), or
//!   a click.
//! - **The height of the items not built is estimated** from the items built so far, so the scroll
//!   bar and the scroll range are those of the whole list.

mod slot;
mod viewport;
mod window;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::builders::{Controlled, EventExt, FocusExt, IntoComponent, LayoutExt, Parent};
use crate::component::{Base, Component, Event, Handled, WidgetIntent};
use crate::event::EventKind;
use crate::style::{BorderToken, Direction, Length, Spacing};
use crate::widgets::{Flex, Row, ScrollRegion};
use heca_reactive::{Signal, SignalGet, SignalUpdate, SignalWith, signal};

use slot::{Measured, Slot};

/// What makes the widget for one item.
type RenderItem<T> = Rc<dyn Fn(&T, usize) -> crate::WidgetModel>;
type ItemMenu<T> = Rc<dyn Fn(&T, usize) -> Option<crate::widgets::ContextMenu>>;
/// What choosing a row does, given its position.
type Choose = Rc<dyn Fn(usize)>;

/// **A long list that builds only what is on screen** — see the module docs.
pub struct List<T: Clone + Eq + std::hash::Hash + 'static> {
    base: Base,
    items: Signal<Vec<T>>,
    /// What each row is made of — read as a row is built, so a builder given in any order reaches
    /// every row.
    rows: Rc<RowParts<T>>,
    /// The selected position: the caller's, shared both ways, or the list's own.
    selected: Controlled<Option<usize>>,
    /// The items built, `start..end`.
    window: Signal<(usize, usize)>,
    /// The scroll offset of the region inside.
    scroll: Signal<f32>,
    /// Heights of the items built, measured by the last layout.
    measured: Measured,
    /// The estimated height of one item.
    item_h: f64,
    /// Keep a keyboard jump by index until its row has actually been measured.
    pending_row: Option<usize>,
    /// The room above and below the items built.
    above: Signal<f64>,
    below: Signal<f64>,
    /// Whether the selection last moved by the keyboard (or by code) rather than the pointer — a
    /// row brings itself into view only then.
    by_keyboard: Signal<bool>,
    /// Set by a row the pointer moved onto, as it selects itself.
    pointed: Rc<Cell<bool>>,
    /// The identity of the row built for each item index — what
    /// [`selected_item`](List::selected_item) reads. A row built again for an index replaces the
    /// entry.
    row_ids: Rc<std::cell::RefCell<std::collections::HashMap<usize, u64>>>,
}

/// **What each row of a [`List`] is made of** — what its builders say, read as a row is built.
struct RowParts<T> {
    render: RefCell<Option<RenderItem<T>>>,
    /// What else can be done with an item — declared on its row; see [`item_menu`](List::item_menu).
    menu: RefCell<Option<ItemMenu<T>>>,
    choose: RefCell<Option<Choose>>,
    border: Cell<Option<BorderToken>>,
}

impl<T> Default for RowParts<T> {
    fn default() -> Self {
        Self {
            render: RefCell::default(),
            menu: RefCell::default(),
            choose: RefCell::default(),
            border: Cell::default(),
        }
    }
}

impl<T: Clone + Eq + std::hash::Hash + 'static> List<T> {
    /// A list of `items`. Give it [`render_item`](Self::render_item) to show them.
    ///
    /// The inside: a region scrolling the room above, the items in the window, and the room below.
    pub fn new(items: Signal<Vec<T>>) -> Self {
        let rows: Rc<RowParts<T>> = Rc::default();
        let selected = Controlled::new(None);
        let (window, above, below) = (signal((0, 0)), signal(0.0), signal(0.0));
        let (by_keyboard, pointed) = (signal(false), Rc::new(Cell::new(false)));
        let measured = Measured::default();
        let row_ids: Rc<RefCell<std::collections::HashMap<usize, u64>>> = Rc::default();
        let read = move || {
            let (start, end) = window.get();
            let items = items.get();
            let end = end.min(items.len());
            (start.min(end)..end)
                .map(|i| (i, items[i].clone()))
                .collect::<Vec<_>>()
        };
        let make = {
            let (rows, selected, pointed) = (rows.clone(), selected.clone(), pointed.clone());
            let (row_ids, measured) = (row_ids.clone(), measured.clone());
            move |(index, item): &(usize, T)| {
                let index = *index;
                let (pointed, choose) = (pointed.clone(), rows.clone());
                let (shown, user) = (selected.signal(), selected.clone());
                let content = rows
                    .render
                    .borrow()
                    .as_ref()
                    .map(|render| render(item, index));
                let mut row = Row::new()
                    .padding_x(Spacing::S3)
                    .padding_y(Spacing::S2)
                    .nav_selected(move || shown.get() == Some(index))
                    .reveal_when(by_keyboard)
                    .on(EventKind::PointerEnter, move |_| {
                        if user.current() != Some(index) {
                            pointed.set(true);
                            user.user_changed(Some(index));
                        }
                    })
                    .on_click(move |_| {
                        if let Some(choose) = choose.choose.borrow().as_ref() {
                            choose(index);
                        }
                    })
                    .child(content);
                if let Some(width) = rows.border.get() {
                    // syntax-ok: the caller's own `border_width`, handed to each row as written.
                    row = row.border_width(width);
                }
                let menu = rows
                    .menu
                    .borrow()
                    .as_ref()
                    .and_then(|menu| menu(item, index));
                if let Some(menu) = menu {
                    use crate::builders::MenuExt;
                    row = row.context_menu(menu);
                }
                // The row this index has now — what `selected_item` names.
                row_ids
                    .borrow_mut()
                    .insert(index, crate::Component::base(&row).focus_id());
                Slot::new(row, measured.clone())
            }
        };
        // The room of the items not built, above and below — a box as tall as they would be.
        let room = |height: Signal<f64>| {
            Flex::column()
                .shrink(0.0)
                .height(move || Length::Px(height.get() as f32))
        };
        let content = Flex::column()
            .width(Length::FULL)
            .child(room(above))
            .child(crate::builders::BoundChildren::new(read, make))
            .child(room(below));
        let scroll = signal(0.0);
        let region = ScrollRegion::new()
            // The row already owns its vertical padding. Another inset would
            // clip the last row of an exactly measured viewport.
            .padding_y(Spacing::S0)
            .scroll_offset(scroll)
            .width(Length::FULL)
            .shrink(1.0)
            .child(content);
        let mut list = Self {
            base: Base::container().one_child(),
            items,
            rows,
            selected,
            window,
            scroll,
            measured,
            item_h: 0.0,
            pending_row: None,
            above,
            below,
            by_keyboard,
            pointed,
            row_ids,
        };
        list.base
            .fill_content(None, crate::WidgetModel::new(region));
        list.direction(Direction::Column)
            // It gives way in a short box — below its content's height, which is what lets the
            // region inside scroll instead of the list running off the box.
            .shrink(1.0)
            .min_height(Length::Px(0.0))
    }

    /// **What else can be done with an item** — its row declares the menu, so a right-click
    /// anywhere on the row opens it, and the keyboard's menu action does when the row is the
    /// selected one (a field holding the keyboard names it with
    /// [`selected_item`](List::selected_item)). `None` for an item with nothing more.
    ///
    /// ```ignore
    /// List::new(sessions).render_item(row).item_menu(|session, _| Some(session_menu(session)))
    /// ```
    pub fn item_menu(
        self,
        menu: impl Fn(&T, usize) -> Option<crate::widgets::ContextMenu> + 'static,
    ) -> Self {
        *self.rows.menu.borrow_mut() = Some(Rc::new(menu));
        self
    }

    /// **The widget for one item** — `|item, index| …`, any widget. Called only for the items in
    /// view and a few beyond each edge.
    pub fn render_item<C: IntoComponent>(self, render: impl Fn(&T, usize) -> C + 'static) -> Self {
        *self.rows.render.borrow_mut() = Some(Rc::new(move |item, index| {
            render(item, index).into_component()
        }));
        self
    }

    /// **The selected position**, in your signal. Unset, the list keeps its own.
    pub fn selected(self, selected: Signal<Option<usize>>) -> Self {
        self.selected.control(selected, &self.base);
        self
    }

    /// **The selected row, by its identity** — what a field that keeps the keyboard while the
    /// arrows move through this list hands to
    /// [`active_descendant`](crate::builders::FocusExt::active_descendant), so the keyboard's menu
    /// action opens the selected row's menu.
    pub fn selected_item(&self) -> impl Fn() -> Option<u64> + 'static {
        let (selected, ids) = (self.selected.signal(), self.row_ids.clone());
        let (window, items) = (self.window, self.items);
        move || {
            let at = selected.get_untracked()?;
            let (start, end) = window.get_untracked();
            if !(start..end).contains(&at) || items.with_untracked(|items| at >= items.len()) {
                return None;
            }
            ids.borrow().get(&at).copied()
        }
    }

    /// **What choosing a row does** — Enter on the selected row, or a click. Gets its position.
    pub fn on_choose(self, choose: impl Fn(usize) + 'static) -> Self {
        *self.rows.choose.borrow_mut() = Some(Rc::new(choose));
        self
    }

    /// **The width of the selected row's outline** — the same builder
    /// [`Row::border_width`](crate::widgets::Row::border_width) is. Unset, the theme's ring.
    pub fn border_width(self, width: impl Into<BorderToken>) -> Self {
        self.with_border(Some(width.into()))
    }

    fn with_border(self, width: Option<BorderToken>) -> Self {
        if width.is_some() {
            self.rows.border.set(width);
        }
        self
    }

    /// **How many items it shows before it scrolls** — its height is that many of its items,
    /// measured, so a list of rows of any height shows exactly that many. A count, or a value that
    /// changes (a `Signal<usize>`, a function reading signals). Unset, it is as tall as its
    /// container lets it be.
    ///
    /// HTML `<select size>`: how many rows show.
    pub fn visible_items(mut self, count: impl crate::builders::IntoLive<usize>) -> Self {
        self.base.limit_rows(count.into_live());
        self
    }
}

const BORDER_WIDTH: &str = "border_width";

/// The list SDK sends pixels, including when a description carries its numbers as text.
fn described_border(key: &str, value: &crate::prop::PropInput) -> Option<BorderToken> {
    match key {
        BORDER_WIDTH => value.numeric_token(),
        _ => None,
    }
}

/// **What a description may set on a list** — written out because the list is generic over its
/// items, which the generating macro does not take; the same two lists it would produce.
impl<T: Clone + Eq + std::hash::Hash + 'static> crate::prop::SetProp for List<T> {
    const PROP_NAMES: &'static [&'static str] = &[BORDER_WIDTH];
    const HOST_ONLY_BUILDERS: &'static [&'static str] = &[
        // A closure; a description's items are its children.
        "render_item",
        // A live signal; a description says `selected` as a position, read by realize.
        "selected",
        // A closure; a description binds the `activate` event.
        "on_choose",
    ];

    fn set_prop(self, key: &str, value: &crate::prop::PropInput) -> Self {
        self.with_border(described_border(key, value))
    }

    fn accepts_prop(key: &str, value: &crate::prop::PropInput) -> bool {
        described_border(key, value).is_some()
    }
}

#[crate::lifecycle]
impl<T: Clone + Eq + std::hash::Hash + 'static> List<T> {
    fn on_mount(&self) {
        crate::component::reaction::follow_before_measure(
            self,
            |list| {
                let shown = list.selected.signal();
                move || shown.get()
            },
            Self::follow_selection,
        );
    }
}

#[crate::widget]
impl<T: Clone + Eq + std::hash::Hash + 'static> Component for List<T> {
    crate::builders::retain_value!(selected);

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn remeasure(&mut self) {
        self.measured.borrow_mut().clear();
    }

    fn on_layout(&mut self) {
        self.place_window();
    }

    /// The arrows and `Ctrl+j`/`Ctrl+k` move the selection, Enter chooses it — when the keyboard is
    /// in the list, or on anything inside it that leaves them.
    fn on_event(&mut self, ev: &Event) -> Handled {
        match ev {
            Event::Widget(WidgetIntent::MenuDown) => self.step(true),
            Event::Widget(WidgetIntent::MenuUp) => self.step(false),
            Event::Widget(WidgetIntent::Activate) => {
                match (self.selected.current(), self.rows.choose.borrow().as_ref()) {
                    (Some(at), Some(choose))
                        if self.items.with_untracked(|items| at < items.len()) =>
                    {
                        choose(at)
                    }
                    _ => return Handled::No,
                }
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }
}

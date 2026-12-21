//! **The palette, composed** — an [`Overlay`] holding the query field over a scrolling list of
//! rows, laid out by the engine. The rows are a [`List`]: it builds only the rows on screen, draws
//! and moves the selection, and reports a choice; a row here is only what it shows. It is **built
//! once and kept**, following the palette's `open`: built again on each opening, every row's text
//! had to be measured again and the panel was slow to appear. Nothing here positions, measures or
//! hit-tests anything: the overlay places the panel, the scroll region scrolls and keeps the
//! selected row in view (`Row::reveal_when`), each row answers its own pointer, and the rows follow
//! the ranked results (`.child(results.map(..))`), keeping the ones still there.
//!
//! ```text
//! Overlay ─ Flex column, its width from the palette's size, capped at the window by the overlay
//!             ├ query Input (keeps its height)
//!             └ List of the results (as many rows as the size shows; gives way in a short window)
//! row: Row ─ Grid "auto 1fr auto": icon · title / description / detail · shortcuts (Keycaps)
//! ```

use crate::layout::metrics;
use std::cell::RefCell;
use std::rc::Rc;

use super::metrics::panel_metrics;
use super::row::row;
use crate::animation::Animation;
use crate::builders::{FocusExt, LayoutExt, LiveValue, Parent};
use crate::component::Component;
use crate::style::{Length, Spacing, WidgetSize};
use crate::widgets::{Flex, Glyph, Input, KeyCap, List, Overlay, OverlayPosition};
use heca_reactive::{Signal, SignalGet, SignalUpdate};

/// What a row shows, kept by the palette for as long as its command exists — so a row that leaves
/// the results and comes back is built again from the same signals, and a rename or a re-mark
/// written while it was away is what it shows.
pub(super) struct RowData {
    pub title: Signal<String>,
    pub title_marks: Signal<Vec<usize>>,
    pub description: Option<(String, bool)>,
    pub description_marks: Signal<Vec<usize>>,
    pub detail: Option<String>,
    pub icon: Option<Glyph>,
    pub chords: Vec<Vec<KeyCap>>,
    pub trailing: Option<Rc<dyn Fn() -> crate::WidgetModel>>,
    /// What the row shows instead of the standard one, when its command says.
    pub content: Option<Rc<dyn Fn() -> crate::WidgetModel>>,
    /// What else can be done with the row — its ⋯ button, right-click and keyboard menu.
    pub menu: Option<crate::widgets::ContextMenu>,
}

/// A row chosen by the pointer, by command index, for the palette to run on its next look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Choose(usize),
}

/// The signals and shared state the view reads, all owned by the palette.
#[derive(Clone)]
pub(super) struct ViewState {
    pub rows: Rc<RefCell<Vec<RowData>>>,
    /// The commands shown, in rank order — `(generation, index)`, so a list rebuilt from a live
    /// source makes new rows rather than keeping the old ones under the same index.
    pub results: Signal<Vec<(u64, usize)>>,
    /// The selected command, by index — what a row's description reads to reflow.
    pub selected: Signal<Option<usize>>,
    /// The selected row, by position in the results — the [`List`]'s selection.
    pub list_selected: Signal<Option<usize>>,
    pub picks: Signal<Option<Pick>>,
    pub size: Signal<WidgetSize>,
    pub open: Signal<Signal<bool>>,
    /// The query text: the field is built on it, so what is typed is written here.
    pub query: Signal<String>,
    pub placeholder: Signal<String>,
    /// The ⋯ button's tooltip when it opens a menu.
    pub menu_tip: Signal<String>,
}

/// The whole palette: the overlay and what it holds.
pub(super) fn view(state: &ViewState) -> Overlay {
    let list = {
        let rows = state.rows.clone();
        let (selected, results, picks) = (state.selected, state.results, state.picks);
        let size = state.size;
        let menu_tip = state.menu_tip;
        List::new(state.results)
            .render_item(move |&(_, index), _| {
                let rows = rows.borrow();
                match &rows[index].content {
                    Some(make) => make(),
                    None => crate::WidgetModel::new(row(&rows[index], index, selected, menu_tip)),
                }
            })
            // What else can be done with a row — declared on the row itself, so a right-click on it
            // and the keyboard's menu action on the selected one both find it.
            .item_menu({
                let rows = state.rows.clone();
                move |&(_, index), _| rows.borrow()[index].menu.clone()
            })
            .selected(state.list_selected)
            .on_choose(move |at| {
                if let Some(&(_, index)) = results.get_untracked().get(at) {
                    picks.set(Some(Pick::Choose(index)));
                }
            })
            // A flat one-pixel line over the selection's fill, as a pane's frame.
            .border_width(crate::style::BorderToken::theme(crate::measure!(
                widgets.command_palette.selection_border_width
            )))
            // As many rows as the palette's size shows before it scrolls.
            .visible_items(move || panel_metrics(size.get()).1)
    };
    // The focus stays in the field while the arrows move the selection; the keyboard acts on the
    // list's selected row — its menu opens on the keyboard's menu action.
    let selected_row = list.selected_item();
    let query = Input::new()
        .active_descendant(selected_row)
        .value(state.query)
        .placeholder(state.placeholder)
        .placeholder_on_focus(true)
        .width(Length::FULL);
    let open = state.open;
    let query_focus = query.base().scoped(|| heca_reactive::signal(false));
    LiveValue::live(move || open.get().get()).show_in(query_focus, query.base());
    let query = query.follow_focus(query_focus);
    // The panel's body: the query field over the list, as wide as the palette's size says. A
    // column, so in a short window the list gives way and the field keeps its height.
    let size = state.size;
    let body = Flex::column()
        .padding(Spacing::S3)
        .gap(Spacing::S2)
        .width(move || panel_metrics(size.get()).0)
        // Never taller than its share of the window, so it ends at about 60% of it; the list gives
        // way and scrolls.
        .max_height(|| Length::Percent(metrics().command_palette.panel_height_share))
        .child(crate::WidgetModel::new(query))
        .child(crate::WidgetModel::new(list));
    Overlay::new()
        // In the upper part of the window, so the list has room to grow downward.
        .position(OverlayPosition::Top)
        .panel(body)
        .on_outside_click(move || open.get_untracked().set(false))
        // A quick dissolve in and out — quicker than the default, so it is there as you type.
        .animation(Animation::Fade.duration(heca_theme::Timing::theme(|t| {
            t.widgets.command_palette.panel_fade
        })))
        .open(open.get_untracked())
}

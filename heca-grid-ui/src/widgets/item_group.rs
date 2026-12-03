//! [`ItemGroup`] — a collapsible group of rows: a clickable header (chevron + label) over the rows,
//! which fold away while it is closed. HTML `<details>` / `<summary>`.
//!
//! ```ignore
//! let open = signal(true);
//! ItemGroup::new("EXPLORER")
//!     .open(open)                           // the caller's value, written by every fold
//!     .child([row("src"), row("tests")])    // the rows, under the header
//! ```
//!
//! Presentation-only and domain-neutral: whether it is open is the caller's value
//! ([`open`](ItemGroup::open)) — a click on the header writes the new state into it, and sends
//! [`on_toggle`](ItemGroup::on_toggle)'s action with it, for a state an action owns; a closed
//! group's rows leave the layout (`display: none`), so they take no space.

use crate::builders::{EventExt, IntoLive, LayoutExt, Parent, PlaceExt, PresenceExt};
use crate::component::{Base, Component};
use crate::style::Direction;
use crate::widgets::{Flex, Label, Row, RowVariant};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

/// Chevron glyphs for open / closed.
const CHEVRON_OPEN: &str = "▾";
const CHEVRON_CLOSED: &str = "▸";

/// The part the rows go in, under the header.
const ROWS_AREA: &str = "item-group-rows";

/// A collapsible group: header row + foldable rows.
pub struct ItemGroup {
    base: Base,
    expanded: Signal<bool>,
    /// The action a fold sends, with the new state ([`on_toggle`](ItemGroup::on_toggle)).
    toggle: Signal<Option<heca_view::Intent>>,
}

#[heca_grid_ui_macros::props]
impl ItemGroup {
    /// A new open group titled `label`. Add rows with [`child`](Parent::child).
    /// The text is fixed or one that changes — the values [`Label::new`] takes.
    pub fn new(label: impl IntoLive<String>) -> Self {
        let expanded = signal(true);
        let toggle = signal(None::<heca_view::Intent>);
        let mut base = Base::container().child([
            crate::WidgetModel::new(
                Row::new()
                    .variant(RowVariant::List)
                    // A fold writes the new state into the caller's value and sends the caller's
                    // action with it.
                    .on_click(move |ev| {
                        let now = !expanded.get_untracked();
                        expanded.set(now);
                        if let Some(intent) = toggle.get_untracked() {
                            ev.dispatch(intent.arg("expanded", heca_view::PropValue::Bool(now)));
                        }
                    })
                    .child([
                        Label::new(move || chevron_for(expanded.get()).to_string()),
                        Label::new(label),
                    ]),
            ),
            crate::WidgetModel::new(
                Flex::column()
                    .area(ROWS_AREA)
                    .hidden(move || !expanded.get()),
            ),
        ]);
        base.style.layout.direction = Direction::Column;
        Self {
            base: base.content_area(ROWS_AREA),
            expanded,
            toggle,
        }
    }

    /// **Whether it is open** — the caller's value. A `Signal<bool>` is written when the header
    /// folds it; a fixed or derived value is shown, and a fold shows the other state until that
    /// value changes. Default: open.
    ///
    /// HTML `<details open>`.
    #[heca_grid_ui_macros::prop]
    pub fn open(self, open: impl IntoLive<bool>) -> Self {
        open.into_live().bind(&self.expanded, &self.base);
        self
    }

    /// **The action a fold sends**, for an open state an action owns. Sent with `expanded`, the new
    /// state, to the listener of whatever holds the group — as `on_press` sends its action.
    ///
    /// ```ignore
    /// ItemGroup::new("EXPLORER").open(is_open).on_toggle(Intent::new("fold_explorer"))
    /// ```
    #[heca_grid_ui_macros::host_only("an event — a description binds it with `on(\"toggle\", ..)`")]
    pub fn on_toggle(self, intent: heca_view::Intent) -> Self {
        self.toggle.set(Some(intent));
        self
    }
}

fn chevron_for(open: bool) -> &'static str {
    if open { CHEVRON_OPEN } else { CHEVRON_CLOSED }
}

impl Component for ItemGroup {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl LayoutExt for ItemGroup {}
impl Parent for ItemGroup {}

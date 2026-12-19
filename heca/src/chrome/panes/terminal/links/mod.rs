//! A terminal's hyperlinks as pick targets. Cell spans determine membership; the same padded
//! cell geometry as the text determines placement. The layer never takes pointer input.

mod link_target;

use super::viewport::Viewport;
use heca_config::theme::Padding;
use heca_core::backend::HyperlinkSpan;
use heca_grid_ui::builders::{LayoutExt, MapChildren, Parent, PlaceExt, PresenceExt};
use heca_grid_ui::component::{Component, View};
use heca_grid_ui::style::Length;
use heca_grid_ui::widgets::{Flex, Grid};
use heca_reactive::{Signal, SignalGet, SignalWith, create_memo};
use link_target::target;

/// The link picker's own set, separate from the ordinary `prefix+/` targets.
pub(crate) const LINK_SCOPE: &str = "links";

#[cfg(test)]
thread_local! { pub(super) static PROJECTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct LinkTargets {
    links: Signal<Vec<HyperlinkSpan>>,
    viewport: Signal<Option<Viewport>>,
    padding: Signal<Padding>,
}

impl View for LinkTargets {
    fn render(&self) -> impl Component {
        let Self {
            links,
            viewport,
            padding,
        } = *self;
        let cell = create_memo(move |_| viewport.get().map_or((0., 0.), |v| v.cell));
        Grid::new()
            .fill_parent()
            .template_column("auto 1fr")
            .template_row("auto 1fr")
            .template_area(["inset .", ". cells"])
            .pointer_transparent(true)
            .overflow(heca_grid_ui::Overflow::Clip)
            .child(
                Flex::row()
                    .area("inset")
                    .width(move || padding.with(|p| Length::from(p.left)))
                    .height(move || padding.with(|p| Length::from(p.top))),
            )
            .child(links.map(move |span| target(span, cell)))
    }
}

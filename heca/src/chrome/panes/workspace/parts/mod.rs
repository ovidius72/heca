//! The non-pane children between the columns and floats, in paint and hit-test order.

use super::{
    PickMark, WorkspaceModel, build_edge, dividers, pick_key, pick_mark, pick_rect, place_key,
};
use heca_core::layout::{PlaceKind, Rectangle};
use heca_grid_ui::{
    IdentityExt, WidgetModel,
    widgets::{EdgeLine, LandingSlot},
};
use heca_reactive::ReadSignal;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Part {
    Edge(dividers::Edge),
    Drop(PlaceKind),
    Pick(PickMark),
}

impl Part {
    pub(super) fn key(self) -> String {
        match self {
            Self::Edge(edge) => edge.name(),
            Self::Drop(place, ..) => place_key(place),
            Self::Pick(mark) => pick_key(&mark),
        }
    }

    pub(super) fn build(
        self,
        width: ReadSignal<f32>,
        line: impl Fn() -> EdgeLine + 'static,
    ) -> WidgetModel {
        let name = self.key();
        match self {
            Self::Edge(edge) => build_edge(width, edge).key(name).into(),
            Self::Drop(_) => LandingSlot::new()
                .accepting(crate::chrome::PANE_DRAG_KIND)
                .edge(true)
                .line(line)
                .key(name)
                .into(),
            Self::Pick(mark) => pick_mark(&mark, &name),
        }
    }
}

pub(super) fn placed(model: &WorkspaceModel) -> Vec<(Part, Rectangle, Option<EdgeLine>)> {
    let mut parts: Vec<_> = dividers::edges(model)
        .into_iter()
        .map(|(edge, rect)| (Part::Edge(edge), rect, None))
        .collect();
    if model.pick.is_empty() {
        parts.extend(model.places.iter().map(|p| {
            (
                Part::Drop(p.kind),
                p.zone,
                Some(if p.upright() {
                    EdgeLine::Upright(p.line_share() as f32)
                } else {
                    EdgeLine::Flat(p.line_share() as f32)
                }),
            )
        }));
    }
    parts.extend(
        model
            .pick
            .iter()
            .filter_map(|mark| Some((Part::Pick(*mark), pick_rect(mark, model)?, None))),
    );
    parts
}

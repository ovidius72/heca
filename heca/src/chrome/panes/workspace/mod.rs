//! The retained workspace: a column list, its drag and pick targets, then the floating panes.
//! Structure and placements are separate live inputs. Content belongs to its pane identity.

mod dividers;
mod edge;
mod find;
mod model;
mod parts;
mod pick_mark;
mod rect;
mod transfer;
mod values;
mod workspace_surface;

use edge::build_edge;
pub(crate) use find::{
    offer_to_columns, pane_node, pane_node_mut, workspace_node, workspace_node_mut,
};
pub(crate) use model::{PaneEntry, PickMark, WorkspaceModel};
use pick_mark::pick_mark;
pub use rect::WorkspaceRect;
pub use values::{ColumnValues, WorkspaceValues};

use crate::chrome::HeaderEnv;
use crate::chrome::panes::pane::PaneCallbacks;
use heca_core::layout::Rectangle;
use std::rc::Rc;
pub(crate) use workspace_surface::WorkspaceSurface;

pub(crate) const WORKSPACE_KEY: &str = "heca.workspace";
pub(crate) const WORKSPACE_SEAT: &str = "heca.workspace.seat";

/// Window-specific actions and factories. Not stored in the workspace projection.
pub(crate) struct PaneMount {
    pub(crate) pane: PaneCallbacks,
    pub(crate) header_env: Option<Rc<HeaderEnv>>,
    pub(crate) registered: Rc<RegisteredContent>,
}

pub(crate) type RegisteredContent =
    dyn Fn(&crate::entry::widgets::ManagedWidget) -> heca_grid_ui::WidgetModel;

/// Coordinates content transfers; the View receives only `values`.
pub(crate) struct MountedWorkspace {
    pub(crate) values: WorkspaceValues,
    seats: transfer::Seats,
    mount: PaneMount,
}

impl MountedWorkspace {
    pub(crate) fn new(values: WorkspaceValues, mount: PaneMount) -> Rc<Self> {
        Rc::new(Self {
            values,
            mount,
            seats: Default::default(),
        })
    }

    pub(crate) fn contains(&self, id: heca_core::layout::PaneId) -> bool {
        self.seats.contains(id)
    }
    pub(crate) fn project<'a>(
        &self,
        model: &WorkspaceModel,
        tree: impl FnOnce() -> &'a mut heca_grid_ui::Base,
    ) {
        let moving = self.seats.prepare(model, &self.mount, self.values.looks());
        let root = heca_reactive::batch(|| {
            self.values.publish(model).then(|| {
                let root = tree();
                self.seats.lift(moving, root);
                root
            })
        });
        if let Some(root) = root {
            heca_grid_ui::reconcile::settle_children(root);
            self.seats.finish(root, self.values.looks());
        }
    }
}

fn pick_key(mark: &PickMark) -> String {
    match mark {
        PickMark::Gap { at, .. } => pick_gap_key(*at),
        PickMark::Row { col, row, .. } => pick_row_key(*col, *row),
        PickMark::Column(col) => pick_column_key(*col),
    }
}
fn pick_row_key(col: usize, row: usize) -> String {
    format!("pick:row:{col}:{row}")
}
fn place_key(kind: heca_core::layout::PlaceKind) -> String {
    match kind {
        heca_core::layout::PlaceKind::Gap(at) => crate::chrome::slot_key(at),
        heca_core::layout::PlaceKind::Row { col, row } => crate::chrome::row_key(col, row),
    }
}
fn pick_gap_key(at: usize) -> String {
    format!("pick:gap:{at}")
}
fn pick_column_key(col: heca_core::layout::ColumnId) -> String {
    format!("pick:col:{}", col.0)
}
fn pick_rect(mark: &PickMark, model: &WorkspaceModel) -> Option<Rectangle> {
    use heca_core::layout::PlaceKind;
    let place = |kind| model.places.iter().find(|p| p.kind == kind).map(|p| p.rect);
    match mark {
        PickMark::Gap { at, .. } => place(PlaceKind::Gap(*at)),
        PickMark::Row { col, row, .. } => place(PlaceKind::Row {
            col: *col,
            row: *row,
        }),
        PickMark::Column(id) => model
            .columns
            .iter()
            .find(|c| c.col_id == *id)
            .map(|c| rect::box_of(c.x, c.y, c.w, c.h)),
    }
}

#[cfg(test)]
mod tests;

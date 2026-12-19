//! The live values of the workspace shown by one window. The layout engine supplies the
//! geometry; this projection owns no layout algorithm, widgets or content factories.

use super::{
    WorkspaceModel,
    parts::{self, Part},
    rect::{WorkspaceRect, box_of, relative},
};
use crate::chrome::panes::pane_header::PaneHeaderInput;
use heca_core::layout::{ColumnId, PaneId, Rectangle};
use heca_reactive::{
    KeyedVec, Memo, ReadSignal, Signal, SignalGet, SignalUpdate, SignalWith, create_memo, signal,
};
use std::rc::Rc;

/// Live inputs of a column while it is present in this window's workspace.
#[derive(Clone, Copy)]
pub struct ColumnValues {
    rect: Signal<Rectangle>,
    panes: Signal<Vec<PaneId>>,
    target: Signal<Option<PaneId>>,
}

impl ColumnValues {
    /// Placement in the visible workspace, in this window only.
    pub fn rect(self) -> WorkspaceRect {
        WorkspaceRect::new(self.rect.read_only())
    }
    /// The pane identities in visual order. Geometry and renames never invalidate this list.
    pub fn pane_ids(self) -> ReadSignal<Vec<PaneId>> {
        self.panes.read_only()
    }
    pub(super) fn pick(self) -> ReadSignal<Option<PaneId>> {
        self.target.read_only()
    }
}

struct Values {
    scope: heca_reactive::Scope,
    area: Signal<Rectangle>,
    working_width: Signal<f32>,
    columns: KeyedVec<ColumnId, ColumnValues>,
    ids: Memo<Vec<ColumnId>>,
    roots: Signal<Vec<(ColumnId, bool)>>,
    floats: Signal<Vec<PaneId>>,
    pane_rects: KeyedVec<PaneId, Signal<Rectangle>>,
    looks: KeyedVec<PaneId, Signal<crate::chrome::panes::pane::PanePresentation>>,
    metadata: KeyedVec<PaneId, (Signal<PaneHeaderInput>, Memo<String>)>,
    parts: Signal<Vec<Part>>,
    part_rects: KeyedVec<Part, PartGeometry>,
}
#[derive(Clone, Copy)]
struct PartGeometry {
    rect: Signal<Rectangle>,
    line: Signal<Option<heca_grid_ui::widgets::EdgeLine>>,
}
impl Drop for Values {
    fn drop(&mut self) {
        self.scope.dispose();
    }
}

/// Read-only handles to one window's active workspace. Cloning the projection shares its
/// signals; two windows showing the same session always have separate projections.
#[derive(Clone)]
pub struct WorkspaceValues(Rc<Values>);

impl PartialEq for WorkspaceValues {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl std::fmt::Debug for WorkspaceValues {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WorkspaceValues")
    }
}

impl Default for WorkspaceValues {
    fn default() -> Self {
        let scope = heca_reactive::Scope::new();
        heca_reactive::with_scope(scope, || {
            let columns = KeyedVec::new();
            let roots: Signal<Vec<(ColumnId, bool)>> = signal(Vec::new());
            Self(Rc::new(Values {
                scope,
                ids: create_memo(move |_| roots.get().into_iter().map(|(id, _)| id).collect()),
                columns,
                roots,
                area: signal(Rectangle::from_size(Default::default())),
                working_width: signal(0.0),
                floats: signal(Vec::new()),
                pane_rects: Default::default(),
                looks: Default::default(),
                metadata: Default::default(),
                parts: signal(Vec::new()),
                part_rects: Default::default(),
            }))
        })
    }
}

impl WorkspaceValues {
    /// Content area in window coordinates.
    pub fn rect(&self) -> WorkspaceRect {
        WorkspaceRect::new(self.0.area.read_only())
    }
    /// Ordered column IDs, independent of geometry.
    pub fn column_ids(&self) -> Memo<Vec<ColumnId>> {
        self.0.ids
    }
    /// Handles for a visible column, valid while the column is present.
    pub fn column(&self, id: ColumnId) -> Option<ColumnValues> {
        self.0.columns.get_untracked(&id)
    }
    /// Floating panes in stacking order.
    pub fn floating_ids(&self) -> ReadSignal<Vec<PaneId>> {
        self.0.floats.read_only()
    }
    /// The same pane's placement handle survives a change of parent.
    pub fn pane_rect(&self, id: PaneId) -> Option<WorkspaceRect> {
        self.0
            .pane_rects
            .get_untracked(&id)
            .map(|s| WorkspaceRect::new(s.read_only()))
    }
    /// Session title of a pane (custom name first), even while it isn't visible here.
    pub fn pane_title(&self, id: PaneId) -> Option<Memo<String>> {
        self.0.metadata.get_untracked(&id).map(|(_, title)| title)
    }
    pub(crate) fn header(&self, id: PaneId) -> ReadSignal<PaneHeaderInput> {
        self.0
            .metadata
            .get_untracked(&id)
            .expect("mounted pane has session metadata")
            .0
            .read_only()
    }

    pub(crate) fn clear_visible(&self) {
        let v = &self.0;
        heca_reactive::batch(|| {
            v.roots.set(Vec::new());
            v.floats.set(Vec::new());
            v.parts.set(Vec::new());
            v.columns.retain(|_| false);
            v.pane_rects.retain(|_| false);
            v.looks.retain(|_| false);
            v.part_rects.retain(|_| false);
        });
    }

    pub(crate) fn session_changed(&self, session: &heca_core::layout::Session) {
        let panes = session
            .workspaces
            .iter()
            .enumerate()
            .flat_map(|(ws_idx, ws)| {
                let tiled =
                    ws.scrolling
                        .columns
                        .iter()
                        .enumerate()
                        .flat_map(move |(col_idx, col)| {
                            col.panes.iter().map(move |p| {
                                (
                                    p.id,
                                    PaneHeaderInput::from_session(
                                        p,
                                        ws_idx,
                                        col_idx,
                                        col.is_zoomed() || col.is_full_width,
                                        false,
                                    ),
                                )
                            })
                        });
                tiled.chain(ws.floating_panes.iter().map(move |f| {
                    (
                        f.pane.id,
                        PaneHeaderInput::from_session(&f.pane, ws_idx, 0, false, true),
                    )
                }))
            });
        heca_reactive::batch(|| {
            self.0
                .metadata
                .reconcile(
                    panes,
                    |input| {
                        let meta = signal(input);
                        (meta, create_memo(move |_| meta.get().displayed_name()))
                    },
                    |(meta, _), input| meta.set(input),
                )
                .expect("unique session pane identities")
        });
    }
    /// Pane IDs are session-local. Do not retarget an old session's title signal to
    /// an unrelated pane with the same numeric ID after attaching or restarting.
    pub(crate) fn forget_session(&self) {
        self.0.metadata.retain(|_| false);
    }
    pub(super) fn parts(&self) -> ReadSignal<Vec<Part>> {
        self.0.parts.read_only()
    }
    pub(super) fn working_width(&self) -> ReadSignal<f32> {
        self.0.working_width.read_only()
    }
    pub(super) fn roots(&self) -> ReadSignal<Vec<(ColumnId, bool)>> {
        self.0.roots.read_only()
    }
    pub(super) fn looks(
        &self,
    ) -> &KeyedVec<PaneId, Signal<crate::chrome::panes::pane::PanePresentation>> {
        &self.0.looks
    }
    pub(super) fn part_geometry(
        &self,
        part: Part,
    ) -> (
        WorkspaceRect,
        impl Fn() -> heca_grid_ui::widgets::EdgeLine + use<>,
    ) {
        let geometry = self
            .0
            .part_rects
            .get_untracked(&part)
            .expect("a listed workspace part has its placement");
        (WorkspaceRect::new(geometry.rect.read_only()), move || {
            geometry.line.get().expect("a drop target has its line")
        })
    }

    /// True only when a child list changed. Updating a rectangle must not even borrow the tree.
    pub(super) fn publish(&self, model: &WorkspaceModel) -> bool {
        let v = &self.0;
        let mut structural = false;
        v.area.set(model.area);
        v.working_width.set(model.working_width);
        v.columns
            .reconcile(
                model.columns.iter().map(|c| (c.col_id, c)),
                |c| ColumnValues {
                    rect: signal(relative(box_of(c.x, c.y, c.w, c.h), model.area.loc)),
                    panes: signal(c.panes.iter().map(|p| p.pane_id).collect()),
                    target: signal(c.focus_pane),
                },
                |values, c| {
                    values
                        .rect
                        .set(relative(box_of(c.x, c.y, c.w, c.h), model.area.loc));
                    structural |=
                        publish_list(values.panes, c.panes.iter().map(|p| p.pane_id).collect());
                    values.target.set(c.focus_pane);
                },
            )
            .expect("unique layout column identities");
        structural |= publish_list(
            v.roots,
            model
                .columns
                .iter()
                .map(|c| (c.col_id, c.focus_pane.is_some()))
                .collect(),
        );
        let tiled = model.columns.iter().flat_map(|c| {
            let origin = heca_core::layout::Point::new(c.x.into(), c.y.into());
            c.panes
                .iter()
                .map(move |p| (p.pane_id, relative(box_of(p.x, p.y, p.w, p.h), origin)))
        });
        let floats = model.floats.iter().map(|p| {
            (
                p.pane_id,
                relative(box_of(p.x, p.y, p.w, p.h), model.area.loc),
            )
        });
        v.pane_rects
            .reconcile(tiled.chain(floats), signal, |s, r| s.set(r))
            .expect("each pane has one parent");
        structural |= publish_list(v.floats, model.floats.iter().map(|p| p.pane_id).collect());
        let parts = parts::placed(model);
        v.part_rects
            .reconcile(
                parts
                    .iter()
                    .map(|&(part, rect, line)| (part, (relative(rect, model.area.loc), line))),
                |(rect, line)| PartGeometry {
                    rect: signal(rect),
                    line: signal(line),
                },
                |g, (rect, line)| {
                    g.rect.set(rect);
                    g.line.set(line)
                },
            )
            .expect("unique workspace decoration identities");
        structural |= publish_list(v.parts, parts.into_iter().map(|(p, ..)| p).collect());
        structural
    }
}

fn publish_list<T: PartialEq + 'static>(list: Signal<Vec<T>>, next: Vec<T>) -> bool {
    if list.with_untracked(|current| *current == next) {
        return false;
    }
    list.update(|current| *current = next);
    true
}

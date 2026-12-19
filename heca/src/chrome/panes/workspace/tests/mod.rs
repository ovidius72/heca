use crate::chrome::panes::{column::ColumnShellModel, pane::PaneShellModel};
use std::cell::Cell;
use std::collections::HashMap;

use heca_core::layout::{ColumnId, PaneId, Point, Rectangle, Size};
use heca_grid_ui::IdentityExt;
use heca_grid_ui::builders::LayoutExt;
use heca_grid_ui::widgets::Flex;
use heca_grid_ui::{Component, LayoutEngine};

use super::*;
use crate::chrome::panes::pane::testing::{model_at, recording_callbacks};
use crate::chrome::panes::terminal::Terminal;

fn workspace(seams: PaneMount) -> (Rc<MountedWorkspace>, Flex) {
    let surface = MountedWorkspace::new(WorkspaceValues::default(), seams);
    let root = surface.values.rect().place(surface.values.body());
    (surface, root)
}
impl MountedWorkspace {
    fn publish(&self, model: &WorkspaceModel, root: &mut heca_grid_ui::Base) {
        self.project(model, || root)
    }
}

fn widget(seams: PaneMount, model: &WorkspaceModel) -> heca_grid_ui::WidgetModel {
    let (surface, mut root) = workspace(seams);
    surface.publish(model, root.base_mut());
    root.into()
}

impl PaneEntry {
    fn terminal(terminal: crate::chrome::panes::terminal::TerminalRef) -> Self {
        Self::new(move |_| {
            crate::chrome::panes::terminal::content::layout(None, terminal.node()).into()
        })
    }
}
fn seams() -> PaneMount {
    seams_following(heca_reactive::signal(None))
}

/// [`seams`] whose pane with the keyboard is `active` — the test's own value, set to move the
/// keyboard as the app's `set_active_pane` does.
fn seams_following(active: heca_reactive::Signal<Option<PaneId>>) -> PaneMount {
    PaneMount {
        pane: crate::chrome::panes::pane::testing::recording_callbacks_following(active).0,
        header_env: None,
        registered: Rc::new(|_| panic!("no registered factory in this fixture")),
    }
}

fn column(id: u64, x: f32, panes: &[(u64, f32, f32)]) -> ColumnShellModel {
    ColumnShellModel {
        col_id: ColumnId(id),
        x,
        y: 30.0,
        w: 300.0,
        h: 500.0,
        focus_pane: panes.first().map(|p| PaneId(p.0)),
        panes: panes
            .iter()
            .map(|(pane, top, h)| model_at(PaneId(*pane), x, 30.0 + top, 300.0, *h))
            .collect(),
    }
}

/// Two columns (the first holding two panes) and one float, in a content area that does not start
/// at the window's corner.
fn model(columns: Vec<ColumnShellModel>, floats: Vec<PaneShellModel>) -> WorkspaceModel {
    let panes: HashMap<PaneId, PaneEntry> = columns
        .iter()
        .flat_map(|c| &c.panes)
        .chain(&floats)
        .map(|p| {
            (
                p.pane_id,
                PaneEntry::terminal(Terminal::unbound().reference()),
            )
        })
        .collect();
    WorkspaceModel {
        working_width: 700.0,
        places: vec![],
        pick: vec![],
        area: Rectangle::new(Point::new(40.0, 30.0), Size::new(700.0, 500.0)),
        columns,
        floats,
        panes,
    }
}

/// The places the layout would open for a carried pane in [`two_columns`]: the gap between the
/// columns and the row between the first column's two panes — each with the box the layout gives.
fn open_places() -> Vec<heca_core::layout::Place> {
    use heca_core::layout::{Place, PlaceKind};
    let rect = |x: f64, y: f64, w: f64, h: f64| Rectangle::new(Point::new(x, y), Size::new(w, h));
    vec![
        Place {
            kind: PlaceKind::Gap(1),
            rect: rect(318.0, 30.0, 54.0, 500.0),
            zone: rect(318.0, 30.0, 54.0, 500.0),
        },
        Place {
            kind: PlaceKind::Row { col: 0, row: 1 },
            rect: rect(40.0, 270.0, 300.0, 0.0),
            zone: rect(40.0, 270.0, 300.0, 0.0),
        },
    ]
}

fn two_columns() -> WorkspaceModel {
    model(
        vec![
            column(1, 40.0, &[(10, 0.0, 240.0), (11, 250.0, 240.0)]),
            column(2, 350.0, &[(20, 0.0, 490.0)]),
        ],
        vec![],
    )
}

fn two_columns_and_a_float() -> WorkspaceModel {
    model(
        vec![
            column(1, 40.0, &[(10, 0.0, 240.0), (11, 250.0, 240.0)]),
            column(2, 350.0, &[(20, 0.0, 490.0)]),
        ],
        vec![model_at(PaneId(30), 200.0, 100.0, 250.0, 200.0)],
    )
}

/// The workspace as the window holds it: placed by its own props in a window-sized box, laid out.
fn laid_out(model: &WorkspaceModel) -> (Flex, heca_grid_ui::WidgetModel) {
    laid_out_with(model, seams())
}

/// The same, with the app's edges a test chooses — to see what a gesture asked the app for.
fn laid_out_with(model: &WorkspaceModel, seams: PaneMount) -> (Flex, heca_grid_ui::WidgetModel) {
    let (root, ws, _) = lay_out_retained(model, seams);
    (root, ws)
}

fn lay_out_retained(
    model: &WorkspaceModel,
    seams: PaneMount,
) -> (Flex, heca_grid_ui::WidgetModel, Rc<MountedWorkspace>) {
    let mut window = Flex::column().width(800.0).height(600.0);
    let (surface, mut ws) = workspace(seams);
    surface.publish(model, ws.base_mut());
    window = heca_grid_ui::builders::Parent::child(window, ws);
    LayoutEngine::new().compute(&mut window, heca_grid_ui::Size::new(800.0, 600.0));
    let ws = window.base_mut().children.remove(0);
    (window, ws, surface)
}

/// **Seat `ws` in the window root's workspace seat**, as the app does.
fn seat_ws(window: &mut Flex, ws: heca_grid_ui::WidgetModel) {
    crate::chrome::seat_in_window(window, &[super::WORKSPACE_SEAT], ws);
}

/// What painting `root` draws.
fn painted(root: &dyn Component) -> heca_grid_ui::Scene {
    let theme = heca_grid_ui::Theme::default();
    let mut scene = heca_grid_ui::Scene::new();
    heca_grid_ui::paint_child(root, &mut heca_grid_ui::PaintCx::new(&mut scene, &theme));
    scene
}

fn bounds(c: &dyn Component) -> (f64, f64, f64, f64) {
    let b = c.base().bounds;
    (b.loc.x, b.loc.y, b.size.w, b.size.h)
}

fn named<'a>(parent: &'a dyn Component, key: &str) -> &'a dyn Component {
    heca_grid_ui::node_with_key(parent, key).unwrap_or_else(|| panic!("no child {key}"))
}

mod carry;
mod idle;
mod picking;
mod placing;
mod pointer;
mod settle;
mod transfer;

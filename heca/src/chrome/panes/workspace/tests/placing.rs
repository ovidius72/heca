use super::*;

/// Exercise the production mount and post-measure projection, not just the body's layout.
#[test]
fn the_first_painted_frame_places_the_mounted_view_and_its_panes() {
    use heca_grid_ui::{
        IdentityExt, Theme,
        runtime::{WindowFrame, WindowHost, WindowTree},
    };
    struct Host {
        window: WindowTree<Flex>,
        surface: Rc<MountedWorkspace>,
        pending: Option<WorkspaceModel>,
    }
    impl WindowHost for Host {
        type Tree = Flex;
        fn ui_root(&mut self) -> &mut WindowTree<Flex> {
            &mut self.window
        }
        fn projection(&self) -> Option<fn(&mut Self)> {
            Some(|host| {
                if let Some(model) = host.pending.take() {
                    host.surface.project(&model, || {
                        heca_grid_ui::node_with_key_mut(host.window.tree_mut(), WORKSPACE_KEY)
                            .expect("view rendered during preliminary layout")
                            .base_mut()
                    })
                }
            })
        }
    }
    let values = WorkspaceValues::default();
    let surface = MountedWorkspace::new(values.clone(), seams());
    let mut root = crate::chrome::new_window_root();
    seat_ws(
        &mut root,
        values
            .rect()
            .place(WorkspaceSurface::new(values).key(WORKSPACE_SEAT))
            .into(),
    );
    let mut host = Host {
        window: WindowTree::new(root, Theme::default()),
        surface,
        pending: Some(two_columns_and_a_float()),
    };
    host.frame(Size::new(900.0, 720.0), 0.0);
    let ws = named(host.window.tree(), WORKSPACE_KEY);
    assert_eq!(bounds(ws), (40.0, 30.0, 700.0, 500.0));
    assert_eq!(bounds(named(ws, "pane:11")), (40.0, 280.0, 300.0, 240.0));
    assert_eq!(bounds(named(ws, "pane:30")), (200.0, 100.0, 250.0, 200.0));
}

#[test]
fn a_scroll_updates_placement_without_borrowing_or_reconciling_the_tree() {
    let (surface, mut root) = workspace(seams());
    let mut model = two_columns();
    surface.publish(&model, root.base_mut());
    let col = surface.values.column(ColumnId(1)).unwrap();
    let pane = surface.values.pane_rect(PaneId(10)).unwrap();
    let column_id = named(&root, "col:1").base().focus_id();
    let pane_id = named(&root, "pane:10").base().focus_id();
    model.columns[0].x += 20.0;
    for p in &mut model.columns[0].panes {
        p.x += 20.0
    }
    surface.project(&model, || panic!("a scroll reconciled the tree"));
    assert_eq!(col.rect().left()(), heca_grid_ui::Length::Px(20.0));
    assert_eq!(pane.left()(), heca_grid_ui::Length::ZERO);
    LayoutEngine::new().compute(&mut root, Size::new(800.0, 600.0));
    assert_eq!(bounds(named(&root, "pane:10")).0, 60.0);
    assert_eq!(named(&root, "col:1").base().focus_id(), column_id);
    assert_eq!(named(&root, "pane:10").base().focus_id(), pane_id);
}

/// **The workspace places its columns, their panes and its floats where the model says**, in window
/// coordinates, with the columns before the floats — so a float is on top.
#[test]
fn the_workspace_places_what_the_model_says() {
    let (_window, ws) = laid_out(&two_columns_and_a_float());

    assert_eq!(
        bounds(ws.as_ref()),
        (40.0, 30.0, 700.0, 500.0),
        "over the content area"
    );
    let first = named(ws.as_ref(), "col:1");
    assert_eq!(bounds(first), (40.0, 30.0, 300.0, 500.0));
    assert_eq!(bounds(named(first, "pane:11")), (40.0, 280.0, 300.0, 240.0));
    assert_eq!(
        bounds(named(named(ws.as_ref(), "col:2"), "pane:20")),
        (350.0, 30.0, 300.0, 490.0)
    );
    assert_eq!(
        bounds(named(ws.as_ref(), "pane:30")),
        (200.0, 100.0, 250.0, 200.0)
    );

    let order: Vec<_> = ws
        .base()
        .children
        .iter()
        .filter_map(|c| c.base().key.clone())
        .collect();
    assert_eq!(
        order,
        ["col:1", "col:2", "heca.seat.pane:30"],
        "columns, the places for a new column, then floats: later is on top, and no edge is seated \
         while one floats"
    );
}

/// **A pane that is still there keeps its widget; one that left goes; one that arrived is built.**
#[test]
fn panes_come_and_go_while_the_others_keep_their_widget() {
    let (surface, root) = workspace(seams());
    let mut ws: heca_grid_ui::WidgetModel = root.into();
    surface.publish(&two_columns_and_a_float(), ws.base_mut());
    // A mark only this instance of the pane carries.
    ws.base_mut().children[0].base_mut().children[0]
        .base_mut()
        .set_hidden(true);

    // Pane 11 leaves, pane 12 arrives, the float goes.
    let next = model(
        vec![
            column(1, 40.0, &[(10, 0.0, 240.0), (12, 250.0, 240.0)]),
            column(2, 350.0, &[(20, 0.0, 490.0)]),
        ],
        vec![],
    );
    surface.publish(&next, ws.base_mut());

    let first = &ws.base().children[0];
    let keys: Vec<_> = first
        .base()
        .children
        .iter()
        .filter_map(|c| c.base().key.clone())
        .collect();
    assert_eq!(keys, ["heca.seat.pane:10", "heca.seat.pane:12"]);
    assert!(
        first.base().children[0].base().style.layout.hidden,
        "pane 10 was not rebuilt"
    );
    let held = |ws: &dyn Component| {
        ws.base()
            .children
            .iter()
            .filter(|c| {
                c.base()
                    .key
                    .as_deref()
                    .is_some_and(|k| !k.starts_with("split:") && !k.starts_with("slot:"))
            })
            .count()
    };
    assert_eq!(held(ws.as_ref()), 2, "the float left");
}

/// A pane behind the sidebar gets no letter; a visible one does — and a column is visible when any
/// pane in it is.
#[test]
fn a_column_shows_a_letter_only_where_it_can_be_seen() {
    use super::find::column_view_seen;
    use crate::providers::workspaces::{column_key, pane_key};
    let (hidden, shown) = (PaneId(1), PaneId(2));
    let seen = |p: PaneId| p == shown;

    assert!(
        !column_view_seen(&[hidden], &pane_key(hidden), seen),
        "a covered pane"
    );
    assert!(
        column_view_seen(&[shown], &pane_key(shown), seen),
        "a visible pane"
    );
    assert!(
        !column_view_seen(&[hidden, shown], &pane_key(hidden), seen),
        "a covered pane in a column whose other pane shows — judged by its own view",
    );
    assert!(
        column_view_seen(&[hidden, shown], &column_key(ColumnId(1)), seen),
        "the column itself shows while any of its panes does",
    );
    assert!(
        !column_view_seen(&[hidden], &column_key(ColumnId(1)), seen),
        "a column entirely covered",
    );
}

/// **A float's terminal is drawn after the tiled one**: tree order is paint order, so the surface
/// of the pane that comes later in the workspace is later in the scene, and the flush draws it
/// over.
#[test]
fn a_floats_terminal_comes_after_the_tiled_ones_in_the_scene() {
    use heca_grid_ui::component::{PaintCx, paint_child};
    use heca_grid_ui::scene::{DrawCommand, HostDraw, Scene};

    let mut model = two_columns_and_a_float();
    for (pane, process) in [(10, 1), (20, 2), (30, 3)] {
        if let Some(entry) = model.panes.get_mut(&PaneId(pane)) {
            let terminal = crate::chrome::panes::terminal::testing::attached(process);
            *entry = PaneEntry::terminal(terminal.reference());
        }
    }
    let (window, ws) = laid_out(&model);
    let _keep = window;
    let theme = heca_grid_ui::theme::Theme::default();
    let mut scene = Scene::new();
    paint_child(ws.as_ref(), &mut PaintCx::new(&mut scene, &theme));

    let order: Vec<u64> = scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Host(h) => match h.draw {
                HostDraw::Surface { id } => Some(id),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert!(
        order.contains(&1) && order.contains(&3),
        "both are drawn: {order:?}"
    );
    assert_eq!(
        order.last(),
        Some(&3),
        "the float is last, so it is on top: {order:?}"
    );
}

/// **A frame that changes nothing builds no terminal.** The model is handed to the workspace every
/// frame; a pane that is still there keeps its node, so none is made for it. A node is made once,
/// for a pane that arrives.
#[test]
fn an_unchanged_workspace_builds_no_terminal_node() {
    let model = two_columns_and_a_float();
    let (surface, mut ws) = workspace(seams());
    let before = crate::chrome::panes::terminal::nodes_built();
    surface.publish(&model, ws.base_mut());
    assert_eq!(
        crate::chrome::panes::terminal::nodes_built() - before,
        4,
        "one node for each of the four panes"
    );
    let built = crate::chrome::panes::terminal::nodes_built();
    for _ in 0..20 {
        surface.publish(&model, ws.base_mut());
    }
    assert_eq!(
        crate::chrome::panes::terminal::nodes_built(),
        built,
        "twenty more frames of the same session built nothing"
    );
}

/// The managed workspace mounts, retains and delivers input to an ordinary component.
#[test]
fn ordinary_children_are_retained_in_tiled_and_floating_panes() {
    use heca_grid_ui::component::dispatch;
    use heca_grid_ui::event::{Event, PointerButton};
    use heca_grid_ui::widgets::{Button, Label};
    use heca_grid_ui::{EventExt, Parent};

    let mut model = two_columns_and_a_float();
    let mounted = Rc::new(Cell::new(0));
    let clicked = Rc::new(std::cell::RefCell::new(Vec::new()));
    for (id, key) in [
        (PaneId(10), "tiled-button"),
        (PaneId(30), "floating-button"),
    ] {
        let mounted = mounted.clone();
        let clicked = clicked.clone();
        model.panes.insert(
            id,
            PaneEntry::new(move |_| {
                mounted.set(mounted.get() + 1);
                let clicked = clicked.clone();
                heca_grid_ui::WidgetModel::new(
                    Flex::column()
                        .key("fixture")
                        .child(
                            Button::from(key)
                                .key(key)
                                .on_click(move |_| clicked.borrow_mut().push(id)),
                        )
                        .child(Label::new("Details").key("details")),
                )
            }),
        );
    }

    let (mut window, mut ws, surface) = lay_out_retained(&model, seams());
    surface.publish(&model, ws.base_mut());
    assert_eq!(mounted.get(), 2);
    window = heca_grid_ui::builders::Parent::child(window, ws);
    LayoutEngine::new().compute(&mut window, heca_grid_ui::Size::new(800.0, 600.0));

    let ws = named(&window, WORKSPACE_KEY);
    let tiled = named(named(ws, "col:1"), "pane:10");
    let floating = named(ws, "pane:30");
    let button_point = |pane: &dyn Component, key| {
        let body = heca_grid_ui::area(pane, "content").expect("pane body");
        let fixture = named(body, "fixture");
        assert_eq!(
            named(fixture, "details").text_summary().as_deref(),
            Some("Details")
        );
        let (x, y, w, h) = bounds(named(fixture, key));
        assert!(w > 0.0 && h > 0.0);
        Point::new(x + w * 0.25, y + h * 0.5)
    };
    let points = [
        button_point(tiled, "tiled-button"),
        button_point(floating, "floating-button"),
    ];
    for point in points {
        dispatch(
            &mut window,
            &Event::pointer_pressed(point, PointerButton::Left),
        );
        dispatch(
            &mut window,
            &Event::pointer_released(point, PointerButton::Left),
        );
    }
    assert_eq!(*clicked.borrow(), [PaneId(10), PaneId(30)]);

    model.columns[0].w = 260.0;
    model.columns[0].panes[0].w = 260.0;
    model.floats[0].w = 210.0;
    let ws = window
        .base_mut()
        .children
        .iter_mut()
        .find(|child| child.base().key.as_deref() == Some(WORKSPACE_KEY))
        .expect("workspace");
    surface.publish(&model, ws.base_mut());
    LayoutEngine::new().compute(&mut window, heca_grid_ui::Size::new(800.0, 600.0));
    let ws = named(&window, WORKSPACE_KEY);
    assert_eq!(bounds(named(named(ws, "col:1"), "pane:10")).2, 260.0);
    assert_eq!(bounds(named(ws, "pane:30")).2, 210.0);
    assert_eq!(mounted.get(), 2, "resizing preserves the mounted content");
}

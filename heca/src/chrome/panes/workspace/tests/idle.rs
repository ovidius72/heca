//! **Moving focus between panes leaves the workspace quiet**: after the few frames a change needs,
//! a frame that changes nothing asks for no more frames, animates nothing and books no wake.

use super::*;
use heca_grid_ui::FrameWalk as _;

/// What a frame asked of the host.
#[derive(Debug, PartialEq)]
struct Asked {
    /// Frames requested while it ran.
    frames: u32,
    /// A widget reported itself mid-animation.
    animating: bool,
    /// Seconds until a widget wants drawing, if any does.
    wake: Option<f32>,
    /// A terminal's scrollback controls changed, which asks the host for one more frame.
    controls_changed: bool,
}

const QUIET: Asked = Asked {
    frames: 0,
    animating: false,
    wake: None,
    controls_changed: false,
};

/// A window holding the workspace and its terminals, driven the way the host drives a frame.
struct Window {
    workspace: Rc<MountedWorkspace>,
    root: Flex,
    frames: heca_grid_ui::testing::Frames,
    terminals: Vec<crate::chrome::panes::terminal::Terminal>,
    /// The pane with the keyboard, as the frames follow it.
    active: heca_reactive::Signal<Option<PaneId>>,
}

impl Window {
    fn new() -> (Self, WorkspaceModel) {
        let frames = heca_grid_ui::testing::Frames::count();
        let mut root = crate::chrome::new_window_root();
        let active = heca_reactive::signal(None);
        let seams = seams_following(active);
        let (workspace, body) = workspace(seams);
        seat_ws(&mut root, body.into());
        // Terminals bound to their owner, as the host binds a pane's: they say what they ask for.
        let mut model = two_columns();
        let mut terminals = Vec::new();
        for (pane, id) in [(10, 1), (11, 2), (20, 3)] {
            let (terminal, _said) = crate::chrome::panes::terminal::testing::bound(id);
            if let Some(entry) = model.panes.get_mut(&PaneId(pane)) {
                *entry = PaneEntry::terminal(terminal.reference());
            }
            terminals.push(terminal);
        }
        (
            Self {
                workspace,
                root,
                frames,
                terminals,
                active,
            },
            model,
        )
    }

    /// One frame: the model handed over, the tree ticked, laid out and painted, the viewports shown.
    fn frame(&mut self, model: &WorkspaceModel) -> Asked {
        heca_grid_ui::frame_served();
        let workspace = self
            .root
            .base_mut()
            .children
            .iter_mut()
            .find(|c| c.base().key.as_deref() == Some(super::super::WORKSPACE_KEY))
            .expect("the workspace is seated");
        self.workspace.publish(model, workspace.base_mut());
        let animating = self.root.tick(heca_grid_ui::testing::FRAME_SECONDS);
        heca_grid_ui::settle_focus(&mut self.root);
        heca_grid_ui::LayoutEngine::new()
            .compute(&mut self.root, heca_grid_ui::Size::new(800.0, 600.0));
        let _ = painted(&self.root);
        let viewport = viewport();
        let controls_changed = self
            .terminals
            .iter()
            .fold(false, |any, t| t.show(&viewport) | any);
        Asked {
            frames: self.frames.asked(),
            animating,
            wake: self.root.next_redraw(),
            controls_changed,
        }
    }
}

fn viewport() -> crate::chrome::panes::terminal::Viewport {
    crate::chrome::panes::terminal::Viewport {
        rows: 12,
        scrollback_rows: 40,
        offset: 0,
        scrollbar: heca_config::appearance::ScrollbarVisibility::WhenNeeded,
        badge: true,
        cell: (8.0, 16.0),
        top_stable_row: 0,
        match_alpha: 64,
        current_match_alpha: 150,
        nominal_cell: (8.0, 16.0),
        open_link_modifier: heca_config::theme::ModifierKey::Super,
    }
}

/// The model with `pane` focused: its column's focus follows, and it is the active one.
fn focused_on(window: &Window, mut model: WorkspaceModel, pane: u64) -> WorkspaceModel {
    use heca_reactive::SignalUpdate as _;
    window.active.set(Some(PaneId(pane)));
    for column in &mut model.columns {
        if column.panes.iter().any(|p| p.pane_id == PaneId(pane)) {
            column.focus_pane = Some(PaneId(pane));
        }
    }
    model
}

#[test]
fn moving_focus_between_panes_does_not_keep_asking_for_frames() {
    let (mut window, model) = Window::new();
    let mut model = focused_on(&window, model, 10);
    for _ in 0..5 {
        window.frame(&model);
    }
    assert_eq!(
        window.frame(&model),
        QUIET,
        "settled before any focus moves"
    );
    for pane in [11, 20, 10, 20] {
        model = focused_on(&window, model, pane);
        window.frame(&model);
        let key = crate::chrome::pane_key(PaneId(pane));
        let id = heca_grid_ui::node_with_key(&window.root, &key)
            .unwrap()
            .base()
            .focus_id();
        assert!(heca_grid_ui::focus_component_by_id(&mut window.root, id));
        for _ in 0..4 {
            window.frame(&model);
        }
        for i in 0..4 {
            assert_eq!(
                window.frame(&model),
                QUIET,
                "frame {i} after focusing pane {pane}"
            );
        }
    }
}

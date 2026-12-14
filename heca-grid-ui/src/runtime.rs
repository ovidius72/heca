//! The retained tree of one window. The host owns the event loop and the GPU; the library
//! decides how to advance, measure and paint the tree.
use crate::builders::{AsWidget, LayoutTarget};
use crate::{Component, Event, FrameWalk, Handled, LayoutEngine, PaintCx, Scene, Size, Theme};

/// One window's UI, or a headless tree driven exactly like one. `T` retains its concrete type.
///
/// ```
/// use heca_grid_ui::{Label, Size, Theme, runtime::{WindowTree, WindowFrame}};
/// let mut ui = WindowTree::new(Label::new("Hello"), Theme::default());
/// let scene = ui.frame(Size::new(320.0, 100.0), 0.0);
/// assert!(scene.iter().any(|c| matches!(c, heca_grid_ui::DrawCommand::Text(t) if t.text == "Hello")));
/// ```
pub struct WindowTree<T> {
    tree: T,
    theme: Theme,
    size: Option<Size>,
    dirty: bool,
    measured: bool,
    moving: bool,
}

impl<T> WindowTree<T> {
    /// Keep the tree and its initial theme. The first frame always measures it.
    pub fn new(tree: T, theme: Theme) -> Self {
        Self {
            tree,
            theme,
            size: None,
            dirty: true,
            measured: false,
            moving: false,
        }
    }

    /// The retained content, e.g. for focus or a controller's model updates.
    pub fn tree(&self) -> &T {
        &self.tree
    }
    /// Mutable access to the same content; this does not rebuild or replace it.
    pub fn tree_mut(&mut self) -> &mut T {
        self.dirty = true;
        &mut self.tree
    }

    /// Use the current window theme, remeasuring if it differs.
    pub fn set_theme(&mut self, theme: &Theme) {
        if self.theme != *theme {
            self.theme.clone_from(theme);
            self.dirty = true;
        }
    }

    /// Request geometry on the next frame after a host-side change.
    pub fn invalidate_layout(&mut self) {
        self.dirty = true;
    }
    /// Whether this frame ran layout. A renderer with a persistent target can use this for damage.
    pub fn was_measured(&self) -> bool {
        self.measured
    }
    /// Whether advancing the tree reported an animation still running.
    pub fn is_animating(&self) -> bool {
        self.moving
    }
}

impl<T: AsWidget + LayoutTarget> WindowTree<T> {
    /// Route an input event through this tree; an unhandled event remains the host's to interpret.
    pub fn handle(&mut self, event: &Event) -> Handled {
        crate::dispatch(self.tree.layout_target(), event)
    }

    /// Advance the tree without painting, for a host that also schedules non-UI work.
    pub fn advance(&mut self, elapsed: f32) -> bool {
        self.moving = self.tree.layout_target().tick(elapsed);
        self.moving
    }

    /// Seconds until another UI frame: zero for continuous motion, `None` when idle.
    pub fn next_redraw(&self) -> Option<f32> {
        if self.moving {
            Some(0.0)
        } else {
            self.tree.widget().next_redraw()
        }
    }

    fn measure(&mut self, size: Size, force: bool) {
        let dirty = crate::take_needs_layout(self.tree.widget());
        if force || dirty || self.dirty || self.size != Some(size) {
            LayoutEngine::new()
                .theme(&self.theme)
                .compute(self.tree.layout_target(), size);
            self.size = Some(size);
            self.dirty = false;
            self.measured = true;
        }
    }
}

/// A window controller that needs its tree's measured boxes before painting. Ordinary trees
/// already have this implementation through [`WindowTree`]. This is not a widget lifecycle hook.
pub trait WindowHost: Sized {
    /// The retained tree's storage.
    type Tree: AsWidget + LayoutTarget;
    /// The root for this window. It is borrowed only for the library's own passes.
    fn ui_root(&mut self) -> &mut WindowTree<Self::Tree>;
    /// An optional controller update between measurement and final layout. No callback means
    /// there is no preliminary pass. Return one only when the controller needs fresh geometry.
    fn projection(&self) -> Option<fn(&mut Self)> {
        None
    }
}

impl<T: AsWidget + LayoutTarget> WindowHost for WindowTree<T> {
    type Tree = T;
    fn ui_root(&mut self) -> &mut WindowTree<T> {
        self
    }
}

/// The single frame operation on every [`WindowHost`], including [`WindowTree`] itself.
pub trait WindowFrame {
    /// Advance by `elapsed` seconds and return the entire scene at the logical window `size`.
    fn frame(&mut self, size: Size, elapsed: f32) -> Scene;
}

impl<H: WindowHost> WindowFrame for H {
    fn frame(&mut self, size: Size, elapsed: f32) -> Scene {
        let project = self.projection();
        self.ui_root().measured = false;
        if let Some(project) = project {
            self.ui_root().measure(size, true);
            project(self);
        }
        let root = self.ui_root();
        root.advance(elapsed);
        root.measure(size, project.is_some());
        let mut scene = Scene::new();
        crate::paint_child(
            root.tree.widget(),
            &mut PaintCx::new(&mut scene, &root.theme).with_viewport(size),
        );
        scene
    }
}

// A test can put an already borrowed tree through the same frame without wrapping its widgets.
impl AsWidget for &mut dyn Component {
    fn widget(&self) -> &dyn Component {
        &**self
    }
}
impl LayoutTarget for &mut dyn Component {
    fn layout_target(&mut self) -> &mut dyn Component {
        &mut **self
    }
}

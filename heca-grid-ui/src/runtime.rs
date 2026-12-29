//! The retained tree of one window. The host owns the event loop and the GPU; the library
//! decides how to advance, measure and paint the tree.
use crate::builders::{AsWidget, LayoutTarget};
use crate::component::FramePass;
use crate::{Component, Event, FrameWalk, Handled, LayoutEngine, PaintCx, Scene, Size, Theme};

/// A native host's context for `on_mount(&self, cx: &C)`. The host installs one per window
/// through [`WindowContext::install_mount_context`](crate::WindowContext::install_mount_context).
/// Applications using heca receive `heca::MountCx`; they do not implement this trait.
pub trait MountContext: std::any::Any {
    /// Lend an owner its effects together with this host's services. Hosts without
    /// additional effect-aware services can keep their context unchanged.
    #[doc(hidden)]
    fn in_mount<R>(
        &self,
        _effects: crate::component::MountEffects,
        visit: impl FnOnce(&Self) -> R,
    ) -> R
    where
        Self: Sized,
    {
        visit(self)
    }
    /// Forward a committed tree event to this window's bus. A standalone host with no
    /// event consumers need not install a bus to use its mount context.
    fn publish(&self, _event: crate::component::TreeEvent) {}
}
impl MountContext for crate::component::MountEffects {}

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
    observers: Option<crate::component::FrameObservers>,
    presentations: crate::component::retained_owner::Presentations,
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
            observers: None,
            presentations: Default::default(),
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

    /// Run framework input or lifecycle bookkeeping. These operations already
    /// mark the affected nodes when geometry changes, unlike raw tree edits.
    pub fn interact<R>(&mut self, update: impl FnOnce(&mut T) -> R) -> R {
        // An idle tree may receive its first update just after a requester was installed.
        if let Some(owner) = &self.observers {
            owner.connect_if_unbound();
        }
        update(&mut self.tree)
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
        let _window = self.enter();
        crate::dispatch(self.tree.layout_target(), event)
    }

    /// Advance the tree without painting, for a host that also schedules non-UI work.
    pub fn advance(&mut self, elapsed: f32) -> bool {
        let _window = self.enter();
        self.moving = self.tree.layout_target().tick(elapsed);
        self.moving
    }

    fn enter(&mut self) -> impl Drop + use<T> {
        let window = crate::component::intrinsic::enter_tree(self.tree.layout_target());
        self.observers = Some(crate::component::intrinsic::context().observers);
        window
    }

    /// Seconds until another UI frame: zero for continuous motion, `None` when idle.
    pub fn next_redraw(&self) -> Option<f32> {
        if self.moving {
            Some(0.0)
        } else {
            self.tree.widget().next_redraw()
        }
    }

    fn measure(&mut self, size: Size) {
        let dirty = crate::take_needs_layout(self.tree.widget());
        if dirty || self.dirty || self.size != Some(size) {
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
        let _window = self.ui_root().enter();
        let project = self.projection();
        self.ui_root().measured = false;
        if let Some(project) = project {
            self.ui_root().measure(size);
            project(self);
        }
        let root = self.ui_root();
        root.moving = FramePass::BeforePaint.walk(root.tree.layout_target(), elapsed, true);
        root.measure(size);
        let mount = crate::component::intrinsic::context();
        if mount.effects.flush() {
            crate::builders::apply_bound_tree(root.tree.layout_target());
            crate::component::reaction::run_due_tree(root.tree.layout_target());
            root.measure(size);
        }
        let mut scene = Scene::new();
        let mut cx = PaintCx::new(&mut scene, &root.theme).with_viewport(size);
        cx.observe_visibility = root.tree.widget().base().lifetime.observed_branch;
        crate::paint_child(root.tree.widget(), &mut cx);
        let mut events = Vec::new();
        crate::component::lifecycle::finish_frame(
            root.tree.layout_target(),
            &mut root.presentations,
            &mut events,
            &mut root.moving,
        );
        root.presentations.finish();
        if !events.is_empty()
            && let Some(host) = mount.host
        {
            for event in events {
                host.publish(event);
            }
        }
        if mount.effects.pending() {
            crate::request_frame();
        }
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

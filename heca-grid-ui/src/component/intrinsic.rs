//! Implementation interface shared by the widget, view and lifecycle attribute macros.

use super::Component;
use super::frame::FrameObservers;
use super::mount_effects::{EffectQueue, Fields, MountEffects};
use heca_reactive::{Scope, with_scope};
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Default)]
pub(crate) struct WindowMountContext {
    pub(crate) host: Option<Rc<dyn crate::runtime::MountContext>>,
    pub(crate) effects: EffectQueue,
    pub(crate) standalone: bool,
    pub(crate) observers: FrameObservers,
}

thread_local! {
    static CONTEXT: RefCell<WindowMountContext> = Default::default();
}

pub(crate) fn context() -> WindowMountContext {
    CONTEXT.with_borrow(Clone::clone)
}

pub(crate) fn set_context(context: WindowMountContext) {
    CONTEXT.replace(context);
}

pub(super) fn frame_observers() -> Option<FrameObservers> {
    CONTEXT.with_borrow(|cx| (cx.host.is_some() || cx.standalone).then(|| cx.observers.clone()))
}

/// Without installed window services, the retained root itself owns the queue. Nested layout
/// and input passes inherit it rather than treating a subtree as another window.
pub(crate) fn enter_tree(root: &mut dyn Component) -> impl Drop + use<> {
    struct Restore(Option<(EffectQueue, FrameObservers)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            if let Some((effects, observers)) = self.0.take() {
                CONTEXT.with_borrow_mut(|cx| {
                    cx.effects = effects;
                    cx.observers = observers;
                    cx.standalone = false;
                });
            }
        }
    }
    Restore(CONTEXT.with_borrow_mut(|cx| {
        if cx.host.is_some() || cx.standalone {
            cx.observers.connect();
            return None;
        }
        let lifetime = &mut root.base_mut().lifetime;
        let queue = lifetime
            .standalone_queue
            .get_or_insert_with(Default::default);
        let observers = lifetime
            .standalone_observers
            .get_or_insert_with(Default::default);
        observers.connect();
        cx.standalone = true;
        Some((
            std::mem::replace(&mut cx.effects, queue.clone()),
            std::mem::replace(&mut cx.observers, observers.clone()),
        ))
    }))
}

/// Called only for a mount method that takes its host's context. A context is borrowed, not
/// copied into the component or passed on to the children it renders.
#[track_caller]
pub fn with_context<C: crate::runtime::MountContext, R>(
    current: Option<&dyn Any>,
    use_context: impl FnOnce(&C) -> R,
) -> R {
    let Some(cx) = current.and_then(|host| host.downcast_ref::<C>()) else {
        panic!(
            "this window did not install the mount context `{}`",
            std::any::type_name::<C>()
        );
    };
    use_context(cx)
}

/// Per-instance storage, never shared between windows or keyed siblings. The resource is the
/// only type erased by a hook: different components return different owning guard types.
#[derive(Default)]
pub struct MountedHooks {
    pub(crate) visibility: bool,
    pub(crate) teardown: bool,
    resource: Option<Box<dyn Any>>,
    fields: Option<Rc<RefCell<Fields>>>,
}

pub(super) struct MountScope(Scope);

impl MountScope {
    pub(super) fn run<T: 'static>(make: impl FnOnce() -> T) -> (T, Self) {
        let scope = Self(Scope::new());
        (with_scope(scope.0, make), scope)
    }
}

impl Drop for MountScope {
    fn drop(&mut self) {
        self.0.dispose();
    }
}

impl MountedHooks {
    pub(super) fn start(declared: Declaration<'_>, context: Option<&dyn Any>) -> Self {
        let mut hooks = Self::default();
        declared.run(PhaseKind::Mount(&mut hooks, context));
        hooks
    }

    pub(super) fn visibility(declared: Declaration<'_>, visible: bool) {
        declared.run(if visible {
            PhaseKind::Appear
        } else {
            PhaseKind::Disappear
        });
    }

    pub(super) fn end(declared: Declaration<'_>) {
        declared.run(PhaseKind::Unmount);
    }

    /// Generated from the methods actually declared, including a disappear-only observer.
    pub fn declare(&mut self, visibility: bool, teardown: bool) {
        self.visibility |= visibility;
        self.teardown |= teardown;
    }

    /// Run the declared hook in its own scope. Both it and the value returned live until
    /// after unmount, even if the caller keeps the detached widget.
    pub fn run_mount<T: 'static>(&mut self, mount: impl FnOnce() -> T) {
        // Tuple fields drop in order: the guard can still read values created in the hook.
        self.resource = Some(Box::new(MountScope::run(mount)));
    }

    /// Lend the hook its instance-owned effects beside any installed window services.
    pub fn run_mount_context<
        W: Definition + 'static,
        C: crate::runtime::MountContext,
        T: 'static,
    >(
        &mut self,
        owner: &W,
        host: Option<&dyn Any>,
        mount: impl FnOnce(&C) -> T,
    ) {
        let fields = Rc::default();
        let effects = MountEffects::new(owner, Rc::clone(&fields));
        self.run_mount(|| {
            if let Some(cx) = (&effects as &dyn Any).downcast_ref::<C>() {
                mount(cx)
            } else {
                with_context(host, |cx: &C| cx.in_mount(effects, mount))
            }
        });
        if !fields.borrow().is_empty() {
            self.fields = Some(fields);
        }
    }

    pub(super) fn retarget(&self, next: &(impl Definition + 'static)) {
        if let Some(fields) = &self.fields {
            fields.borrow().retarget(next);
        }
    }
}

/// An opaque declaration, not a way to invoke a hook. The macro binds the concrete receiver
/// before its caller erases the widget, view or controller type.
#[derive(Default)]
pub struct Declaration<'a> {
    binding: Option<(&'a dyn Any, Dispatch)>,
}

type Dispatch = fn(&dyn Any, PhaseKind<'_>);

impl<'a> Declaration<'a> {
    pub(crate) fn declared(&self) -> bool {
        self.binding.is_some()
    }
    pub fn bind(owner: &'a dyn Any, dispatch: Dispatch) -> Self {
        Self {
            binding: Some((owner, dispatch)),
        }
    }

    fn run(self, kind: PhaseKind<'_>) {
        if let Some((owner, dispatch)) = self.binding {
            dispatch(owner, kind);
        }
    }
}

pub enum PhaseKind<'a> {
    Mount(&'a mut MountedHooks, Option<&'a dyn Any>),
    Appear,
    Disappear,
    Unmount,
}

/// Generated on the concrete type by `#[view]` or `#[widget]`.
#[diagnostic::on_unimplemented(
    message = "use #[view] on a view, #[widget] on impl Component, or #[heca::provider] on impl Provider"
)]
pub trait Definition {
    fn intrinsic_hooks(&self) -> Declaration<'_>;
    /// Generated for views. Plain native widgets/providers do not exchange their props struct.
    fn visit_effect_fields(&self, _see: &mut dyn FnMut(&'static str, &dyn Any))
    where
        Self: 'static,
    {
    }
}

/// The macro resolves the inherent method on a type with hooks, or this fallback on a type
/// without them. The lookup happens *on the concrete type*, before placement erases it.
pub trait WithoutHooks {
    fn __heca_declared_lifecycle(&self) -> Declaration<'_> {
        Declaration::default()
    }
}
impl<T> WithoutHooks for T {}

/// The widget macro makes this witness private to its generated `Drop` implementation.
pub trait WidgetDrop: Component {
    type Witness;
}

pub fn dropping<T: WidgetDrop>(owner: &mut T, _: T::Witness) {
    super::lifecycle::unmount_node(owner);
}

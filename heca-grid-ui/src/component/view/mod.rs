//! **A component: a type with its properties and a `render()`** that returns its tree — React's
//! function component, SwiftUI's `View`, Flutter's `StatelessWidget`.
//!
//! ```ignore
//! #[heca_grid_ui::view]
//! #[derive(PartialEq)]
//! pub struct PaneTitle {
//!     head: Signal<RowHead>,
//!     #[optional]
//!     hint: Option<String>,                         // left out of `new`; a builder sets it
//! }
//!
//! impl View for PaneTitle {
//!     fn render(&self) -> impl Component {
//!         let head = self.head;                       // handed on, never read here
//!         Flex::row()
//!             .align("center")
//!             .gap(Spacing::S2)
//!             .child(StatusDot::new(head.status()))
//!             .child(Label::new(move || head.get().title))
//!     }
//! }
//!
//! Row::new().child(PaneTitle::new(head).hint("ssh").grow(1.0))   // placed like any widget
//! ```
//!
//! **The library calls `render()`, once per mount**, the first time the node is laid out. It never
//! runs again because a live value changed: a shape that changes is written with live builders
//! inside it. It runs again only when the component's holder hands it **different properties**
//! (they are compared, which is why a `View` is `PartialEq`, and why its properties are data —
//! behaviour is an [`Intent`](heca_view::Intent) value, never a closure). The new tree then takes the
//! place of the old one, and every node of the old tree that declared a `key` and has the same type at the same
//! keyed place in the new one is kept as it was — its values, focus, scroll and animation.
//!
//! **`render()` reads no live value**: it hands values to builders. A followed read inside it is
//! an error in debug builds and tests, said at the read, naming the component and the line.

use std::rc::Rc;

use crate::builders::IntoChildren as _;
use crate::component::{Base, Component};

/// Input can reach a view before layout. Its children can already handle
/// text then, but a control must not commit an unplaced replacement option.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewPhase {
    /// A handoff can be withdrawn before rendering. Keep the placement
    /// of the retained tree across any number of pending replacements.
    NeedsRender {
        previous_placed: bool,
    },
    NeedsLayout,
    Ready,
}

impl ViewPhase {
    pub(crate) fn needs_render(self) -> bool {
        matches!(self, Self::NeedsRender { .. })
    }

    fn was_placed(self) -> bool {
        match self {
            Self::NeedsRender { previous_placed } => previous_placed,
            Self::NeedsLayout => false,
            Self::Ready => true,
        }
    }
}

/// **A component**: its properties, and the tree they make — written as a props struct with
/// [`#[view]`](crate::view) and a `render()`; the library calls `render()` once per mount and again
/// only when its holder hands it new properties.
pub trait View: super::intrinsic::Definition + PartialEq + 'static {
    /// The tree these properties make. Return the concrete tree as `impl Component`: the
    /// component owns its values or live handles, so the caller can keep it after this borrow ends.
    fn render(&self) -> impl Component;
}

/// A layout view whose rendered container accepts the caller's children.
/// The children are real nodes, never cloned or stored in shared view properties.
pub trait ParentView: View {}

mod projection;
#[cfg(test)]
mod projection_tests;

/// **A [`View`] placed in the tree**: its properties and the tree its `render()` made. Transparent
/// to layout and to the picker, like [`Visibility`](crate::widgets::Visibility): it *is* the tree
/// inside it. What `#[heca_grid_ui::view]` turns a `View` into when it is placed.
pub struct Mounted<V: View> {
    base: Base,
    props: Rc<V>,
    /// Properties its holder handed it that differ from the ones it rendered, until it renders them.
    handed: Option<Rc<V>>,
    /// A keyed mount can receive props from a later render than its original base.
    props_scope: Option<Rc<RenderScope>>,
    /// Child builders run before layout, including for a replacement with equal properties.
    content: Vec<projection::Slot>,
}

/// Values created while rendering live as long as any of that render's nodes.
/// A nested view can also pass values from its parent's props to its children.
pub(crate) struct RenderScope {
    scope: heca_reactive::Scope,
    _parent: Option<Rc<RenderScope>>,
}

impl Drop for RenderScope {
    fn drop(&mut self) {
        self.scope.dispose();
    }
}

impl RenderScope {
    /// Build a tree and any value it exposes to its owner in a shared lifetime.
    /// Both a view and a live-list item can yield nodes retained by reconciliation.
    pub(crate) fn build<T: 'static>(
        parent: Option<Rc<Self>>,
        make: impl FnOnce() -> (T, crate::WidgetModel),
    ) -> (T, crate::WidgetModel) {
        let owner = Rc::new(Self {
            scope: heca_reactive::Scope::new(),
            _parent: parent,
        });
        let (value, mut tree) = heca_reactive::with_scope(owner.scope, make);
        owner.own(tree.as_mut());
        (value, tree)
    }

    pub(in crate::component) fn own(self: &Rc<Self>, node: &mut dyn Component) {
        let base = node.base_mut();
        if base.render_scope.is_some() {
            return;
        }
        base.render_scope = Some(self.clone());
        for child in &mut base.children {
            self.own(child.as_mut());
        }
    }
}

impl<V: View> Mounted<V> {
    /// `props`, to be rendered the first time the node is laid out.
    pub fn new(props: V) -> Self {
        Self::from_shared(Rc::new(props))
    }

    /// Mount the same application properties in another window, with a fresh identity, tree
    /// and scope. No widget state or handlers are copied between windows.
    pub fn from_shared(props: Rc<V>) -> Self {
        let mut base = Base::container();
        base.own_display = crate::component::OwnDisplay::View(component_name::<V>());
        base.view_phase = ViewPhase::NeedsRender {
            previous_placed: false,
        };
        Self {
            base,
            props,
            handed: None,
            props_scope: None,
            content: Vec::new(),
        }
    }

    /// **Its properties, changed before it is first rendered** — what a view's optional builders
    /// do (`#[optional]` fields of `#[heca_grid_ui::view]`). After the first render the properties
    /// are shared with the tree they made, so a change then is a new node handed to the holder.
    pub fn with_props(mut self, change: impl FnOnce(&mut V)) -> Self {
        match Rc::get_mut(&mut self.props) {
            Some(props) => change(props),
            // A builder runs on the node before it is placed; a rendered node is in the tree and
            // takes new properties only as a new node. Reaching here is a caller's mistake.
            None => debug_assert!(
                false,
                "an optional property was set on a component already rendered: hand its holder a \
                 new node instead"
            ),
        }
        self
    }

    fn take_content(&mut self, placed: bool) -> projection::Projection {
        if self.content.is_empty() {
            return projection::Projection::default();
        }
        let root = if placed {
            self.base
                .children
                .first_mut()
                .expect("a rendered view has a root")
                .as_mut()
                .projected_container()
        } else {
            &mut self.base
        };
        projection::Projection::take(root, std::mem::take(&mut self.content), placed)
    }

    /// **Render**: the first time, or again from the properties it was handed — the nodes the old
    /// tree held under their keys taking their places in the new one.
    fn render(&mut self) {
        if let Some(handed) = self.handed.take() {
            self.props = handed;
        }
        let parent = self
            .props_scope
            .clone()
            .or_else(|| self.base.render_scope.clone());
        let next = self.take_content(false);
        let (_, mut tree) = RenderScope::build(parent, || {
            heca_reactive::rendering(component_name::<V>(), || {
                ((), crate::WidgetModel::new(self.props.render()))
            })
        });
        if let Some(old) = std::mem::take(&mut self.base.children).into_iter().next() {
            crate::reconcile::carry_keyed(old, &mut tree);
        }
        self.content = next.install(&mut tree, projection::Projection::default());
        tree.attach(&mut self.base);
        self.base.view_phase = ViewPhase::NeedsLayout;
    }
}

/// Whether `before` and `after` were given the same properties where the `View` is placed — the
/// same ones, whatever their values.
fn same_given(before: &Base, after: &Base) -> bool {
    !after.style.gives_up(&before.style)
        && (after.grid_area.is_some() || before.grid_area.is_none())
}

/// The component's own name, as an error names it: `PaneTitle`, not its module path.
fn component_name<V>() -> &'static str {
    let full = std::any::type_name::<V>();
    let name = full.split('<').next().unwrap_or(full);
    name.rsplit("::").next().unwrap_or(name)
}

impl<V: ParentView> crate::builders::Parent for Mounted<V> {
    fn place_content(&mut self, slot: Option<&str>, children: impl crate::builders::IntoChildren) {
        self.content.push(projection::Slot::stage(
            &mut self.base,
            slot,
            children.deferred(),
        ));
    }
}

impl<V: View> Component for Mounted<V> {
    fn intrinsic_hooks(&self) -> super::intrinsic::Declaration<'_> {
        self.props.intrinsic_hooks()
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// Rendered when layout or input first needs the tree, and again after a property change.
    fn remeasure(&mut self) {
        if self.base.view_phase.needs_render() {
            self.render();
        }
    }

    fn on_layout(&mut self) {
        self.base.view_phase = ViewPhase::Ready;
    }

    fn prepare_projection(&mut self, previous: Option<&mut dyn Component>) {
        if !self.base.view_phase.needs_render() || self.content.is_empty() {
            return;
        }
        // A retained view owns reconciliation of its private children. A view with no
        // key needs to expose them to the enclosing reconciliation even with one fill.
        if self.content.len() == 1 && crate::reconcile::has_local_key(&self.base) {
            return;
        }
        // Count declarations, including empty fills. Only the layout knows
        // whether those fills append or replace one another.
        if let Some(old) = previous.and_then(|view| view.as_any_mut().downcast_mut::<Self>())
            && (!old.base.view_phase.needs_render() || old.handed.is_some())
            && old.props == self.props
        {
            let root = old
                .base
                .children
                .first_mut()
                .expect("mounted view root")
                .as_mut()
                .projected_container();
            self.content = self.take_content(false).stage(root, &mut self.base);
        } else {
            self.remeasure();
        }
    }

    fn projected_container(&mut self) -> &mut Base {
        self.remeasure();
        self.base
            .children
            .first_mut()
            .expect("a rendered view has a root")
            .as_mut()
            .projected_container()
    }

    fn hand_to(&mut self, kept: &mut dyn Component) {
        let Some(kept) = kept.as_any_mut().downcast_mut::<Self>() else {
            return;
        };
        let same = kept.props == self.props;
        let prepared = !self.base.view_phase.needs_render();
        let mounted = !kept.base.view_phase.needs_render() || kept.handed.is_some();
        if mounted {
            let mut next = self.take_content(prepared);
            let previous = kept.take_content(!kept.base.view_phase.needs_render());
            if prepared && !same {
                let old = kept.base.children.pop().expect("mounted view root");
                let root = self.base.children.first_mut().expect("prepared view root");
                crate::reconcile::carry_keyed(old, root);
                kept.props = self.props.clone();
                kept.handed = None;
                kept.content = next.install(root, previous);
            } else if same {
                kept.handed = None;
                kept.content = next.install(
                    kept.base.children.first_mut().expect("mounted view root"),
                    previous,
                );
            } else {
                kept.handed = Some(self.props.clone());
                // Stage beside the retained root until layout. Another move before
                // layout must see the real children, just as on the initial mount.
                next.reconcile(previous);
                kept.content = next.attach(&mut kept.base);
                std::mem::swap(&mut kept.base.bound, &mut self.base.bound);
            }
            if !prepared || same {
                std::mem::swap(&mut kept.base.children, &mut self.base.children);
            }
        } else {
            // The wrapper may be pending while a child moved into it is already mounted.
            kept.content = if prepared {
                let next = self.take_content(true);
                let root = self.base.children.first_mut().expect("prepared view root");
                next.install(root, kept.take_content(false))
            } else {
                crate::reconcile::carry_children(&mut kept.base, &mut self.base);
                std::mem::take(&mut self.content)
            };
            kept.props = self.props.clone();
            kept.handed = None;
        }
        kept.props_scope = self.base.render_scope.clone();
        kept.base
            .lifetime
            .retarget(kept.handed.as_deref().unwrap_or(&kept.props));
        // What it was given where it is placed lies on its root; a property no longer given there
        // is the root's own again only from a fresh render.
        let given_less = !same_given(&kept.base, &self.base);
        crate::reconcile::inherit_runtime(&mut kept.base, &mut self.base);
        std::mem::swap(&mut kept.base, &mut self.base);
        let previous_placed = self.base.view_phase.was_placed();
        kept.base.view_phase = if (!mounted && !prepared) || kept.handed.is_some() || given_less {
            ViewPhase::NeedsRender { previous_placed }
        } else if mounted && same && previous_placed {
            // An unrendered replacement may have been withdrawn. The original
            // tree is still here, including its private, unkeyed state.
            ViewPhase::Ready
        } else {
            ViewPhase::NeedsLayout
        };
    }
}

impl<V: View> Drop for Mounted<V> {
    fn drop(&mut self) {
        super::lifecycle::unmount_node(self);
    }
}

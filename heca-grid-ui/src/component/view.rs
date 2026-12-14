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
//!             .child(StatusDot::new(DotStatus::default()).status(move || head.get().status))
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
//! place of the old one, and every node of the old tree that declared a `key` and stands at the same
//! keyed place in the new one is kept as it was — its values, focus, scroll and animation.
//!
//! **`render()` reads no live value**: it hands values to builders. A followed read inside it is
//! an error in debug builds and tests, said at the read, naming the component and the line.

use std::rc::Rc;

use crate::builders::IntoChildren as _;
use crate::component::{Base, Component};

/// **A component**: its properties, and the tree they make — written as a props struct with
/// [`#[view]`](crate::view) and a `render()`; the library calls `render()` once per mount and again
/// only when its holder hands it new properties.
pub trait View: PartialEq + 'static {
    /// The tree these properties make — built once per mount, from values handed to builders.
    fn render(&self) -> impl Component + 'static;
}

/// **A [`View`] placed in the tree**: its properties and the tree its `render()` made. Transparent
/// to layout and to the picker, like [`Visibility`](crate::widgets::Visibility): it *is* the tree
/// inside it. What `#[heca_grid_ui::view]` turns a `View` into when it is placed.
pub struct Mounted<V: View> {
    base: Base,
    props: Rc<V>,
    /// Properties its holder handed it that differ from the ones it rendered, until it renders them.
    handed: Option<Rc<V>>,
    /// Where each render's values live. A render's own is freed with the next one, unless that one
    /// kept some of its nodes by key; all of them with the node.
    scopes: Vec<heca_reactive::Scope>,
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
        base.transparent = true;
        Self {
            base,
            props,
            handed: None,
            scopes: Vec::new(),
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

    /// **Render**: the first time, or again from the properties it was handed — the nodes the old
    /// tree held under their keys taking their places in the new one.
    fn render(&mut self) {
        if let Some(handed) = self.handed.take() {
            self.props = handed;
        }
        let scope = heca_reactive::Scope::new();
        let props = self.props.clone();
        let mut tree = heca_reactive::with_scope(scope, || {
            heca_reactive::rendering(component_name::<V>(), || {
                crate::WidgetModel::new(props.render())
            })
        });
        let old = std::mem::take(&mut self.base.children).into_iter().next();
        let carried = old.is_some_and(|old| crate::reconcile::carry_keyed(old, &mut tree));
        if !carried {
            self.scopes.drain(..).for_each(|scope| scope.dispose());
        }
        self.scopes.push(scope);
        let layout = tree.base().style.layout;
        super::wrap_transparently_as(&mut self.base, layout);
        tree.attach(&mut self.base);
    }
}

/// The component's own name, as an error names it: `PaneTitle`, not its module path.
fn component_name<V>() -> &'static str {
    let full = std::any::type_name::<V>();
    let name = full.split('<').next().unwrap_or(full);
    name.rsplit("::").next().unwrap_or(name)
}

impl<V: View> Component for Mounted<V> {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// Rendered on its first layout, and on the first after it was handed different properties.
    fn remeasure(&mut self) {
        if self.base.children.is_empty() || self.handed.is_some() {
            self.render();
        }
    }

    fn hand_to(&mut self, kept: &mut dyn Component) {
        if let Some(kept) = kept.as_any_mut().downcast_mut::<Self>()
            && kept.props != self.props
        {
            kept.handed = Some(self.props.clone());
        }
    }
}

impl<V: View> Drop for Mounted<V> {
    fn drop(&mut self) {
        // The tree goes first: its widgets hold values made in these scopes.
        self.base.children.clear();
        self.scopes.drain(..).for_each(|scope| scope.dispose());
    }
}

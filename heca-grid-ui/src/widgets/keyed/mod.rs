//! [`Keyed`] — a child that is **rebuilt only when its key changes**.
//!
//! Something whose content comes from state is often rebuilt every frame just to find out that
//! nothing changed: the tree is made, compared and thrown away. `Keyed` turns that around. The
//! author sums up what the content *is* in a key, supplies it with
//! [`show`](Keyed::show), and the build closure runs **only when the key differs from the one
//! already shown**. A frame in which nothing changed makes no widget at all.
//!
//! What the content *says* — a label's words — usually changes far more often than what it *is*, so
//! it is not part of the key. Hand the live words to the label when building it. Existing
//! descriptions that supply a `texts` map can still update explicitly named labels.
//!
//! It is a handle, like a `Terminal`-style widget: [`Clone`] gives another node for the **same**
//! content, so the one a tree holds and the one its owner keeps agree. A node placed anew holds no
//! tree yet, so it asks for the next `show` to build one — a rebuilt parent gets its child back.
//!
//! The tree built arrives in the node's own layout pass, before that pass reads it, so the frame
//! that asked for it also draws it.
//!
//! ```
//! use heca_grid_ui::{Label, widgets::Keyed};
//! use heca_reactive::{SignalUpdate, signal};
//! let cwd = signal(String::from("/project"));
//! let header = Keyed::new();
//! header.show("location", || Some(Label::new(cwd)));
//! cwd.set("/work".to_owned()); // the label follows; the shape key did not change
//! ```
//!
//! A description can send `{"kind":"keyed","props":{"content_key":"location"},
//! "children":[{"kind":"label","props":{"text":"/project"}}]}`. The bridge keeps the child
//! while its content key is unchanged.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::builders::LayoutExt;
use crate::component::{Base, Component};
use crate::style::{Direction, Length};

/// What a [`Keyed`] and every node placed for it share.
struct State {
    /// The key of the content most recently built, or `None` when the node now placed has none.
    key: RefCell<Option<String>>,
    /// None means no update; a pending empty slot removes the previous child.
    pending: RefCell<Option<Option<crate::WidgetModel>>>,
    /// Words to write, by the key of the widget that shows each.
    texts: RefCell<Vec<(String, String)>>,
    /// Whether the words changed since the node wrote them.
    texts_dirty: Cell<bool>,
    changed: heca_reactive::Signal<()>,
    scope: heca_reactive::Scope,
}

impl Drop for State {
    fn drop(&mut self) {
        self.scope.dispose();
    }
}

/// A child rebuilt only when its key changes. See the module docs.
pub struct Keyed {
    base: Base,
    state: Rc<State>,
}

impl Keyed {
    /// Nothing built yet.
    pub fn new() -> Self {
        let scope = heca_reactive::Scope::new();
        Self::with_state(Rc::new(State {
            key: Default::default(),
            pending: Default::default(),
            texts: Default::default(),
            texts_dirty: Cell::new(false),
            changed: heca_reactive::with_scope(scope, || heca_reactive::signal(())),
            scope,
        }))
    }

    fn with_state(state: Rc<State>) -> Self {
        let mut base = Base::container().one_child();
        base.relayout_on(state.changed);
        Self { base, state }
            // A strip across the room it is given, as tall as what it holds.
            .direction(Direction::Column)
            .width(Length::Percent(1.0))
            .height(Length::Auto)
    }

    /// **Show the content `key` stands for.** `build` makes it, and is called only when `key` is
    /// not the one already shown; `None` from it shows nothing. Returns whether it built.
    pub fn show<C: crate::builders::IntoComponent>(
        &self,
        key: impl Into<String>,
        build: impl FnOnce() -> Option<C>,
    ) -> bool {
        let key = key.into();
        if self.state.key.borrow().as_deref() == Some(key.as_str()) {
            return false;
        }
        *self.state.pending.borrow_mut() =
            Some(build().map(crate::builders::IntoComponent::into_component));
        *self.state.key.borrow_mut() = Some(key);
        // The words belong to the tree just built, so they are written onto it too.
        self.state.texts_dirty.set(true);
        heca_reactive::SignalUpdate::update(&self.state.changed, |_| ());
        true
    }

    /// Apply a legacy map of `(widget key, text)` to existing content, without changing its
    /// shape key. When constructing native content, hand the live value to the label instead.
    pub fn texts(&self, texts: Vec<(String, String)>) {
        if *self.state.texts.borrow() != texts {
            *self.state.texts.borrow_mut() = texts;
            self.state.texts_dirty.set(true);
            heca_reactive::SignalUpdate::update(&self.state.changed, |_| ());
        }
    }
}

impl Default for Keyed {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for Keyed {
    /// Another node for the same content. A node placed anew holds nothing, so the next
    /// [`show`](Keyed::show) builds for it.
    fn clone(&self) -> Self {
        *self.state.key.borrow_mut() = None;
        Self::with_state(self.state.clone())
    }
}

impl Component for Keyed {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// Take what was built, and write the words, before the layout pass reads this node.
    fn remeasure(&mut self) {
        if let Some(content) = self.state.pending.borrow_mut().take() {
            self.base.fill_content(None, content);
            self.base.mark_needs_layout();
        }
        if self.state.texts_dirty.replace(false) {
            for (key, text) in self.state.texts.borrow().iter() {
                crate::hint::set_text_by_key(&*self, key, text);
            }
        }
    }
}

#[cfg(test)]
mod tests;

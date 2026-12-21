//! [`Followers`] — what a builder follows, kept by what it follows *for*, so a builder called again
//! replaces what it set up instead of adding a second one beside it.

use heca_reactive::Scope;
use std::any::Any;
use std::cell::RefCell;

/// **What a follower is kept by** — the target it writes, the size it sets, the focus it follows.
/// Anything comparable is a key; keys of different types are never the same.
pub(crate) trait FollowKey: Any {
    /// Whether `other` names the same thing.
    fn same(&self, other: &dyn Any) -> bool;
    fn as_any(&self) -> &dyn Any;
}

impl<K: PartialEq + 'static> FollowKey for K {
    fn same(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<K>().is_some_and(|other| other == self)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// **One follower, held by a handle that has no widget** — a moving value's `running`, which a
/// builder may set twice. Cheap to copy; setting it again disposes what it followed before.
#[derive(Clone, Copy)]
pub(crate) struct FollowerSlot {
    owner: Scope,
    held: heca_reactive::Signal<Option<Scope>>,
}

impl FollowerSlot {
    /// An empty slot whose followers live in `owner`.
    pub(crate) fn new(owner: Scope) -> Self {
        let held = heca_reactive::with_scope(owner, || heca_reactive::signal(None));
        Self { owner, held }
    }

    /// **Run `make` as the follower**, in a fresh child of the owner, disposing the one before.
    pub(crate) fn replace<R: 'static>(&self, make: impl FnOnce() -> R) -> R {
        use heca_reactive::SignalUpdate;
        replace_follower(
            self.owner,
            |scope| self.held.try_update(|held| held.replace(scope)).flatten(),
            make,
        )
    }
}

/// **The one way a follower is replaced**: a fresh child of `owner` takes the old one's place
/// (`swap` puts it where the follower is kept and hands back the one it replaced), the old one is
/// disposed — nothing it followed keeps listening — and `make` runs in the new one.
fn replace_follower<R: 'static>(
    owner: Scope,
    swap: impl FnOnce(Scope) -> Option<Scope>,
    make: impl FnOnce() -> R,
) -> R {
    let scope = owner.create_child();
    if let Some(old) = swap(scope) {
        old.dispose();
    }
    heca_reactive::with_scope(scope, make)
}

/// **The followers a widget's builders set up, one per key.** Each lives in a child of the
/// widget's scope: replaced, the old one is disposed — nothing it followed keeps listening — and
/// all of them go with the widget.
#[derive(Default)]
pub(crate) struct Followers {
    held: RefCell<Vec<(Box<dyn FollowKey>, Scope)>>,
    window: std::cell::OnceCell<super::frame::FollowerWindow>,
}

impl Followers {
    fn window(&self) -> &super::frame::FollowerWindow {
        self.window
            .get_or_init(super::frame::FollowerWindow::current)
    }

    /// Attach the existing observers when this widget joins a tree, including widgets
    /// premeasured before a requester existed or during another window’s turn.
    pub(super) fn attach_window(&self) {
        self.window().attach();
    }

    pub(super) fn in_window<T>(&self, make: impl FnOnce() -> T) -> T {
        self.window().with(make)
    }

    /// **Run `make` as the follower for `key`**, in a fresh child of `owner`, disposing the one
    /// that key had.
    pub(crate) fn replace<R: 'static>(
        &self,
        owner: Scope,
        key: Box<dyn FollowKey>,
        make: impl FnOnce() -> R,
    ) -> R {
        replace_follower(
            owner,
            |scope| {
                let mut held = self.held.borrow_mut();
                match held.iter_mut().find(|(k, _)| k.same(key.as_ref().as_any())) {
                    Some((_, old)) => Some(std::mem::replace(old, scope)),
                    None => {
                        held.push((key, scope));
                        None
                    }
                }
            },
            || self.in_window(make),
        )
    }

    /// **Stop the follower for `key`**, if it has one.
    pub(crate) fn drop_key(&self, key: &dyn Any) {
        self.held.borrow_mut().retain(|(held, scope)| {
            let same = held.same(key);
            if same {
                scope.dispose();
            }
            !same
        });
    }
}

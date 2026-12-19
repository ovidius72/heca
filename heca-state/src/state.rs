//! **A State** — one owner and one home for a kind of fact, changed only by its operations.

use std::collections::HashSet;
use std::fmt;
use std::hash::Hash;
use std::marker::PhantomData;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::Name;

/// **A State's name, typed by the State it names** — how native code reads and changes it:
///
/// ```
/// # use heca_state::StateKey;
/// # struct Bookmarks;
/// pub const BOOKMARKS: StateKey<Bookmarks> = StateKey::new("bookmarks");
/// ```
///
/// Reading or changing a State through its key gives back that State's own type, so asking for the
/// wrong one does not compile. A State whose name is read at runtime — one of a plugin's, say — is
/// reached with [`StateKey::named`]. The registry checks, when the State is registered, that the
/// key's name is the State's own.
pub struct StateKey<S: ?Sized> {
    name: Name,
    state: PhantomData<fn() -> S>,
}

impl<S: ?Sized> StateKey<S> {
    /// The key of the State called `name`, written in the code.
    pub const fn new(name: &'static str) -> Self {
        Self::named(Name::of(name))
    }

    /// The key of the State called `name`, read at runtime.
    pub const fn named(name: Name) -> Self {
        Self {
            name,
            state: PhantomData,
        }
    }

    /// The State's name, as scripts, extensions and plugins see it.
    pub fn name(&self) -> &Name {
        &self.name
    }
}

impl<S: ?Sized> Clone for StateKey<S> {
    fn clone(&self) -> Self {
        Self::named(self.name.clone())
    }
}

impl<S: ?Sized> fmt::Debug for StateKey<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StateKey({:?})", self.name)
    }
}

/// **The ids an operation touches**, so the registry checks them in one place before anything is
/// written: every id it `names` and `removes` must exist, every id it `creates` must not.
///
/// ```
/// # use heca_state::OpIds;
/// // "insert column 7 after column 3"
/// let ids = OpIds::none().names(3).creates(7);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpIds<Id> {
    named: Vec<Id>,
    created: Vec<Id>,
    removed: Vec<Id>,
}

impl<Id> OpIds<Id> {
    /// An operation that touches no id (a setting of the whole State, say).
    pub fn none() -> Self {
        Self {
            named: Vec::new(),
            created: Vec::new(),
            removed: Vec::new(),
        }
    }

    /// An id the operation reads or changes, or places something after: it must exist.
    pub fn names(mut self, id: Id) -> Self {
        self.named.push(id);
        self
    }

    /// An id the operation brings in: it must not exist yet.
    pub fn creates(mut self, id: Id) -> Self {
        self.created.push(id);
        self
    }

    /// An id the operation takes away: it must exist, and is gone for the operations after it.
    pub fn removes(mut self, id: Id) -> Self {
        self.removed.push(id);
        self
    }

    pub(crate) fn named(&self) -> &[Id] {
        &self.named
    }

    pub(crate) fn created(&self) -> &[Id] {
        &self.created
    }

    pub(crate) fn removed(&self) -> &[Id] {
        &self.removed
    }
}

/// **Why an operation was refused** — nothing was changed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ApplyError {
    /// The operation names an id that does not exist (or that an earlier operation of the same
    /// transaction removed).
    MissingId(String),
    /// The operation brings in an id that already exists.
    IdTaken(String),
    /// The State's own rule turned it down, in its words ("a column cannot go after itself").
    Refused(String),
    /// A saved or sent form of the State that does not make a State.
    Content(String),
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingId(id) => write!(f, "there is no {id}"),
            Self::IdTaken(id) => write!(f, "{id} already exists"),
            Self::Refused(why) | Self::Content(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ApplyError {}

/// **The ids as they stand at one operation of a transaction** — the State before the transaction,
/// with what the earlier operations of the same transaction brought in and took away. What
/// [`State::check`] reads when a rule depends on the operations before it.
pub struct Pending<'a, S: State + ?Sized> {
    state: &'a S,
    created: &'a HashSet<S::Id>,
    removed: &'a HashSet<S::Id>,
}

impl<'a, S: State + ?Sized> Pending<'a, S> {
    pub(crate) fn new(
        state: &'a S,
        created: &'a HashSet<S::Id>,
        removed: &'a HashSet<S::Id>,
    ) -> Self {
        Self {
            state,
            created,
            removed,
        }
    }

    /// Whether `id` exists at this point of the transaction.
    pub fn exists(&self, id: &S::Id) -> bool {
        self.created.contains(id) || (self.state.contains(id) && !self.removed.contains(id))
    }
}

/// **What a committed operation tells whoever listens** — THE EVENTS: a dotted name, a `kind` when
/// one event covers several rare changes, and the data a listener needs.
///
/// ```
/// # use heca_state::StateEvent;
/// let event = StateEvent::new("bookmark.changed")
///     .kind("added")
///     .data(serde_json::json!({ "id": 7 }));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct StateEvent {
    state: Option<Name>,
    name: Name,
    kind: Option<Name>,
    data: serde_json::Value,
}

impl StateEvent {
    /// An event called `name` — one of the names its State declares ([`State::events`]).
    pub fn new(name: impl Into<Name>) -> Self {
        Self {
            state: None,
            name: name.into(),
            kind: None,
            data: serde_json::Value::Null,
        }
    }

    /// What happened, when the event covers several changes (`created`, `renamed`…).
    pub fn kind(mut self, kind: impl Into<Name>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    /// The data a listener needs.
    pub fn data(mut self, data: serde_json::Value) -> Self {
        self.data = data;
        self
    }

    /// The name of the State the event comes from — filled in by the registry as it raises it.
    pub fn state(&self) -> Option<&Name> {
        self.state.as_ref()
    }

    /// The event's name, as a listener asks for it.
    pub fn name(&self) -> &Name {
        &self.name
    }

    /// What happened, when the event covers several changes.
    pub fn kind_of(&self) -> Option<&Name> {
        self.kind.as_ref()
    }

    /// The data the event carries.
    pub fn payload(&self) -> &serde_json::Value {
        &self.data
    }

    pub(crate) fn raised_by(mut self, state: Name) -> Self {
        self.state = Some(state);
        self
    }
}

/// **What happens to a State's data about a part of another State when that part is removed.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnRemove {
    /// The data goes with it, in the same transaction.
    Clear,
    /// The removal is refused while the data is there.
    Refuse,
}

/// **A State's data about the parts of another State** — declared by the State that holds it
/// ([`State::references`]), so the registry keeps the two in step and nobody listens for a removal
/// by hand.
///
/// ```
/// # use heca_state::{OnRemove, Reference};
/// // pins keyed by heca's columns go when their column goes
/// let pins = Reference::to("layout", OnRemove::Clear);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    target: Name,
    on_remove: OnRemove,
}

impl Reference {
    /// Data about the parts of the State `target`, and what its removal does to it.
    pub fn to(target: impl Into<Name>, on_remove: OnRemove) -> Self {
        Self {
            target: target.into(),
            on_remove,
        }
    }

    /// The State whose parts the data is about.
    pub fn target(&self) -> &Name {
        &self.target
    }

    /// What removing one of those parts does to the data.
    pub fn on_remove(&self) -> OnRemove {
        self.on_remove
    }
}

/// **A State: one owner and one home for a kind of fact.** Its value is made of live values, so
/// whoever reads it follows it. Nobody writes it directly: an action produces operations, and the
/// registry checks them and applies them as one transaction — the same for heca, an extension and a
/// plugin.
///
/// What a State writes is only what is its own to know — which ids an operation touches, its own
/// rules, how to apply and undo it, the event it raises. Checking ids, running a transaction as one
/// change, undoing a failed one and raising events are the registry's, for every State alike.
pub trait State: 'static {
    /// What can happen to it — plain data, which travels to every window and into a saved session.
    type Op: Clone + Serialize + DeserializeOwned + 'static;
    /// How its parts are named: a column's id, a room's id.
    /// Written as data so a State of another owner — a plugin's included — can be told which of
    /// them went ([`referencing`](Self::referencing)).
    type Id: Clone + Eq + Hash + fmt::Debug + Serialize + DeserializeOwned + 'static;
    /// Its plain form, for a snapshot and for saving.
    type Content: Serialize + DeserializeOwned;

    /// **Its name** — read once, when it is registered. Data of the State, not of its type, so one
    /// type can be many States: every plugin State is one generic type with the name its
    /// description gives.
    fn name(&self) -> Name;

    /// **Every event it raises, by name** — the names a listener can ask for. Read once, when it is
    /// registered.
    fn events(&self) -> Vec<Name>;

    /// The version of its content and operations; a change to either is a new version. Versions
    /// count up from 1.
    fn schema_version(&self) -> u32;

    /// **Whether it is saved with the session** — read once, when it is registered.
    fn persisted(&self) -> bool;

    /// **How saved content of an older version becomes the next version's** — one [`Migration`]
    /// for each version from 1 to the one before [`schema_version`](Self::schema_version), read once
    /// when it is registered. A persisted State that misses or repeats one is refused, so content of
    /// any older version always reaches the current one. Each step works on the content written as
    /// data, so the old types never need keeping.
    fn migrations(&self) -> Vec<Migration>;

    /// **The States whose parts it holds data about** — an extension's pins keyed by heca's
    /// columns, say — and what happens to that data when one of those parts is removed. Read once,
    /// when it is registered; the States it names must be registered already.
    fn references(&self) -> Vec<Reference>;

    /// **The operations that drop its data about `id`, a part of the State `target`** — none when it
    /// holds nothing about it. Asked by the registry when a transaction removes `id`: for a
    /// [`OnRemove::Clear`] reference the operations join the same transaction, for a
    /// [`OnRemove::Refuse`] one any operation refuses it. `id` is the target's id written as data,
    /// so the same question reaches a plugin's State.
    fn referencing(&self, target: &Name, id: &serde_json::Value) -> Vec<Self::Op>;

    /// Plan one clearing for the entire removal set. A record referencing
    /// several lost parts needs only one removal. States with compound edits
    /// can override this to coalesce their own operations.
    fn plan_clears(
        &self,
        affected: Vec<(&Name, &serde_json::Value, Vec<Self::Op>)>,
    ) -> Vec<Self::Op> {
        let mut removed = std::collections::HashSet::new();
        let mut planned = Vec::new();
        for (_, _, ops) in affected {
            for op in ops {
                let ids = Self::ids(&op);
                if !ids.removed().is_empty()
                    && ids.created().is_empty()
                    && ids.removed().iter().all(|id| removed.contains(id))
                {
                    continue;
                }
                removed.extend(ids.removed().iter().cloned());
                for id in ids.created() {
                    removed.remove(id);
                }
                planned.push(op);
            }
        }
        planned
    }

    /// **Every part of the State `target` it holds data about**, written as data — asked after a
    /// load, so data about a part its target no longer has is cleared (or the State refused) as a
    /// transaction would have done.
    fn referenced(&self, target: &Name) -> Vec<serde_json::Value>;

    /// The ids `op` touches — checked by the registry before anything is written.
    fn ids(op: &Self::Op) -> OpIds<Self::Id>;

    /// **The State's own rules for `op`**, beyond its ids — "a column cannot go after itself", "a
    /// share is more than nothing". Every operation of a transaction is checked before the first is
    /// applied, so a refused transaction writes nothing and wakes nobody. That is why `check` reads
    /// the State **as it was before the transaction**: what the earlier operations of the same
    /// transaction did reaches it only through their ids — `pending` says which ids they brought in
    /// or took away. A rule that needs more than that cannot be checked before writing.
    fn check(&self, op: &Self::Op, pending: &Pending<'_, Self>) -> Result<(), ApplyError>;

    /// **Change the State by `op`, and return the operation that undoes it.** Runs only after its ids
    /// and [`check`](Self::check) have passed, so it does not fail. An `apply` that fails anyway is a
    /// defect in the State: the registry undoes the transaction's earlier operations, so the value is
    /// as it was — but they were written, so whoever follows the State may run once; in that case
    /// only. Pure: it never reads the clock, the window size or an animation, so every copy of the
    /// State applies an operation the same way.
    fn apply(&mut self, op: &Self::Op) -> Result<Self::Op, ApplyError>;

    /// Whether the State has a part called `id`.
    fn contains(&self, id: &Self::Id) -> bool;

    /// **The event `op` raises**, asked just after it was applied, with `inverse` — the operation
    /// that undoes it, which holds what the change took away: a removal's event reads the removed
    /// item's data from the inverse, since the State no longer has it.
    fn event(&self, op: &Self::Op, inverse: &Self::Op) -> StateEvent;

    /// The State's plain form.
    fn snapshot(&self) -> Self::Content;

    /// **Make the State hold `content`, keeping every part it already has by id** — the one way
    /// saved content comes back and a window catches up with a snapshot. A part kept stays, with
    /// whoever follows it, and only what differs is written (a `set` to the same value wakes
    /// nobody); a part `content` lacks is removed and its values freed; a new one is made. So
    /// restoring the content the State already holds wakes nobody. [`KeyedVec::reconcile`]
    /// does this for a keyed list. **Checked, then changed — as [`apply`](Self::apply) is**: the
    /// whole content is checked before the first write, so a refusal changes nothing. A restore
    /// that refuses after writing is a defect in the State: the registry puts the State back from
    /// its own content and says so.
    ///
    /// [`KeyedVec::reconcile`]: heca_reactive::KeyedVec::reconcile
    fn restore(&mut self, content: Self::Content) -> Result<(), ApplyError>;
}

/// **One step of saved content from one version to the next** — what a State declares in
/// [`State::migrations`]. It works on the content written as data, so the old types never need
/// keeping.
///
/// ```
/// use heca_state::Migration;
///
/// // version 1 had `title`; version 2 calls it `name`
/// let renamed = Migration::up_from(1, |mut content| {
///     if let Some(title) = content.as_object_mut().and_then(|fields| fields.remove("title")) {
///         content["name"] = title;
///     }
///     Ok(content)
/// });
/// ```
pub struct Migration {
    from: u32,
    step: Box<dyn Fn(serde_json::Value) -> Result<serde_json::Value, ApplyError>>,
}

impl Migration {
    /// The step that turns content of version `from` into version `from + 1`.
    pub fn up_from(
        from: u32,
        step: impl Fn(serde_json::Value) -> Result<serde_json::Value, ApplyError> + 'static,
    ) -> Self {
        Self {
            from,
            step: Box::new(step),
        }
    }

    /// The version the step starts from.
    pub fn version(&self) -> u32 {
        self.from
    }

    /// Run the step.
    pub(crate) fn run(&self, content: serde_json::Value) -> Result<serde_json::Value, ApplyError> {
        (self.step)(content)
    }
}

impl fmt::Debug for Migration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Migration")
            .field("from", &self.from)
            .finish()
    }
}

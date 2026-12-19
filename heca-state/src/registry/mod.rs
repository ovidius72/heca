//! **The registry** — where States are kept by name, and the one place they are changed.

mod erased;
mod errors;
mod saving;

use std::collections::HashMap;
use std::fmt;

use erased::{Clearing, Erased, Failed, Ops};
pub use errors::{RegisterError, TransactionError, UnregisterError};
pub use saving::{Kept, LoadProblem, SaveProblem, Saved, SavedState};

use crate::state::Reference;
use crate::{Name, State, StateEvent, StateKey};

/// **Where committed events go** — the one door every listener is behind: heca's components,
/// extensions, plugins and `heca rpc --events`. The registry is handed it once and raises each
/// event of a committed transaction there, never one of a refused transaction.
pub trait EventSink {
    /// `event` happened.
    fn raise(&mut self, event: &StateEvent);
}

/// **A transaction that happened** — with the operations that undo it.
///
/// The State the transaction was for is undone with [`undo`](Self::undo). When it removed parts
/// other States held data about, the operations that cleared that data are undone with
/// [`undo_of`](Self::undo_of), each State's after the State it holds data about.
pub struct Applied<S: State> {
    undo: Vec<S::Op>,
    cleared: Vec<(Name, Ops)>,
}

impl<S: State> Applied<S> {
    /// The operations that undo the transaction on its State, as one transaction of their own.
    pub fn undo(&self) -> &[S::Op] {
        &self.undo
    }

    /// The States whose data the transaction cleared, in the order to undo them.
    pub fn cleared(&self) -> impl Iterator<Item = &Name> {
        self.cleared.iter().map(|(name, _)| name)
    }

    /// The operations that undo what the transaction cleared in the State under `key` — `None`
    /// when it cleared nothing there.
    pub fn undo_of<R: State>(&self, key: &StateKey<R>) -> Option<&[R::Op]> {
        let (_, undo) = self.cleared.iter().find(|(name, _)| name == key.name())?;
        undo.downcast_ref::<Vec<R::Op>>().map(Vec::as_slice)
    }
}

impl<S: State> fmt::Debug for Applied<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Applied")
            .field("undo", &self.undo.len())
            .field("cleared", &self.cleared().collect::<Vec<_>>())
            .finish()
    }
}

/// **Every State, by name, and the one place each is changed.**
///
/// ```ignore
/// let mut registry = Registry::new(sink);
/// registry.register(&BOOKMARKS, Bookmarks::default())?;
/// registry.transact(&BOOKMARKS, &[BookmarkOp::Added { after: None, id, title }])?;
/// let bookmarks = registry.get(&BOOKMARKS);          // read only
/// ```
///
/// A transaction is the whole change or nothing: every operation's ids and rules are checked before
/// the first is written — the operations that clear other States' data about what it removes
/// included — the operations are applied together (whoever follows a State wakes once, after the
/// last), and only then are their events raised.
pub struct Registry {
    states: HashMap<Name, Held>,
    /// The order the States were registered in. A State is registered after every State it holds
    /// data about, so this order always puts a State after its targets: a removal's consequences
    /// are worked out by walking it once.
    order: Vec<Name>,
    sink: Box<dyn EventSink>,
    /// Saved entries a load could not use, written back by every save until they are used or
    /// forgotten.
    kept: std::collections::BTreeMap<String, Kept>,
    /// An unreadable active payload alongside an already occupied recovery slot.
    unread: std::collections::BTreeMap<String, SavedState>,
}

/// A registered State, with what it declared when it was registered.
struct Held {
    state: Box<dyn Erased>,
    events: Vec<Name>,
    references: Vec<Reference>,
    /// How it is saved — `None` when it is not.
    saving: Option<Saving>,
}

/// What a persisted State declared about its saved content.
struct Saving {
    /// Only the registered default may yield its active slot to recovery data.
    initial: Option<serde_json::Value>,
    version: u32,
    /// Keyed by the version each step starts from; one for every version before `version`.
    migrations: std::collections::BTreeMap<u32, crate::Migration>,
}

impl Registry {
    /// A registry with no States, raising committed events into `sink`.
    pub fn new(sink: impl EventSink + 'static) -> Self {
        Self {
            states: HashMap::new(),
            order: Vec::new(),
            sink: Box::new(sink),
            kept: std::collections::BTreeMap::new(),
            unread: Default::default(),
        }
    }

    /// **Keep `state` under its name**, reached from then on with `key`. Its name, its events and its
    /// references are read here, once. Refused when a name breaks the one rule, when `key` names
    /// another State, when another State has the name, or when it holds data about a State that is
    /// not registered yet or about itself — so a State is registered after every State it refers to.
    pub fn register<S: State>(&mut self, key: &StateKey<S>, state: S) -> Result<(), RegisterError> {
        let name = state.name();
        if !name.is_valid() {
            return Err(RegisterError::BadName(name));
        }
        if key.name() != &name {
            return Err(RegisterError::NotItsKey {
                key: key.name().clone(),
                state: name,
            });
        }
        let events = state.events();
        if let Some(event) = events.iter().find(|event| !event.is_valid()) {
            return Err(RegisterError::BadEventName {
                state: name,
                event: event.clone(),
            });
        }
        if self.states.contains_key(&name) {
            return Err(RegisterError::Taken(name));
        }
        let references = state.references();
        for reference in &references {
            if reference.target() == &name {
                return Err(RegisterError::ReferenceCycle { state: name });
            }
            if !self.states.contains_key(reference.target()) {
                return Err(RegisterError::MissingTarget {
                    state: name,
                    target: reference.target().clone(),
                });
            }
        }
        let saving = saving::declared(&name, &state)?;
        // The registry's own events for the State are declared beside its own, so they go out
        // through the same door and a listener can ask for them by name.
        let mut events = events;
        if saving.is_some() {
            events.push(saving::restored_event(&name));
        }
        let held = Held {
            state: Box::new(state),
            events,
            references,
            saving,
        };
        self.order.push(name.clone());
        self.states.insert(name, held);
        self.recover_registered(key.name());
        Ok(())
    }

    /// **Take the State under `key` out**, and hand it back. Refused while another State holds data
    /// about it: that one goes first.
    pub fn unregister<S: State>(&mut self, key: &StateKey<S>) -> Result<S, UnregisterError> {
        let name = key.name();
        let not_registered = || UnregisterError::NotRegistered(name.clone());
        let held = self.states.get(name).ok_or_else(not_registered)?;
        if !held.state.as_any().is::<S>() {
            return Err(not_registered());
        }
        if let Some((by, _)) = self.states.iter().find(|(_, other)| {
            other
                .references
                .iter()
                .any(|reference| reference.target() == name)
        }) {
            return Err(UnregisterError::StillReferenced {
                target: name.clone(),
                by: by.clone(),
            });
        }
        let held = self.states.remove(name).ok_or_else(not_registered)?;
        self.order.retain(|registered| registered != name);
        held.state
            .into_any()
            .downcast::<S>()
            .map(|state| *state)
            .map_err(|_| not_registered())
    }

    /// **Every event the State `state` raises** — its own and the registry's for it — the names a
    /// listener can ask for. `None` when no State has the name.
    pub fn events_of(&self, state: &Name) -> Option<&[Name]> {
        self.states.get(state).map(|held| held.events.as_slice())
    }

    /// **The State under `key`, to read** — its values are followed, never written: a State
    /// changes only through [`transact`](Self::transact).
    pub fn get<S: State>(&self, key: &StateKey<S>) -> Option<&S> {
        self.states
            .get(key.name())?
            .state
            .as_any()
            .downcast_ref::<S>()
    }

    /// **Apply `ops` to the State under `key`, as one transaction.**
    ///
    /// 1. Every operation is checked before any is written: the ids it touches, against the State
    ///    and the operations before it ([`State::ids`]), then the State's own rules
    ///    ([`State::check`]).
    /// 2. Every State holding data about a part the operations remove is asked once, after the
    ///    States it refers to, with every such part ([`State::referencing`]): its operations that
    ///    clear the data join the transaction and are checked the same way, or its refusal refuses
    ///    the transaction.
    /// 3. Anything refused refuses the whole transaction — nothing changes and nobody is woken.
    ///    Otherwise every State's operations are applied together, each returning the operation
    ///    that undoes it, and their events are raised, in the same order.
    pub fn transact<S: State>(
        &mut self,
        key: &StateKey<S>,
        ops: &[S::Op],
    ) -> Result<Applied<S>, TransactionError> {
        let name = key.name();
        let not_registered = || TransactionError::NotRegistered(name.clone());
        let held = self.states.get(name).ok_or_else(not_registered)?;
        if !held.state.as_any().is::<S>() {
            return Err(not_registered());
        }
        let plan = self.plan(name, Box::new(ops.to_vec()))?;
        let mut done = self.apply_plan(&plan)?;
        // The plan starts with this State's operations, so what undoes them is this State's too;
        // anything else is a defect in the registry, and the transaction is taken back whole rather
        // than handing back an undo that undoes nothing.
        let undo = done
            .first_mut()
            .filter(|(state, _, _)| state == name)
            .and_then(|(_, undo, _)| undo.downcast_mut::<Vec<S::Op>>())
            .map(std::mem::take);
        let Some(undo) = undo else {
            return Err(self.taken_back(name, done));
        };
        let mut cleared = Vec::with_capacity(done.len().saturating_sub(1));
        for (place, (state, undo, events)) in done.into_iter().enumerate() {
            self.raise(&state, events);
            // The first is this State's own, handed back as `undo` above.
            if place > 0 {
                cleared.push((state, undo));
            }
        }
        Ok(Applied { undo, cleared })
    }

    /// Work out and check everything the transaction does, before anything is written: `ops` on the
    /// State `name`, then — walking the States registered after it, each after the States it holds
    /// data about — the operations that clear their data about the parts removed so far.
    fn plan(&self, name: &Name, ops: Ops) -> Result<Vec<(Name, Ops)>, TransactionError> {
        let mut removed: HashMap<&Name, Vec<serde_json::Value>> = HashMap::new();
        let mut plan: Vec<(Name, Ops)> = Vec::new();
        let start = self
            .order
            .iter()
            .position(|registered| registered == name)
            .ok_or_else(|| TransactionError::NotRegistered(name.clone()))?;
        let mut ops = Some(ops);
        for (place, state) in self.order.iter().enumerate().skip(start) {
            let Some(held) = self.states.get(state) else {
                continue;
            };
            let state_ops = match ops.take() {
                // The State the transaction is for.
                Some(ops) => ops,
                None => {
                    debug_assert!(
                        held.references
                            .iter()
                            .all(|reference| { self.order[..place].contains(reference.target()) }),
                        "State {state:?} is registered before a State it holds data about"
                    );
                    let reached: Vec<(&Reference, &[serde_json::Value])> = held
                        .references
                        .iter()
                        .filter_map(|reference| {
                            let ids = removed.get(reference.target())?;
                            (!ids.is_empty()).then_some((reference, ids.as_slice()))
                        })
                        .collect();
                    if reached.is_empty() {
                        continue;
                    }
                    match held.state.clearing(&reached, None) {
                        Clearing::Ops(ops) if held.state.is_empty(&*ops) => continue,
                        Clearing::Ops(ops) => ops,
                        Clearing::Refused { target, id } => {
                            return Err(TransactionError::Referenced {
                                state: state.clone(),
                                target,
                                id,
                            });
                        }
                    }
                }
            };
            let gone =
                held.state
                    .check(&*state_ops)
                    .map_err(|(at, error)| TransactionError::Refused {
                        state: state.clone(),
                        at,
                        error,
                    })?;
            removed.insert(state, gone);
            plan.push((state.clone(), state_ops));
        }
        Ok(plan)
    }

    /// Apply a checked plan in one batch: every State's operations, in order, with what undoes them
    /// and their events. A failure undoes everything applied before it and is reported once the
    /// batch has finished — a panic out of a batch would leave the live values mid-batch.
    fn apply_plan(
        &mut self,
        plan: &[(Name, Ops)],
    ) -> Result<Vec<(Name, Ops, Vec<StateEvent>)>, TransactionError> {
        let states = &mut self.states;
        let applied = heca_reactive::batch(|| {
            heca_reactive::provisional_removals(|| {
                let mut done: Vec<(Name, Ops, Vec<StateEvent>)> = Vec::with_capacity(plan.len());
                for (state, ops) in plan {
                    let result = match states.get_mut(state) {
                        Some(held) => held.state.apply(&**ops),
                        None => Err(Failed {
                            at: 0,
                            error: crate::ApplyError::Content("the State left the registry".into()),
                            undo_failures: Vec::new(),
                        }),
                    };
                    match result {
                        Ok((undo, events)) => done.push((state.clone(), undo, events)),
                        Err(mut failed) => {
                            for (earlier, undo, _) in done.iter().rev() {
                                if let Some(held) = states.get_mut(earlier) {
                                    failed.undo_failures.extend(held.state.undo(&**undo));
                                }
                            }
                            return Err((state.clone(), failed));
                        }
                    }
                }
                Ok(done)
            })
        });
        applied.map_err(|(state, failed)| reported(state, failed))
    }

    /// Undo a transaction that was applied whole, last State first — when the registry cannot hand
    /// back what undoes it — and report the defect.
    fn taken_back(
        &mut self,
        name: &Name,
        done: Vec<(Name, Ops, Vec<StateEvent>)>,
    ) -> TransactionError {
        let states = &mut self.states;
        let undo_failures = heca_reactive::batch(|| {
            done.iter()
                .rev()
                .filter_map(|(state, undo, _)| Some(states.get_mut(state)?.state.undo(&**undo)))
                .flatten()
                .collect()
        });
        let failed = Failed {
            at: 0,
            error: crate::ApplyError::Content(
                "what undoes the transaction came back in another State's form".into(),
            ),
            undo_failures,
        };
        reported(name.clone(), failed)
    }

    /// Raise `events` of the State `state` into the sink — each one it declared.
    fn raise(&mut self, state: &Name, events: Vec<StateEvent>) {
        let declared = self
            .states
            .get(state)
            .map(|held| held.events.as_slice())
            .unwrap_or_default();
        let mut raising = Vec::with_capacity(events.len());
        for event in events {
            match undeclared(declared, &event) {
                None => raising.push(event.raised_by(state.clone())),
                Some(why) => {
                    // No listener could have asked for it, so it is a defect in the State.
                    heca_defect::defect(format_args!("State {state:?}: {why} — it was not raised"));
                }
            }
        }
        for event in &raising {
            self.sink.raise(event);
        }
    }
}

/// A defect — an operation that failed after its checks passed — said out loud, and a debug build
/// stopped on it. The words are the error's own.
fn reported(state: Name, failed: Failed) -> TransactionError {
    let Failed {
        at,
        error,
        undo_failures,
    } = failed;
    for failure in &undo_failures {
        eprintln!("[heca] State {state:?}: an operation's own inverse failed to apply ({failure})");
    }
    let defect = TransactionError::Defect {
        state,
        at,
        error,
        undone: undo_failures.is_empty(),
    };
    heca_defect::defect(&defect);
    defect
}

/// Why `event` cannot be raised — a name its State did not declare, or a kind that is not a name.
fn undeclared(declared: &[Name], event: &StateEvent) -> Option<String> {
    if !declared.contains(event.name()) {
        return Some(format!(
            "it raised the event {:?}, which it does not declare",
            event.name()
        ));
    }
    let kind = event.kind_of().filter(|kind| !kind.is_valid())?;
    Some(format!(
        "it raised the event {:?} with the kind {kind:?}, which is not a name",
        event.name()
    ))
}

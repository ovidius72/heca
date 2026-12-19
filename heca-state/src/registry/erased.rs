//! **Every State through one shape** — so one transaction can run over States of different types,
//! a plugin's included. Each State's operations travel as a boxed `Vec<S::Op>`; only the State they
//! belong to opens the box.

use std::any::Any;
use std::collections::HashSet;

use serde::Deserialize;

use crate::state::{OnRemove, Pending, Reference};
use crate::{ApplyError, Name, OpIds, State, StateEvent};

/// One State's operations, or the ones that undo them: a `Vec<S::Op>` of that State.
pub(super) type Ops = Box<dyn Any>;

/// An operation that passed its checks and failed to apply, and the inverses that failed in turn
/// while the ones before it were undone.
pub(super) struct Failed {
    pub at: usize,
    pub error: ApplyError,
    pub undo_failures: Vec<ApplyError>,
}

/// Which lost reference caused an operation to remove a part. Needed only
/// while loading a batch whose changes may still be refused downstream.
pub(super) struct Cause {
    pub removed: Vec<serde_json::Value>,
    pub target: Name,
    pub id: serde_json::Value,
}

/// What a State's data about a removed part asks for.
pub(super) enum Clearing {
    /// These operations drop the data (none when it held nothing).
    Ops(Ops),
    /// The data refuses the removal of `id` of `target`.
    Refused { target: Name, id: serde_json::Value },
}

/// A State, whatever its type.
pub(super) trait Erased {
    fn as_any(&self) -> &dyn Any;
    fn into_any(self: Box<Self>) -> Box<dyn Any>;

    /// Check `ops` — their ids against the State and the operations before them, then the State's
    /// own rules — and return the ids they remove for good, written as data. `(at, why)` for the
    /// first refused.
    fn check(&self, ops: &dyn Any) -> Result<Vec<serde_json::Value>, (usize, ApplyError)>;

    /// What the State's data about the removed parts asks for: `removed` pairs each reference that
    /// reached the State with the ids removed in its target.
    fn clearing(
        &self,
        removed: &[(&Reference, &[serde_json::Value])],
        causes: Option<&mut Vec<Cause>>,
    ) -> Clearing;

    /// Whether `ops` holds no operation.
    fn is_empty(&self, ops: &dyn Any) -> bool;

    /// Apply checked `ops`, returning the operations that undo them (in the order to apply them)
    /// and their events. On a failure the ones before it are undone already.
    fn apply(&mut self, ops: &dyn Any) -> Result<(Ops, Vec<StateEvent>), Failed>;

    /// Apply `undo` — operations [`apply`](Self::apply) returned — and return those that failed.
    fn undo(&mut self, undo: &dyn Any) -> Vec<ApplyError>;

    /// Its content, written as data.
    fn saved(&self) -> Result<serde_json::Value, ApplyError>;

    /// Make it hold `content`, read from data; refused with nothing changed.
    fn restore(&mut self, content: serde_json::Value) -> Result<(), ApplyError>;

    /// The parts of `target` it holds data about.
    fn referenced(&self, target: &Name) -> Vec<serde_json::Value>;

    /// Whether it has the part `id`, written as data — false when `id` names no part of its kind.
    fn contains(&self, id: &serde_json::Value) -> bool;
}

/// The operations in `ops`, when they are this State's — always, since the registry pairs each box
/// with its own State; a box of another State's is refused rather than trusted.
fn ops_of<S: State>(ops: &dyn Any) -> Result<&[S::Op], ApplyError> {
    ops.downcast_ref::<Vec<S::Op>>()
        .map(Vec::as_slice)
        .ok_or_else(|| ApplyError::Content("operations of another State were handed over".into()))
}

impl<S: State> Erased for S {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }

    fn check(&self, ops: &dyn Any) -> Result<Vec<serde_json::Value>, (usize, ApplyError)> {
        let ops = ops_of::<S>(ops).map_err(|error| (0, error))?;
        let mut created: HashSet<S::Id> = HashSet::new();
        // Each id removed for good, with the operation that removed it, in the order the transaction
        // removed them: the clearing operations and their events follow this order, so it is the
        // same on every run and on every copy.
        let mut removed: Vec<(S::Id, usize)> = Vec::new();
        let mut removed_ids: HashSet<S::Id> = HashSet::new();
        for (at, op) in ops.iter().enumerate() {
            let ids: OpIds<S::Id> = S::ids(op);
            {
                let pending = Pending::new(self, &created, &removed_ids);
                if let Some(id) = ids
                    .named()
                    .iter()
                    .chain(ids.removed())
                    .find(|id| !pending.exists(id))
                {
                    return Err((at, ApplyError::MissingId(format!("{id:?}"))));
                }
                // The pending snapshot only includes earlier operations. Reject
                // repeated mutations inside this operation before it writes anything.
                let mut removed_here = HashSet::new();
                if let Some(id) = ids.removed().iter().find(|id| !removed_here.insert(*id)) {
                    return Err((at, ApplyError::MissingId(format!("{id:?}"))));
                }
                let mut created_here = HashSet::new();
                if let Some(id) = ids
                    .created()
                    .iter()
                    .find(|id| pending.exists(id) || !created_here.insert(*id))
                {
                    return Err((at, ApplyError::IdTaken(format!("{id:?}"))));
                }
                self.check(op, &pending).map_err(|error| (at, error))?;
            }
            for id in ids.removed() {
                // Brought in by this transaction and taken away again: it never was.
                if !created.remove(id) {
                    removed.push((id.clone(), at));
                }
                removed_ids.insert(id.clone());
            }
            for id in ids.created() {
                removed_ids.remove(id);
                // Taken away and brought back: the part is there again, and what referred to it
                // still does.
                let before = removed.len();
                removed.retain(|(gone, _)| gone != id);
                if removed.len() == before {
                    created.insert(id.clone());
                }
            }
        }
        removed
            .into_iter()
            .map(|(id, at)| {
                serde_json::to_value(&id).map_err(|why| {
                    let error = format!("the id {id:?} could not be written as data: {why}");
                    (at, ApplyError::Content(error))
                })
            })
            .collect()
    }

    fn clearing(
        &self,
        removed: &[(&Reference, &[serde_json::Value])],
        mut causes: Option<&mut Vec<Cause>>,
    ) -> Clearing {
        let mut affected = Vec::new();
        for (reference, ids) in removed {
            for id in *ids {
                let dropping = self.referencing(reference.target(), id);
                match reference.on_remove() {
                    OnRemove::Clear => {
                        if let Some(record) = causes.as_deref_mut() {
                            let mut removed = Vec::new();
                            for op in &dropping {
                                for part in S::ids(op).removed() {
                                    // The full check reports any unserializable id before applying.
                                    if let Ok(value) = serde_json::to_value(part) {
                                        removed.push(value);
                                    }
                                }
                            }
                            record.push(Cause {
                                removed,
                                target: reference.target().clone(),
                                id: id.clone(),
                            });
                        }
                        affected.push((reference.target(), id, dropping));
                    }
                    OnRemove::Refuse if !dropping.is_empty() => {
                        return Clearing::Refused {
                            target: reference.target().clone(),
                            id: id.clone(),
                        };
                    }
                    OnRemove::Refuse => {}
                }
            }
        }
        Clearing::Ops(Box::new(self.plan_clears(affected)))
    }

    fn is_empty(&self, ops: &dyn Any) -> bool {
        ops_of::<S>(ops).is_ok_and(<[S::Op]>::is_empty)
    }

    fn apply(&mut self, ops: &dyn Any) -> Result<(Ops, Vec<StateEvent>), Failed> {
        let ops = ops_of::<S>(ops).map_err(|error| Failed {
            at: 0,
            error,
            undo_failures: Vec::new(),
        })?;
        let mut undo = Vec::with_capacity(ops.len());
        let mut events = Vec::with_capacity(ops.len());
        for (at, op) in ops.iter().enumerate() {
            match State::apply(self, op) {
                Ok(inverse) => {
                    events.push(self.event(op, &inverse));
                    undo.push(inverse);
                }
                Err(error) => {
                    undo.reverse();
                    let undo_failures = undo_all(self, &undo);
                    return Err(Failed {
                        at,
                        error,
                        undo_failures,
                    });
                }
            }
        }
        undo.reverse();
        Ok((Box::new(undo), events))
    }

    fn undo(&mut self, undo: &dyn Any) -> Vec<ApplyError> {
        match ops_of::<S>(undo) {
            Ok(undo) => undo_all(self, undo),
            Err(error) => vec![error],
        }
    }

    fn saved(&self) -> Result<serde_json::Value, ApplyError> {
        serde_json::to_value(self.snapshot())
            .map_err(|why| ApplyError::Content(format!("its content has no form as data: {why}")))
    }

    fn restore(&mut self, content: serde_json::Value) -> Result<(), ApplyError> {
        let content = serde_json::from_value::<S::Content>(content)
            .map_err(|why| ApplyError::Content(format!("its content is not readable: {why}")))?;
        State::restore(self, content)
    }

    fn referenced(&self, target: &Name) -> Vec<serde_json::Value> {
        State::referenced(self, target)
    }

    fn contains(&self, id: &serde_json::Value) -> bool {
        S::Id::deserialize(id).is_ok_and(|id| State::contains(self, &id))
    }
}

/// Apply `undo` in order; the inverses that failed.
fn undo_all<S: State>(state: &mut S, undo: &[S::Op]) -> Vec<ApplyError> {
    heca_reactive::restoring_removals(|| {
        undo.iter()
            .filter_map(|inverse| State::apply(state, inverse).err())
            .collect()
    })
}

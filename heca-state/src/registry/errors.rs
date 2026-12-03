//! **Why the registry refused** — each error says what to do instead.

use std::fmt;

use crate::{ApplyError, Name};

/// **Why a State could not be registered** — nothing was registered.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RegisterError {
    /// The State's name is not dotted lowercase words.
    BadName(Name),
    /// The key it was registered with names another State.
    NotItsKey { key: Name, state: Name },
    /// Another State is registered under the name.
    Taken(Name),
    /// One of the events the State declares is not dotted lowercase words.
    BadEventName { state: Name, event: Name },
    /// The State holds data about a State that is not registered yet.
    MissingTarget { state: Name, target: Name },
    /// The State declares a reference to itself.
    ReferenceCycle { state: Name },
    /// The State's schema version is 0; versions count up from 1.
    BadSchemaVersion { state: Name },
    /// The State is saved, and no migration starts from the version `from`, older than its own.
    MigrationMissing { state: Name, from: u32 },
    /// The State declares two migrations from the version `from`.
    MigrationRepeated { state: Name, from: u32 },
    /// The State declares a migration from the version `from`, which is not older than its own.
    MigrationNotOlder { state: Name, from: u32 },
}

impl fmt::Display for RegisterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName(name) => write!(
                f,
                "{name:?} is not a State's name — dotted lowercase words, like \"chat.unread\""
            ),
            Self::NotItsKey { key, state } => write!(
                f,
                "the key {key:?} was given for the State {state:?} — a State is registered with its \
                 own key"
            ),
            Self::Taken(name) => write!(f, "a State called {name:?} is already registered"),
            Self::BadEventName { state, event } => write!(
                f,
                "State {state:?} declares the event {event:?}, which is not a name — dotted \
                 lowercase words, like \"chat.unread.changed\""
            ),
            Self::MissingTarget { state, target } => write!(
                f,
                "State {state:?} holds data about {target:?}, which is not registered — a State is \
                 registered after every State it holds data about (an extension's States after \
                 heca's)"
            ),
            Self::ReferenceCycle { state } => write!(
                f,
                "State {state:?} declares a reference to itself — ties between the parts of one \
                 State (a tree of its own items) belong in its own apply, not in a reference"
            ),
            Self::BadSchemaVersion { state } => write!(
                f,
                "State {state:?} has the schema version 0 — versions count up from 1"
            ),
            Self::MigrationMissing { state, from } => write!(
                f,
                "State {state:?} is saved, and has no migration from its version {from} — saved \
                 content of every older version must reach the current one, one step per version"
            ),
            Self::MigrationRepeated { state, from } => write!(
                f,
                "State {state:?} declares two migrations from its version {from} — one step per \
                 version"
            ),
            Self::MigrationNotOlder { state, from } => write!(
                f,
                "State {state:?} declares a migration from its version {from}, which is not older \
                 than its schema version"
            ),
        }
    }
}

impl std::error::Error for RegisterError {}

/// **Why a State could not be unregistered** — it is still registered.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnregisterError {
    /// No State of that type is registered under the key's name.
    NotRegistered(Name),
    /// Another registered State holds data about it.
    StillReferenced { target: Name, by: Name },
}

impl fmt::Display for UnregisterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRegistered(name) => write!(f, "no State called {name:?} is registered"),
            Self::StillReferenced { target, by } => write!(
                f,
                "State {by:?} holds data about {target:?} — unregister {by:?} first"
            ),
        }
    }
}

impl std::error::Error for UnregisterError {}

/// **Why a transaction did not happen** — every State is as it was before it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum TransactionError {
    /// No State is registered under the key's name, or one of another type is.
    NotRegistered(Name),
    /// The operation at `at` of the State `state` was refused before anything was written: nothing
    /// changed, and nobody following any State was woken. `state` is the one the transaction was
    /// for, or one whose data about it the transaction was clearing.
    Refused {
        state: Name,
        at: usize,
        error: ApplyError,
    },
    /// The transaction removes the part `id` of `target`, and the State `state` holds data about it
    /// that it refuses to lose ([`OnRemove::Refuse`](crate::OnRemove::Refuse)). Nothing changed.
    Referenced {
        state: Name,
        target: Name,
        id: serde_json::Value,
    },
    /// The operation at `at` of the State `state` passed its checks and then failed to apply — a
    /// defect in that State. Every operation before it was undone, so the values are as they were —
    /// unless `undone` is false, when an inverse failed too and a State may be left part-changed.
    /// Whoever follows the States may have run once.
    Defect {
        state: Name,
        at: usize,
        error: ApplyError,
        undone: bool,
    },
}

impl fmt::Display for TransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRegistered(name) => write!(f, "no State called {name:?} is registered"),
            Self::Refused { state, at, error } => {
                write!(f, "State {state:?}: operation {at} was refused: {error}")
            }
            Self::Referenced { state, target, id } => write!(
                f,
                "{target:?} {id} cannot be removed: State {state:?} holds data about it"
            ),
            Self::Defect {
                state,
                at,
                error,
                undone,
            } => write!(
                f,
                "State {state:?}: operation {at} passed its checks and failed to apply ({error}) — \
                 a defect in the State; {}",
                if *undone {
                    "the transaction was undone"
                } else {
                    "undoing it failed too, and a State may be left part-changed"
                }
            ),
        }
    }
}

impl std::error::Error for TransactionError {}

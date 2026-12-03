//! # heca-state
//!
//! **Where heca keeps what it knows, and the one way it changes.** Every kind of fact has one
//! owner and one home, a [`State`], declared by name with a [`StateKey`]. Its value is made of live
//! values ([`heca_reactive`]), so whoever reads it follows it. Nobody writes it directly: an action
//! produces operations, and the [`Registry`] checks them and applies them as one transaction —
//! heca's own code, an extension and a plugin alike.
//!
//! What every State gets from the registry, so none writes it again:
//!
//! - **ids checked in one place**: each operation says which ids it touches ([`State::ids`]); an
//!   operation naming a missing id, or bringing in one that exists, is refused;
//! - **the whole change or nothing**: every operation of a transaction is checked before the first
//!   is written, so a refused transaction changes nothing and wakes nobody; the operations then
//!   apply together, and whoever follows the State wakes once, after the last;
//! - **undo**: each operation returns the one that undoes it ([`Applied::undo`]);
//! - **events from one place**: each committed operation raises its event ([`State::event`]) into
//!   the one [`EventSink`] the registry was given;
//! - **saving**: each persisted State's content is saved with its version ([`Registry::save`]) and
//!   loaded back into the registered State by id ([`Registry::load`], [`State::restore`]), older
//!   versions taken forward by the State's [`Migration`]s; an entry nobody can use is kept and
//!   written back, never dropped silently;
//! - **data about other States kept in step**: a State declares which States' parts it holds data
//!   about ([`State::references`]); a transaction removing such a part clears that data in the same
//!   transaction, or is refused while it is there.
//!
//! ```
//! use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
//! use heca_state::{
//!     ApplyError, EventSink, Migration, Name, OpIds, Pending, Reference, Registry, State, StateEvent, StateKey,
//! };
//!
//! /// How many times something was done.
//! struct Tally {
//!     count: Signal<i64>,
//! }
//!
//! #[derive(Clone, serde::Serialize, serde::Deserialize)]
//! enum TallyOp {
//!     Added(i64),
//! }
//!
//! const TALLY: StateKey<Tally> = StateKey::new("tally");
//!
//! impl State for Tally {
//!     type Op = TallyOp;
//!     type Id = ();
//!     type Content = i64;
//!
//!     fn name(&self) -> Name {
//!         TALLY.name().clone()
//!     }
//!     fn events(&self) -> Vec<Name> {
//!         vec![Name::of("tally.changed")]
//!     }
//!     fn schema_version(&self) -> u32 {
//!         1
//!     }
//!     fn persisted(&self) -> bool {
//!         true
//!     }
//!     fn migrations(&self) -> Vec<Migration> {
//!         Vec::new()
//!     }
//!     fn referenced(&self, _: &Name) -> Vec<serde_json::Value> {
//!         Vec::new()
//!     }
//!     fn references(&self) -> Vec<Reference> {
//!         Vec::new()
//!     }
//!     fn referencing(&self, _: &Name, _: &serde_json::Value) -> Vec<TallyOp> {
//!         Vec::new()
//!     }
//!     fn ids(_: &TallyOp) -> OpIds<()> {
//!         OpIds::none()
//!     }
//!     fn check(&self, TallyOp::Added(n): &TallyOp, _: &Pending<'_, Self>) -> Result<(), ApplyError> {
//!         match self.count.get_untracked().checked_add(*n) {
//!             Some(_) => Ok(()),
//!             None => Err(ApplyError::Refused("the tally would overflow".into())),
//!         }
//!     }
//!     fn apply(&mut self, TallyOp::Added(n): &TallyOp) -> Result<TallyOp, ApplyError> {
//!         self.count.update(|count| *count += n);
//!         Ok(TallyOp::Added(-n))
//!     }
//!     fn contains(&self, _: &()) -> bool {
//!         false
//!     }
//!     fn event(&self, _: &TallyOp, _: &TallyOp) -> StateEvent {
//!         StateEvent::new("tally.changed").data(serde_json::json!(self.count.get_untracked()))
//!     }
//!     fn snapshot(&self) -> i64 {
//!         self.count.get_untracked()
//!     }
//!     fn restore(&mut self, count: i64) -> Result<(), ApplyError> {
//!         self.count.set(count); // the same count wakes nobody
//!         Ok(())
//!     }
//! }
//!
//! struct Ignore;
//! impl EventSink for Ignore {
//!     fn raise(&mut self, _: &StateEvent) {}
//! }
//!
//! let mut registry = Registry::new(Ignore);
//! registry.register(&TALLY, Tally { count: signal(0) }).expect("a new name");
//! let applied = registry.transact(&TALLY, &[TallyOp::Added(2), TallyOp::Added(3)]).expect("checked");
//! assert_eq!(registry.get(&TALLY).map(|t| t.count.get()), Some(5));
//! registry.transact(&TALLY, applied.undo()).expect("its own undo");
//! assert_eq!(registry.get(&TALLY).map(|t| t.count.get()), Some(0));
//! ```

mod name;
mod registry;
mod state;

pub use name::Name;
pub use registry::{
    Applied, EventSink, Kept, LoadProblem, RegisterError, Registry, SaveProblem, Saved, SavedState,
    TransactionError, UnregisterError,
};
pub use state::{
    ApplyError, Migration, OnRemove, OpIds, Pending, Reference, State, StateEvent, StateKey,
};

//! **Saving and loading the States** — every persisted State's content with its version, and the
//! entries a load could not use, kept and written back so nothing is ever dropped silently.
//!
//! The registry produces and takes the saved form as data; where it is written, when, and what
//! happens to a file nobody can read belong to whoever keeps the file.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::erased::{Cause, Clearing, Erased, Ops};
use super::{RegisterError, Registry, Saving};
use crate::state::OnRemove;
use crate::{ApplyError, Name, State, StateEvent};

/// **Every persisted State's content**, and the saved entries a load could not use.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    /// Each persisted State's content, by its name.
    #[serde(default)]
    pub states: BTreeMap<String, SavedState>,
    /// Entries kept from earlier loads, by name: written back word for word until they are used or
    /// forgotten.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kept: BTreeMap<String, Kept>,
}

/// One State's saved content, with the version it was written by.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedState {
    pub version: u32,
    pub content: serde_json::Value,
}

/// A saved entry a load could not use, word for word, with why.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub version: u32,
    pub content: serde_json::Value,
    pub why: String,
    /// Other unread snapshots displaced by local changes, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional: Vec<SavedState>,
}

/// **Why a State's content was left out of a save** — the rest was saved.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveProblem {
    pub state: Name,
    pub error: ApplyError,
}

impl fmt::Display for SaveProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "State {:?} was not saved: {}", self.state, self.error)
    }
}

/// **A saved entry a load did not use** — it is kept and written back by every save, and the State
/// it was for stays as it was before the load.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum LoadProblem {
    /// No State of that name is registered — an extension not installed, a heca without it.
    Unknown { state: String },
    /// The State is registered and is not saved any more.
    NotSaved { state: Name },
    /// The entry was written by a newer version of the State than this heca's.
    Newer {
        state: Name,
        version: u32,
        reads: u32,
    },
    /// The entry could not be made into the State: a step of its migration, its content, the
    /// State's restore or the clearing of its data about missing parts refused it. `kept`: its
    /// saved entry was kept (false for a State the load had not restored).
    Broken {
        state: Name,
        error: ApplyError,
        kept: bool,
    },
    /// The State holds data about a part `target` does not have, and refuses to lose it. `kept`:
    /// its saved entry was kept (false for a State the load had not restored).
    Dangling {
        state: Name,
        target: Name,
        id: serde_json::Value,
        kept: bool,
    },
    /// An entry kept from an earlier load, still not used.
    StillKept { state: String, why: String },
}

impl fmt::Display for LoadProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kept = "its saved entry is kept";
        match self {
            Self::Unknown { state } => {
                write!(f, "no State called {state:?} is registered — {kept}")
            }
            Self::NotSaved { state } => {
                write!(f, "State {state:?} is not saved any more — {kept}")
            }
            Self::Newer {
                state,
                version,
                reads,
            } => write!(
                f,
                "State {state:?} was saved by its version {version}, and this heca reads up to \
                 {reads} — {kept}"
            ),
            Self::Broken {
                state,
                error,
                kept: was_kept,
            } => write!(
                f,
                "State {state:?} could not be loaded ({error}) — it is as it was{}",
                and_kept(*was_kept)
            ),
            Self::Dangling {
                state,
                target,
                id,
                kept: was_kept,
            } => write!(
                f,
                "State {state:?} holds data about {target:?} {id}, which is not there — it is as it \
                 was{}",
                and_kept(*was_kept)
            ),
            Self::StillKept { state, why } => {
                write!(f, "the saved entry of {state:?} is still kept: {why}")
            }
        }
    }
}

/// The words saying a saved entry was kept, when it was.
fn and_kept(kept: bool) -> &'static str {
    if kept {
        ", and its saved entry is kept"
    } else {
        ""
    }
}

/// **The event the registry raises for a State a load restored** — declared for every persisted
/// State at its registration, beside its own events.
pub(super) fn restored_event(state: &Name) -> Name {
    Name::from(format!("{state}.restored"))
}

/// How the State under `name` is saved, checked: `None` when it is not; refused when it is and its
/// migrations do not take every older version to its own, one step each.
pub(super) fn declared<S: State>(name: &Name, state: &S) -> Result<Option<Saving>, RegisterError> {
    let version = state.schema_version();
    if version == 0 {
        return Err(RegisterError::BadSchemaVersion {
            state: name.clone(),
        });
    }
    if !state.persisted() {
        return Ok(None);
    }
    let mut migrations = BTreeMap::new();
    for migration in state.migrations() {
        let from = migration.version();
        if from == 0 || from >= version {
            return Err(RegisterError::MigrationNotOlder {
                state: name.clone(),
                from,
            });
        }
        if migrations.insert(from, migration).is_some() {
            return Err(RegisterError::MigrationRepeated {
                state: name.clone(),
                from,
            });
        }
    }
    if let Some(from) = (1..version).find(|from| !migrations.contains_key(from)) {
        return Err(RegisterError::MigrationMissing {
            state: name.clone(),
            from,
        });
    }
    Ok(Some(Saving {
        initial: Erased::saved(state).ok(),
        version,
        migrations,
    }))
}

/// `content` of `version` taken to `saving`'s own version, one step at a time.
fn migrated(
    saving: &Saving,
    version: u32,
    mut content: serde_json::Value,
) -> Result<serde_json::Value, ApplyError> {
    for from in version..saving.version {
        let step = saving
            .migrations
            .get(&from)
            .ok_or_else(|| ApplyError::Content(format!("no migration from version {from}")))?;
        content = step
            .run(content)
            .map_err(|error| ApplyError::Content(format!("from version {from}: {error}")))?;
    }
    Ok(content)
}

/// A saved entry the load could not use, with why — handed back to be kept.
struct Unused {
    entry: SavedState,
    problem: LoadProblem,
}

/// A State the load restored, with what it held before, to put back if a later step refuses it.
struct Restored {
    state: Name,
    start: serde_json::Value,
    entry: SavedState,
}

/// A provisional clearing and the targets that forced it, before its references were erased.
struct Cleared {
    state: Name,
    undo: Ops,
    events: Vec<StateEvent>,
    causes: Vec<Cause>,
}

impl Registry {
    /// **Every persisted State's content, and every kept entry** — the saved form, as data. A State
    /// whose content has no form as data is left out and said; the rest is saved.
    pub fn save(&self) -> (Saved, Vec<SaveProblem>) {
        let mut saved = Saved {
            states: self.unread.clone(),
            kept: self.kept.clone(),
        };
        let mut problems = Vec::new();
        for name in &self.order {
            let Some(held) = self.states.get(name) else {
                continue;
            };
            let Some(saving) = &held.saving else {
                continue;
            };
            match held.state.saved() {
                Ok(content)
                    if self.kept.contains_key(name.as_str())
                        && saving.initial.as_ref() == Some(&content) =>
                {
                    continue;
                }
                Ok(content) => {
                    let entry = SavedState {
                        version: saving.version,
                        content,
                    };
                    if let Some(displaced) = saved.states.insert(name.to_string(), entry)
                        && let Some(recovery) = saved.kept.get_mut(name.as_str())
                    {
                        recovery.preserve(displaced);
                    }
                }
                Err(error) => problems.push(SaveProblem {
                    state: name.clone(),
                    error,
                }),
            }
        }
        (saved, problems)
    }

    /// **Make the persisted States hold `saved`**, in the order they were registered, as one change.
    ///
    /// Each entry is taken to its State's version by its migrations and restored into it — the
    /// parts it already has kept by id, so whoever follows them keeps following. An entry that cannot
    /// be used — no such State, a newer version, content that does not make the State — is kept
    /// word for word and written back by every save, and its State stays as it was. Then the data
    /// a State holds about parts its target does not have is cleared, or the State refusing it is
    /// put back as it was. Each State restored raises `<name>.restored`, once everything is done.
    pub fn load(&mut self, saved: Saved) -> Vec<LoadProblem> {
        let Saved {
            mut states,
            mut kept,
        } = saved;
        let mut problems = Vec::new();
        let mut kept_now = std::mem::take(&mut self.kept);
        // A partial load has no authority over entries it does not mention.
        // For each incoming state, merge older recovery data before reusing
        // either slot. Re-reading the same snapshot must not grow the archive.
        let incoming = states
            .keys()
            .chain(kept.keys())
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        for name in incoming {
            let Some(previous) = kept_now.remove(&name) else {
                continue;
            };
            let recovery = match kept.entry(name.clone()) {
                std::collections::btree_map::Entry::Vacant(free) => free.insert(previous),
                std::collections::btree_map::Entry::Occupied(mut current) => {
                    let recovery = current.get_mut();
                    recovery.preserve(SavedState {
                        version: previous.version,
                        content: previous.content,
                    });
                    for snapshot in previous.additional {
                        recovery.preserve(snapshot);
                    }
                    current.into_mut()
                }
            };
            if let Some(displaced) = self.unread.remove(&name)
                && states.get(&name) != Some(&displaced)
            {
                recovery.preserve(displaced);
            }
        }
        self.unread.retain(|name, _| kept_now.contains_key(name));
        // Reserve both slots until the active entry actually commits.
        for name in kept.keys() {
            if let Some(active) = states.get(name) {
                self.unread.insert(name.clone(), active.clone());
            }
        }
        // An entry kept from before is tried like any other when nothing newer is saved for it —
        // the extension it belongs to may be back.
        for (name, mut entry) in kept {
            match states.entry(name) {
                std::collections::btree_map::Entry::Occupied(saved) => {
                    problems.push(LoadProblem::StillKept {
                        state: saved.key().clone(),
                        why: entry.why.clone(),
                    });
                    kept_now.insert(saved.key().clone(), entry);
                }
                std::collections::btree_map::Entry::Vacant(free) => {
                    if let Some(latest) = entry.additional.pop() {
                        self.unread.insert(free.key().clone(), latest.clone());
                        kept_now.insert(free.key().clone(), entry);
                        free.insert(latest);
                    } else {
                        free.insert(SavedState {
                            version: entry.version,
                            content: entry.content,
                        });
                    }
                }
            }
        }
        let order = self.order.clone();
        // A State that refused its own content back — a defect — is said once the batch is done:
        // nothing inside a batch reports or stops.
        let mut defects: Vec<String> = Vec::new();
        let (restored, cleared) = heca_reactive::batch(|| {
            heca_reactive::provisional_removals(|| {
                let mut restored: Vec<Restored> = Vec::new();
                for name in &order {
                    let Some(entry) = states.remove(name.as_str()) else {
                        continue;
                    };
                    match self.restore_one(name, entry, &mut defects) {
                        Ok(done) => restored.push(done),
                        Err(unused) => {
                            let Unused { entry, problem } = *unused;
                            keep(&mut kept_now, name.to_string(), entry, &problem);
                            problems.push(problem);
                        }
                    }
                }
                let cleared = self.clear_dangling(
                    &order,
                    &mut restored,
                    &mut kept_now,
                    &mut problems,
                    &mut defects,
                );
                (restored, cleared)
            })
        });
        for entry in &restored {
            self.unread.remove(entry.state.as_str());
            if let Some(saving) = self
                .states
                .get_mut(&entry.state)
                .and_then(|held| held.saving.as_mut())
            {
                saving.initial = None;
            }
        }
        for (name, entry) in states {
            let problem = LoadProblem::Unknown {
                state: name.clone(),
            };
            keep(&mut kept_now, name, entry, &problem);
            problems.push(problem);
        }
        for defect in &defects {
            eprintln!("[heca] {defect}");
        }
        debug_assert!(defects.is_empty(), "{defects:?}");
        self.kept = kept_now;
        // Every change the load made is heard, after it committed: each State restored, then the
        // data cleared from any State — restored or not — through its own operations' events.
        for done in restored {
            let event = StateEvent::new(restored_event(&done.state));
            self.raise(&done.state, vec![event]);
        }
        for (state, events) in cleared {
            self.raise(&state, events);
        }
        problems
    }

    /// A newly available extension gets its own pending data through the same
    /// migration, reference and event path as a load at startup.
    pub(super) fn recover_registered(&mut self, name: &Name) {
        let Some(entry) = self.kept.remove(name.as_str()) else {
            return;
        };
        let mut saved = Saved::default();
        saved.kept.insert(name.to_string(), entry);
        if let Some(active) = self.unread.remove(name.as_str()) {
            saved.states.insert(name.to_string(), active);
        }
        for problem in self.load(saved) {
            eprintln!("[heca] {problem}");
        }
    }

    /// **Drop the kept entry of `state`** — the one way a saved entry nobody could use goes.
    /// Whether there was one.
    pub fn forget(&mut self, state: &str) -> bool {
        self.unread.remove(state);
        self.kept.remove(state).is_some()
    }

    /// Restore `entry` into the State `name`: migrated, then restored; on a refusal the State is put
    /// back as it was and the entry handed back with why.
    fn restore_one(
        &mut self,
        name: &Name,
        entry: SavedState,
        defects: &mut Vec<String>,
    ) -> Result<Restored, Box<Unused>> {
        let Some(held) = self.states.get_mut(name) else {
            let problem = LoadProblem::Unknown {
                state: name.to_string(),
            };
            return Err(Box::new(Unused { entry, problem }));
        };
        let Some(saving) = &held.saving else {
            let problem = LoadProblem::NotSaved {
                state: name.clone(),
            };
            return Err(Box::new(Unused { entry, problem }));
        };
        if entry.version > saving.version {
            let problem = LoadProblem::Newer {
                state: name.clone(),
                version: entry.version,
                reads: saving.version,
            };
            return Err(Box::new(Unused { entry, problem }));
        }
        let broken = |error| LoadProblem::Broken {
            state: name.clone(),
            error,
            kept: true,
        };
        let content = match migrated(saving, entry.version, entry.content.clone()) {
            Ok(content) => content,
            Err(error) => {
                return Err(Box::new(Unused {
                    entry,
                    problem: broken(error),
                }));
            }
        };
        let start = match held.state.saved() {
            Ok(start) => start,
            Err(error) => {
                return Err(Box::new(Unused {
                    entry,
                    problem: broken(error),
                }));
            }
        };
        if let Err(error) = held.state.restore(content) {
            defects.extend(put_back(name, &mut *held.state, start));
            return Err(Box::new(Unused {
                entry,
                problem: broken(error),
            }));
        }
        Ok(Restored {
            state: name.clone(),
            start,
            entry,
        })
    }

    /// After a load, the data every State holds about parts its targets do not have: cleared by the
    /// State's own operations when it said so, or the State put back as it was when it refuses.
    /// Walked in registration order, so what a clearing removes reaches the States after it.
    fn clear_dangling(
        &mut self,
        order: &[Name],
        restored: &mut Vec<Restored>,
        kept: &mut BTreeMap<String, Kept>,
        problems: &mut Vec<LoadProblem>,
        defects: &mut Vec<String>,
    ) -> Vec<(Name, Vec<StateEvent>)> {
        // A later refusal can invalidate earlier clears. Keep their inverses and
        // publish only the final pass. Every restart consumes a restored entry.
        let mut cleared = Vec::new();
        let mut pending = order.iter();
        while let Some(name) = pending.next() {
            let missing = self.missing_targets(name);
            if missing.is_empty() {
                continue;
            }
            match self.clear_one(name, &missing) {
                Ok(change) => cleared.push(change),
                Err(problem) => {
                    let had_entry = restored.iter().any(|entry| &entry.state == name);
                    defects.extend(self.give_back(name, restored, kept, problem, problems));
                    if had_entry && self.missing_targets(name).is_empty() {
                        continue;
                    }
                    // The old referring state still needs the target. Trace a refusal
                    // through cascading clears to the load that removed the part.
                    let blocked = self.blocked_targets(name, &cleared);
                    if !restored.iter().any(|entry| blocked.contains(&entry.state)) {
                        continue;
                    }
                    for Cleared { state, undo, .. } in cleared.drain(..).rev() {
                        if let Some(held) = self.states.get_mut(&state) {
                            defects.extend(held.state.undo(&*undo).into_iter().map(|error| {
                                format!("could not undo clearing {state:?}: {error}")
                            }));
                        }
                    }
                    for target in order.iter().filter(|target| blocked.contains(*target)) {
                        if restored.iter().any(|entry| &entry.state == target) {
                            let problem = LoadProblem::Broken {
                                state: target.clone(),
                                error: ApplyError::Refused(format!(
                                    "the load would break a reference held by {name:?}"
                                )),
                                kept: true,
                            };
                            defects
                                .extend(self.give_back(target, restored, kept, problem, problems));
                        }
                    }
                    pending = order.iter();
                }
            }
        }
        cleared
            .into_iter()
            .map(|change| (change.state, change.events))
            .collect()
    }

    fn blocked_targets(&self, name: &Name, cleared: &[Cleared]) -> std::collections::HashSet<Name> {
        let missing = self.missing_targets(name);
        let refuses = missing
            .iter()
            .any(|(r, _)| r.on_remove() == OnRemove::Refuse);
        let mut blocked = std::collections::HashSet::new();
        let mut parts = Vec::new();
        for (reference, ids) in missing {
            if !refuses || reference.on_remove() == OnRemove::Refuse {
                parts.extend(ids.into_iter().map(|id| (reference.target().clone(), id)));
            }
        }
        // Trace the missing part, not all removals in its State. Two rows can
        // have been cleared by completely independent loads.
        while let Some((target, id)) = parts.pop() {
            let mut traced = false;
            if let Some(change) = cleared.iter().find(|c| c.state == target) {
                for cause in &change.causes {
                    if cause.removed.contains(&id) {
                        parts.push((cause.target.clone(), cause.id.clone()));
                        traced = true;
                    }
                }
            }
            if !traced {
                blocked.insert(target);
            }
        }
        blocked
    }

    fn missing_targets(&self, name: &Name) -> Vec<(crate::Reference, Vec<serde_json::Value>)> {
        let Some(held) = self.states.get(name) else {
            return Vec::new();
        };
        held.references
            .iter()
            .filter_map(|reference| {
                let target = self.states.get(reference.target())?;
                let gone: Vec<_> = held
                    .state
                    .referenced(reference.target())
                    .into_iter()
                    .filter(|id| !target.state.contains(id))
                    .collect();
                (!gone.is_empty()).then(|| (reference.clone(), gone))
            })
            .collect()
    }

    /// Clear the data the State `name` holds about `missing` parts, or say why it cannot be.
    fn clear_one(
        &mut self,
        name: &Name,
        missing: &[(crate::Reference, Vec<serde_json::Value>)],
    ) -> Result<Cleared, LoadProblem> {
        let held = self
            .states
            .get_mut(name)
            .expect("references belong to a registered state");
        if let Some((reference, ids)) = missing
            .iter()
            .find(|(reference, _)| reference.on_remove() == OnRemove::Refuse)
        {
            return Err(LoadProblem::Dangling {
                state: name.clone(),
                target: reference.target().clone(),
                id: ids.first().cloned().unwrap_or_default(),
                kept: false,
            });
        }
        let reached: Vec<(&crate::Reference, &[serde_json::Value])> = missing
            .iter()
            .map(|(reference, ids)| (reference, ids.as_slice()))
            .collect();
        let broken = |error| LoadProblem::Broken {
            state: name.clone(),
            error,
            kept: false,
        };
        let mut causes = Vec::new();
        let ops = match held.state.clearing(&reached, Some(&mut causes)) {
            Clearing::Ops(ops) => ops,
            Clearing::Refused { target, id } => {
                return Err(LoadProblem::Dangling {
                    state: name.clone(),
                    target,
                    id,
                    kept: false,
                });
            }
        };
        held.state
            .check(&*ops)
            .map_err(|(_, error)| broken(error))?;
        let (undo, events) = held
            .state
            .apply(&*ops)
            .map_err(|failed| broken(failed.error))?;
        Ok(Cleared {
            state: name.clone(),
            undo,
            events,
            causes,
        })
    }

    /// Put the State `name` back as it was before the load, and keep its entry with why.
    fn give_back(
        &mut self,
        name: &Name,
        restored: &mut Vec<Restored>,
        kept: &mut BTreeMap<String, Kept>,
        mut problem: LoadProblem,
        problems: &mut Vec<LoadProblem>,
    ) -> Option<String> {
        let mut defect = None;
        if let Some(at) = restored.iter().position(|done| &done.state == name) {
            if let LoadProblem::Broken { kept, .. } | LoadProblem::Dangling { kept, .. } =
                &mut problem
            {
                *kept = true;
            }
            let done = restored.remove(at);
            if let Some(held) = self.states.get_mut(name) {
                defect = put_back(name, &mut *held.state, done.start);
            }
            keep(kept, name.to_string(), done.entry, &problem);
        }
        problems.push(problem);
        defect
    }
}

/// Put `state` back to `start`, the content it held before the load — the safety net for a restore
/// that refused after writing. A State that cannot take back its own content is a defect in it: the
/// words saying so, for after the batch.
fn put_back(name: &Name, state: &mut dyn Erased, start: serde_json::Value) -> Option<String> {
    heca_reactive::restoring_removals(||state.restore(start)).err().map(|error| {
        format!(
            "State {name:?} refused its own content back ({error}) — a defect in the State; it may \
             be left part-loaded"
        )
    })
}

/// Keep `entry` under `name`, with why it was not used.
fn keep(kept: &mut BTreeMap<String, Kept>, name: String, entry: SavedState, why: &LoadProblem) {
    kept.entry(name).or_insert_with(|| Kept {
        version: entry.version,
        content: entry.content,
        why: why.to_string(),
        additional: Vec::new(),
    });
}

impl Kept {
    fn preserve(&mut self, snapshot: SavedState) {
        if (self.version != snapshot.version || self.content != snapshot.content)
            && !self.additional.contains(&snapshot)
        {
            self.additional.push(snapshot);
        }
    }
}

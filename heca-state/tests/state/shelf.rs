//! **A shelf of titled items in order** — the State the registry's tests run on. One type, any
//! number of shelves: its name is its own data, as a plugin State's is.

use heca_reactive::{KeyedVec, ReadKeyedVec, Signal, SignalGet, SignalUpdate, signal};
use heca_state::{
    ApplyError, Migration, Name, OnRemove, OpIds, Pending, Reference, State, StateEvent, StateKey,
};
use serde::{Deserialize, Serialize};

pub type ItemId = u32;

pub struct Shelf {
    name: Name,
    items: KeyedVec<ItemId, Signal<String>>,
    /// Extra event names it declares, to try a badly spelt one.
    extra_events: Vec<Name>,
    /// A shelf whose renames pass their check and then fail to apply — a State with a defect.
    defective: bool,
    /// A shelf whose removals pass their check and then fail to apply.
    defective_removals: bool,
    /// The shelves whose items it holds data about.
    references: Vec<Reference>,
    /// Which of its items are about which item of which shelf: `(item, shelf, its item)`.
    about: Vec<(ItemId, Name, ItemId)>,
    /// Whether it is saved, its version, and the versions its migrations start from.
    saved: Option<(u32, Vec<u32>)>,
    /// A shelf whose restore changes its items and then refuses any content but this, its own
    /// start — a defective restore, which the registry puts back.
    failing_restore: Option<Vec<(ItemId, String)>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ShelfOp {
    Twice {
        id: ItemId,
        remove: bool,
    },
    Added {
        after: Option<ItemId>,
        id: ItemId,
        title: String,
    },
    Removed {
        id: ItemId,
    },
    Renamed {
        id: ItemId,
        title: String,
    },
    Moved {
        id: ItemId,
        after: Option<ItemId>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShelfContent {
    pub name: String,
    pub items: Vec<(ItemId, String)>,
}

impl Shelf {
    /// A shelf called `name` holding `items`, in order.
    pub fn new(name: &str, items: &[(ItemId, &str)]) -> Self {
        let shelf = Self {
            name: Name::from(name.to_owned()),
            items: KeyedVec::new(),
            extra_events: Vec::new(),
            defective: false,
            defective_removals: false,
            references: Vec::new(),
            about: Vec::new(),
            saved: None,
            failing_restore: None,
        };
        for (id, title) in items {
            let title = (*title).to_owned();
            if let Err(refused) = shelf.items.push(*id, || signal(title)) {
                panic!("a test shelf with item {id} twice: {refused}");
            }
        }
        shelf
    }

    /// The key that reaches the shelf called `name`.
    pub fn key(name: &str) -> StateKey<Shelf> {
        StateKey::named(Name::from(name.to_owned()))
    }

    pub fn declaring(mut self, event: Name) -> Self {
        self.extra_events.push(event);
        self
    }

    pub fn defective(mut self) -> Self {
        self.defective = true;
        self
    }

    /// A shelf saved at `version`, with migrations from each of `steps`. Each step adds
    /// `" v<next>"` to every title, so a test sees which steps ran.
    pub fn saved(mut self, version: u32, steps: &[u32]) -> Self {
        self.saved = Some((version, steps.to_vec()));
        self
    }

    /// A shelf whose restore changes its items, then refuses any content but what it holds now.
    pub fn failing_restore(mut self) -> Self {
        self.failing_restore = Some(self.titles());
        self
    }

    pub fn defective_removals(mut self) -> Self {
        self.defective_removals = true;
        self
    }

    /// A shelf holding data about the items of the shelf `target`.
    pub fn referring(mut self, target: &str, on_remove: OnRemove) -> Self {
        self.references
            .push(Reference::to(Name::from(target.to_owned()), on_remove));
        self
    }

    /// Its `item` is about the item `of` of the shelf `shelf`.
    pub fn about(mut self, item: ItemId, shelf: &str, of: ItemId) -> Self {
        self.about.push((item, Name::from(shelf.to_owned()), of));
        self
    }

    /// The items, to follow.
    pub fn items(&self) -> ReadKeyedVec<ItemId, Signal<String>> {
        self.items.read_only()
    }

    /// The items and their titles, in order, read without following.
    pub fn titles(&self) -> Vec<(ItemId, String)> {
        self.items
            .keys_untracked()
            .into_iter()
            .filter_map(|id| Some((id, self.items.get_untracked(&id)?.get_untracked())))
            .collect()
    }

    fn changed(&self) -> Name {
        Name::from(format!("{}.changed", self.name))
    }
}

fn refused(error: impl std::fmt::Display) -> ApplyError {
    ApplyError::Refused(error.to_string())
}

impl State for Shelf {
    type Op = ShelfOp;
    type Id = ItemId;
    type Content = ShelfContent;

    fn name(&self) -> Name {
        self.name.clone()
    }

    fn events(&self) -> Vec<Name> {
        let mut events = vec![self.changed()];
        events.extend(self.extra_events.iter().cloned());
        events
    }

    fn schema_version(&self) -> u32 {
        self.saved.as_ref().map_or(1, |(version, _)| *version)
    }

    fn persisted(&self) -> bool {
        self.saved.is_some()
    }

    fn migrations(&self) -> Vec<Migration> {
        let steps = self
            .saved
            .as_ref()
            .map(|(_, steps)| steps.clone())
            .unwrap_or_default();
        steps
            .into_iter()
            .map(|from| Migration::up_from(from, move |content| marked(content, from + 1)))
            .collect()
    }

    fn referenced(&self, target: &Name) -> Vec<serde_json::Value> {
        self.about
            .iter()
            .filter(|(item, shelf, _)| shelf == target && self.contains(item))
            .map(|(_, _, of)| serde_json::json!(of))
            .collect()
    }

    fn references(&self) -> Vec<Reference> {
        self.references.clone()
    }

    fn referencing(&self, target: &Name, id: &serde_json::Value) -> Vec<ShelfOp> {
        self.about
            .iter()
            .filter(|(item, shelf, of)| {
                shelf == target && id.as_u64() == Some(u64::from(*of)) && self.contains(item)
            })
            .map(|(item, _, _)| ShelfOp::Removed { id: *item })
            .collect()
    }

    fn ids(op: &ShelfOp) -> OpIds<ItemId> {
        let ids = OpIds::none();
        match op {
            ShelfOp::Twice { id, remove: false } => ids.creates(*id).creates(*id),
            ShelfOp::Twice { id, remove: true } => ids.removes(*id).removes(*id),
            ShelfOp::Added { after, id, .. } => match after {
                Some(after) => ids.names(*after).creates(*id),
                None => ids.creates(*id),
            },
            ShelfOp::Removed { id } => ids.removes(*id),
            ShelfOp::Renamed { id, .. } => ids.names(*id),
            ShelfOp::Moved { id, after } => match after {
                Some(after) => ids.names(*id).names(*after),
                None => ids.names(*id),
            },
        }
    }

    fn check(&self, op: &ShelfOp, _: &Pending<'_, Self>) -> Result<(), ApplyError> {
        match op {
            ShelfOp::Added { title, .. } | ShelfOp::Renamed { title, .. } if title.is_empty() => {
                Err(refused("an item has a title"))
            }
            ShelfOp::Moved {
                id,
                after: Some(after),
            } if id == after => Err(refused("an item cannot go after itself")),
            _ => Ok(()),
        }
    }

    fn apply(&mut self, op: &ShelfOp) -> Result<ShelfOp, ApplyError> {
        match op {
            ShelfOp::Twice { .. } => panic!("duplicate mutations reached apply"),
            ShelfOp::Added { after, id, title } => {
                let title = title.clone();
                self.items
                    .insert(after.as_ref(), *id, || signal(title))
                    .map_err(refused)?;
                Ok(ShelfOp::Removed { id: *id })
            }
            ShelfOp::Removed { id } => {
                if self.defective_removals {
                    return Err(refused("a defective shelf cannot remove"));
                }
                let title = self
                    .items
                    .get_untracked(id)
                    .map(|title| title.get_untracked())
                    .ok_or_else(|| refused("no such item"))?;
                let after = self.items.remove(id).map_err(refused)?;
                Ok(ShelfOp::Added {
                    after,
                    id: *id,
                    title,
                })
            }
            ShelfOp::Renamed { id, title } => {
                if self.defective {
                    return Err(refused("a defective shelf cannot rename"));
                }
                let shown = self
                    .items
                    .get_untracked(id)
                    .ok_or_else(|| refused("no such item"))?;
                let old = shown.get_untracked();
                shown.set(title.clone());
                Ok(ShelfOp::Renamed {
                    id: *id,
                    title: old,
                })
            }
            ShelfOp::Moved { id, after } => {
                let before = self.items.move_after(id, after.as_ref()).map_err(refused)?;
                Ok(ShelfOp::Moved {
                    id: *id,
                    after: before,
                })
            }
        }
    }

    fn contains(&self, id: &ItemId) -> bool {
        self.items.contains_untracked(id)
    }

    fn event(&self, op: &ShelfOp, inverse: &ShelfOp) -> StateEvent {
        let event = StateEvent::new(self.changed());
        match (op, inverse) {
            (ShelfOp::Twice { .. }, _) => unreachable!(),
            (ShelfOp::Added { id, title, .. }, _) => event
                .kind("added")
                .data(serde_json::json!({ "id": id, "title": title })),
            // The item is gone: what it was is in the inverse.
            (ShelfOp::Removed { id }, ShelfOp::Added { title, .. }) => event
                .kind("removed")
                .data(serde_json::json!({ "id": id, "title": title })),
            (ShelfOp::Removed { id }, _) => {
                event.kind("removed").data(serde_json::json!({ "id": id }))
            }
            (ShelfOp::Renamed { id, title }, _) => event
                .kind("renamed")
                .data(serde_json::json!({ "id": id, "title": title })),
            (ShelfOp::Moved { id, .. }, _) => {
                event.kind("moved").data(serde_json::json!({ "id": id }))
            }
        }
    }

    fn snapshot(&self) -> ShelfContent {
        ShelfContent {
            name: self.name.to_string(),
            items: self.titles(),
        }
    }

    fn restore(&mut self, content: ShelfContent) -> Result<(), ApplyError> {
        if content.name != self.name.as_str() {
            return Err(refused("the content is another shelf's"));
        }
        self.items
            .reconcile(content.items, signal, |title, new| title.set(new))
            .map_err(|error| ApplyError::Content(error.to_string()))?;
        if self
            .failing_restore
            .as_ref()
            .is_some_and(|start| self.titles() != *start)
        {
            return Err(refused("this shelf refuses after changing its items"));
        }
        Ok(())
    }
}

/// The key the tests' main shelf is reached with.
pub fn main_key() -> StateKey<Shelf> {
    Shelf::key("shelf")
}

/// Read every title and the order, so an effect doing this follows the whole shelf.
pub fn follow_all(items: &ReadKeyedVec<ItemId, Signal<String>>) {
    for id in items.keys() {
        if let Some(title) = items.get(&id) {
            title.get();
        }
    }
}

/// `content` with `" v<version>"` added to every title — what each test migration does.
fn marked(mut content: serde_json::Value, version: u32) -> Result<serde_json::Value, ApplyError> {
    let items = content
        .get_mut("items")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| refused("the content has no items"))?;
    for item in items {
        let title = item
            .get_mut(1)
            .and_then(|title| title.as_str().map(|text| format!("{text} v{version}")))
            .ok_or_else(|| refused("an item has no title"))?;
        item[1] = serde_json::Value::String(title);
    }
    Ok(content)
}

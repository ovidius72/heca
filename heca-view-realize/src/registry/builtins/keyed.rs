//! The wire's keyed content version drives a native live child range.
use super::*;
use heca_grid_ui::builders::{LayoutExt, MapChildren, Parent};
use heca_grid_ui::{Component, Length, WidgetModel};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    hash::{Hash, Hasher},
    rc::Rc,
};

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Inputs {
    content_key: Option<String>,
    texts: BTreeMap<String, String>,
}

struct Prepared {
    version: String,
    generation: u64,
    child: RefCell<Option<WidgetModel>>,
    visibility: heca_reactive::ReadSignal<bool>,
}

impl PartialEq for Prepared {
    fn eq(&self, other: &Self) -> bool {
        self.version == other.version && self.generation == other.generation
    }
}

impl Eq for Prepared {}

impl Hash for Prepared {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.version.hash(state);
        self.generation.hash(state);
    }
}

struct Content {
    children: Rc<super::super::state::Inputs<Vec<Rc<Prepared>>>>,
    texts: RefCell<BTreeMap<String, String>>,
}

pub(super) fn build(node: &ViewNode, _: &mut RealizeCx<'_>) -> Result<Flex, RealizeError> {
    let children = super::super::state::Inputs::new(Vec::<Rc<Prepared>>::new());
    let column = Flex::column()
        .width(Length::FULL)
        .child(children.source.map(|item| {
            // Each fresh entry is prepared by the registry before it is handed to the list.
            // The keyed range calls this factory once for the generation that owns the model.
            item.child
                .borrow_mut()
                .take()
                .expect("unplaced described child")
        }));
    let mut column = if let Some(key) = node.declared_key() {
        column.key(key)
    } else {
        column
    };
    super::super::bindings::share(
        &mut column,
        node,
        Rc::new(Content {
            children,
            texts: RefCell::new(BTreeMap::new()),
        }),
    );
    Ok(column)
}

pub(super) fn update(
    component: &mut dyn Component,
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<bool, RealizeError> {
    let input: Inputs = cx.state(node)?;
    let wrapper_key = component.base().key.clone();
    let version = match input.content_key {
        Some(key) => key,
        None => serde_json::to_string(&node.children).map_err(|error| {
            RealizeError::invalid_property(node.kind.clone(), "children", error.to_string())
        })?,
    };
    let bound = super::super::bindings::get::<Content>(component, node)?;
    let current = bound.children.source.get_untracked();
    let current = current.first();
    let changed = current.is_none_or(|current| current.version != version);
    let applied;
    if changed {
        // Factories are fallible. Finish preparing the new child and its form readers before
        // publishing the new key, leaving the currently shown child intact on error.
        let mut child = cx.stage_forms(|cx| {
            if node.children.len() == 1 {
                cx.child(node, 0)
            } else {
                Ok(Flex::column().child(cx.children(node)?).into())
            }
        })?;
        applied = write_words(
            child.as_mut(),
            wrapper_key.as_deref(),
            &input.texts,
            BTreeMap::new(),
        );
        child.base_mut().built_from = Some(version.clone());
        let visibility = child.base().visible.read_only();
        bound.children.source.set(vec![Rc::new(Prepared {
            version,
            generation: current.map_or(0, |item| item.generation.wrapping_add(1)),
            child: RefCell::new(Some(child)),
            visibility,
        })]);
    } else {
        let previous = bound.texts.borrow().clone();
        if previous == input.texts {
            return Ok(true);
        }
        applied = if let Some(current) = current
            && !input.texts.is_empty()
        {
            let mut pending = current.child.borrow_mut();
            let active = pending.as_mut().or_else(|| {
                // A current child can be playing its own exit. The signal identity belongs
                // to the prepared declaration, including when it acquires a retained focus ID.
                component
                    .base_mut()
                    .children
                    .iter_mut()
                    .find(|child| child.base().visible.read_only() == current.visibility)
            });
            match active {
                Some(child) => write_words(
                    child.as_mut(),
                    wrapper_key.as_deref(),
                    &input.texts,
                    previous,
                ),
                None => BTreeMap::new(),
            }
        } else {
            BTreeMap::new()
        };
    }
    *bound.texts.borrow_mut() = applied;
    Ok(true)
}

/// Keep the wire map readable by opaque host factories, whose own builders are unavailable to
/// the registry. The wrapper's key also names its single child when that child can display text.
fn write_words(
    child: &mut dyn Component,
    wrapper_key: Option<&str>,
    texts: &BTreeMap<String, String>,
    mut applied: BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    applied.retain(|key, text| texts.get(key) == Some(text));
    if texts.is_empty() {
        return applied;
    }
    // The compatibility map names content already described. Put nested live ranges in step
    // before addressing their current descendants, even when the frame has yet to lay them out.
    heca_grid_ui::reconcile::settle_children(child.base_mut());
    for (key, text) in texts {
        if applied.get(key) != Some(text)
            && ((wrapper_key == Some(key.as_str()) && child.set_text(text.clone()))
                || heca_grid_ui::hint::set_text_by_key(child, key, text))
        {
            applied.insert(key.clone(), text.clone());
        }
    }
    applied
}

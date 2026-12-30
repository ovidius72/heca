//! Ownership is assigned at the entry point. Caller-supplied metadata cannot claim a host action.
use std::rc::Rc;

use super::{ActionCatalog, ActionMeta, ActionRegistry, DynamicHandler};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    Host,
    Extension,
    // The declaration list is frozen before startup. A name alone would also
    // select a rejected second handler from the very same service.
    Service(String, usize),
    Provider(String),
}

impl Owner {
    fn label(&self) -> String {
        match self {
            Self::Host => "the host".into(),
            Self::Extension => "the extension".into(),
            Self::Service(name, index) => format!("service '{name}' (declaration {})", index + 1),
            Self::Provider(kind) => format!("component '{kind}'"),
        }
    }
}

impl ActionRegistry {
    pub(crate) fn install_declared(&mut self) {
        crate::actions::declared::each(|d| {
            let entry = Registration {
                handler: Some(DynamicHandler::Native(d.handler.clone())),
                owner: Owner::Host,
                placements: vec![ActionHandle::new(d.meta.name.clone(), None, false)],
            };
            self.dyn_handlers.insert(d.meta.name.clone(), entry);
        });
    }

    pub(crate) fn accepts_service_action(&self, name: &str, service: &str, index: usize) -> bool {
        matches!(self.dyn_handlers.get(name).map(|entry| &entry.owner),
            Some(Owner::Service(owner, ordinal)) if owner == service && *ordinal == index)
    }
}

type Install = fn(&mut ActionRegistry, &mut ActionCatalog) -> Result<ActionHandle, DuplicateAction>;

/// One inventory for reservation and installation. Server catalogs never install window handlers.
const WINDOW_ACTIONS: &[(&str, Install)] = &[
    (
        crate::notification::NOTIFY,
        crate::notification::register_notify_action,
    ),
    (
        crate::project_trust::TRUST_PROJECT,
        crate::project_trust::register_trust_action,
    ),
    (
        crate::chrome::CURSOR_ACTION,
        crate::chrome::register_expose_cursor,
    ),
];

pub(crate) fn register_window_actions(
    registry: &mut ActionRegistry,
    catalog: &mut ActionCatalog,
    conflicts: &mut crate::app::conflicts::Conflicts,
) {
    for &(name, install) in WINDOW_ACTIONS {
        if let Err(error) = install(registry, catalog) {
            heca_grid_ui::defect(format_args!("cannot register {name}: {error:?}"));
        }
    }
    // The server starts with these same declarations. Only a free name may
    // subsequently be acquired by a window-local dock.
    crate::entry::register_queued_actions(registry, catalog, conflicts);
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DuplicateAction {
    pub(crate) id: String,
    pub(crate) kept: String,
    pub(crate) rejected: String,
    pub(crate) replaced: bool,
}

/// A distinct allocation per registration lets a late unmount identify its own generation.
#[derive(Debug, Clone)]
pub struct ActionHandle {
    name: String,
    mount: Rc<Option<String>>,
    replaced: bool,
}

impl ActionHandle {
    fn new(name: String, mount: Option<&str>, replaced: bool) -> Self {
        Self {
            name,
            mount: Rc::new(mount.map(str::to_owned)),
            replaced,
        }
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn mount(&self) -> Option<&str> {
        self.mount.as_deref()
    }

    pub(crate) fn replacement(&self) -> Option<DuplicateAction> {
        self.replaced.then(|| DuplicateAction {
            id: self.name.clone(),
            kept: Owner::Extension.label(),
            rejected: "its earlier declaration".into(),
            replaced: true,
        })
    }
}

impl PartialEq for ActionHandle {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && Rc::ptr_eq(&self.mount, &other.mount)
    }
}

impl Eq for ActionHandle {}

#[derive(Clone)]
pub(super) struct Registration {
    pub(super) handler: Option<DynamicHandler>,
    owner: Owner,
    placements: Vec<ActionHandle>,
}

impl ActionRegistry {
    /// The registration a call runs: the one at `mount`, or the unplaced one for `None`.
    pub(crate) fn target(&self, name: &str, mount: Option<&str>) -> Option<&ActionHandle> {
        let entry = self.dyn_handlers.get(name)?;
        entry.handler.as_ref()?;
        entry.placements.iter().find(|h| h.mount() == mount)
    }
}

pub(crate) fn register_provider(
    registry: &mut ActionRegistry,
    catalog: &mut ActionCatalog,
    meta: ActionMeta,
    kind: &str,
    mount: &str,
) -> Result<ActionHandle, DuplicateAction> {
    register_handler(
        registry,
        catalog,
        meta,
        Some(DynamicHandler::Provider),
        Owner::Provider(kind.into()),
        Some(mount),
    )
}

pub(super) fn register_handler(
    registry: &mut ActionRegistry,
    catalog: &mut ActionCatalog,
    mut meta: ActionMeta,
    handler: Option<DynamicHandler>,
    owner: Owner,
    mount: Option<&str>,
) -> Result<ActionHandle, DuplicateAction> {
    let name = meta.name.clone();
    let refused = |kept: String| DuplicateAction {
        id: name.clone(),
        kept,
        rejected: match mount {
            Some(id) => format!("{} (mount '{id}')", owner.label()),
            None => owner.label(),
        },
        replaced: false,
    };
    meta.owner = match &owner {
        Owner::Provider(kind) => Some(kind.clone()),
        _ => None,
    };
    if owner != Owner::Host && WINDOW_ACTIONS.iter().any(|(id, _)| *id == name) {
        return Err(refused(Owner::Host.label()));
    }
    let current = registry.dyn_handlers.get(&name);
    if let Some(entry) = current {
        if entry.owner != owner
            || matches!(owner, Owner::Service(..) | Owner::Host)
            || (mount.is_some() && entry.placements.iter().any(|seat| seat.mount() == mount))
        {
            return Err(refused(entry.owner.label()));
        }
    } else if catalog.find(&name).is_some() && !catalog.is_builtin(&name) {
        return Err(refused("the existing declaration".into()));
    }
    // A further placement of an accepted dock kind shares the kind's declaration.
    if current.is_none() || mount.is_none() {
        if let Some(confirm) = &mut meta.confirm {
            for button in &mut confirm.buttons {
                if button.label.is_empty() {
                    button.label.clone_from(&meta.label);
                }
            }
        }
        catalog
            .insert_dynamic(meta)
            .map_err(|kept| refused(kept.into()))?;
    }
    let entry = registry
        .dyn_handlers
        .entry(name.clone())
        .or_insert_with(|| Registration {
            handler: None,
            owner,
            placements: Vec::new(),
        });
    let replaced = !entry.placements.is_empty() && mount.is_none();
    let handle = ActionHandle::new(name, mount, replaced);
    if replaced {
        entry.placements.clear();
    }
    entry.placements.push(handle.clone());
    entry.handler = handler;
    Ok(handle)
}

/// Retire only the placement that acquired this handle. Other mounts share the kind's handler.
pub(crate) fn unregister_dynamic(
    registry: &mut ActionRegistry,
    catalog: &mut ActionCatalog,
    handle: &ActionHandle,
) -> bool {
    if catalog.is_builtin(handle.name()) {
        return false;
    }
    let Some(entry) = registry.dyn_handlers.get_mut(handle.name()) else {
        return false;
    };
    let Some(index) = entry.placements.iter().position(|g| g == handle) else {
        return false;
    };
    entry.placements.swap_remove(index);
    if entry.placements.is_empty() {
        registry.dyn_handlers.remove(handle.name());
        catalog.remove_dynamic(handle.name());
    }
    true
}

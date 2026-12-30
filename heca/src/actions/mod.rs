//! Actions — what exists and what it says about itself ([`catalog`]), what runs when one fires
//! ([`registry`]), and what asks the user first ([`confirm`]). The built-in set is [`builtins`](mod@builtins).
//!
//! How an action declares its arguments is not action-specific and lives in [`crate::args`].

mod builtins;
mod catalog;
mod confirm;
mod declared;
pub(crate) use declared::{WindowActions, is_declared};
mod described;
mod registry;
mod sides;

#[cfg(test)]
pub(crate) use sides::Sides as SidesForTests;
#[cfg(test)]
pub(crate) fn sides_for_tests() -> SidesForTests {
    sides::Sides::from_builtins()
}
#[cfg(test)]
mod testing;

/// A name the built-in action of this kind is known by.
pub(crate) fn builtin_name(kind: crate::input::WmActionKind) -> Option<&'static str> {
    sides::shared().name_of(kind)
}

pub use builtins::builtins;
pub use catalog::{
    ActionCatalog, ActionCatalogSnapshot, ActionCategory, ActionMeta, GENERIC_ACTION_ICON, Side,
    builtin_args, builtin_side,
};
pub use confirm::{ButtonRole, ConfirmSpec, Outcome, ResponseButton};
pub(crate) use described::{describe, parse_widget_args};
pub(crate) use registry::server::{ServerGate, ServerInvocation, ServerStep};
pub(crate) use registry::{
    ActionHandle, ActionRegistry, ActionResult, DuplicateAction, register_dynamic,
    register_provider, register_window_actions, unregister_dynamic,
};
pub(crate) use registry::{register_server_dynamic, register_service_dynamic};

// Read outside this module only by tests (RPC introspection).
#[cfg(test)]
pub use catalog::ActionInfo;

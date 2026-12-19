//! **How another crate adds to heca** — the lines a program built on heca writes before it calls
//! [`run`].
//!
//! ```ignore
//! fn main() {
//!     heca::regions("sidebar.left").append(|| Planner::new("planner")); // a dock
//!     let demo = heca::extension("demo");                               // who this program is
//!     demo.action("start_worker").label("Start worker").run(start);    // `demo.start_worker`
//!     demo.layer("planner").view(planner_overlay);                     // `demo.planner`
//!     heca::run("heca");
//! }
//! ```
//!
//! Nothing here is a second mechanism. Each door fills the one that already existed — a dock goes
//! into the region list, an action into the [`ActionCatalog`](crate::actions::ActionCatalog) and
//! registry every built-in uses — so what is added is reachable from a key, a menu, the palette and
//! RPC with nothing written for any of them.
//!
//! **What is added is a default.** Where a dock sits and whether a header button shows is the
//! user's to decide: a dock they move stays where they put it, and `[settings] show_*_sidebar` hides
//! a whole side whatever was added to it. (Placement is not saved across runs yet, so a
//! move lasts for the session.)
//!
//! **Which side each door lives on.** heca is going to run as a server holding all state, with each
//! window a client that only draws. The doors are split by that line, so the split
//! routes them rather than redesigning them:
//!
//! | side | doors | why |
//! |---|---|---|
//! | server | [`action`], [`service`] | it changes state, so it runs where the state is |
//! | client | docks (`regions`), layers, pane decoration | it is drawn, so it lives in a window |
//!
//! Every door queues its declarations and the host takes them once, as it starts. A call after
//! that is said out loud and dropped, never ignored quietly.

mod action;
pub(crate) mod app_icon;
pub(crate) mod app_name;
mod extension;
mod launch;
mod layer;
mod mount;
#[cfg(test)]
mod mount_effect_tests;
pub(crate) use launch::launch;
pub use launch::{App, run};
pub use mount::MountCx;
mod root;
pub use root::{Root, RootConfig, WorkspaceApp};
pub(crate) mod service;
pub(crate) mod widgets;
pub use widgets::register_widget;

pub use crate::actions::ActionCatalogSnapshot;
pub(crate) use action::register_queued_actions;
pub(crate) use extension::qualified_name;
pub use extension::{Extension, extension};
pub(crate) use layer::{AddedLayers, rebuild as rebuild_added_layer, register_queued_layers};
pub use layer::{LayerBuilder, LayerCx};
pub use service::{
    ActionCx, ActionRequest, ActionResult, ExtensionConfigError, ExternalRequest, Permit,
    ProjectCx, Projection, RequestOutcome, RequestRef, Requester, SavedError, Scope, Sender,
    ServerEvent, Service, ServiceCx, ServiceInbox, ServiceRegistration, ServiceResult,
    ServiceSendError, ServiceState, ServiceTicket, SessionChange, SessionEntry, SessionEvent,
    SessionKey, SessionState, Sessions, StartCx, StateEvent, Stop, SubmitError, Update,
    WorkspaceKey,
};

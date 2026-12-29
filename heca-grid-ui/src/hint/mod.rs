//! Universal leader / vimium **hint targets** over a laid-out component tree.
//!
//! The host's global picker (a leader like `prefix+/`) lights a letter over **every region that
//! said what a pick does to it** and runs that region's declaration on the keypress. This module is
//! the framework's half: [`collect_hints`] walks the **retained** widget tree (whose `Base.bounds`
//! are filled in by layout each frame) and enumerates every declaration with the rect its letter
//! goes over, and [`fire_hint`] runs one.
//!
//! **Nothing is registered and no id exists.** A widget declares the behaviour itself with
//! [`on_hint`](crate::builders::HintExt::on_hint); a target is addressed by its **path**
//! from the root, which lives exactly as long as the frame it was collected in. That is what makes
//! the picker something a plugin can join: there is no host registry to reach and no host-private
//! intent type to name. It replaced an opaque `HintTargetId` the host mapped back to a
//! `pub(crate)` enum — a shipped feature a plugin could only have a second-class version of.

mod actions;
mod collect;
mod declaration;
mod fire;
mod offer;
#[cfg(test)]
mod tests;

pub use actions::{DeclaredAction, collect_actions, fire_action};
pub(crate) use collect::is_addressable;
pub use collect::{
    SurfaceHints, collect_hints, collect_hints_by_surface, collect_hints_by_surface_scoped,
    collect_hints_scoped, hint_targets_of,
};
pub use declaration::{Hint, IntoHint};
pub(crate) use fire::deliver_hint;
pub use fire::{fire_hint, hint_intent};
pub(crate) use offer::{Assignment, LetterOwner, assign_letter};
pub use offer::{
    clear_hints, offer_hint, offer_hint_by_key, select_key_in_scope, set_selected_by_key,
    set_text_by_key,
};

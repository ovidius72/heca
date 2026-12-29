//! A dialog's specification and its tree. The application owns the pending result,
//! session lifetime and layer membership in [`crate::app::overlays`].

mod modal_root;
mod spec;

#[cfg(test)]
mod tests;

pub(crate) use modal_root::build_modal_root;
pub use spec::OverlayId;
pub(crate) use spec::{ModalAction, ModalResult, ModalSpec};

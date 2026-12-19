use super::{WmAction, WmActionKind};

impl WmAction {
    /// Which variant this is, regardless of its field values — what the registry keys a handler
    /// by, so parameterized variants share one handler.
    pub fn kind(&self) -> WmActionKind {
        self.into()
    }

    /// Confirming or dismissing an overlay. These are resolved by the dispatcher itself, never by a
    /// registered handler: resolving one runs the overlay's completion, which needs the
    /// `ActionRegistry` to dispatch a follow-up — and a handler is given no registry.
    pub fn is_overlay_control(&self) -> bool {
        matches!(
            self,
            WmAction::SubmitOverlay { .. } | WmAction::CloseOverlay { .. }
        )
    }
}

//! Window-owned overlay transactions. The surface builds a tree from a typed spec.
//! Only the application can attach it to a window or run a completion against that window.

use crate::actions::ActionRegistry;
use crate::app_state::{AppState, InputMode};
use crate::chrome::{FormBindings, ModalResult, ModalSpec, OverlayId, build_modal_root};
use std::collections::HashMap;

type Completion = Box<dyn FnOnce(&mut AppState, &ActionRegistry, ModalResult)>;

struct Pending {
    forms: FormBindings,
    complete: Completion,
    dialog: Option<(bool, Vec<crate::chrome::ModalAction>)>,
}

/// One entry per result. Layer order, visibility and focus stay on the window tree.
#[derive(Default)]
pub struct OverlayHost {
    pending: HashMap<OverlayId, Pending>,
}

impl OverlayHost {
    /// A command palette has a result but no form.
    pub(crate) fn on_resolve(
        &mut self,
        id: OverlayId,
        completion: impl FnOnce(&mut AppState, &ActionRegistry, ModalResult) + 'static,
    ) {
        self.register(id, FormBindings::default(), Box::new(completion), None);
    }

    fn register(
        &mut self,
        id: OverlayId,
        forms: FormBindings,
        complete: Completion,
        dialog: Option<ModalSpec>,
    ) {
        self.pending.insert(
            id,
            Pending {
                forms,
                complete,
                dialog: dialog.map(|spec| (spec.dismissible, spec.actions)),
            },
        );
    }

    /// Detach the callback and read the form while the widgets are still mounted.
    fn take(
        &mut self,
        overlay: OverlayId,
        answer: Option<String>,
    ) -> Option<(Completion, ModalResult)> {
        let pending = self.pending.get(&overlay)?;
        if let Some((dismissible, actions)) = &pending.dialog {
            match &answer {
                None if !dismissible => return None,
                Some(id) => {
                    let action = actions.iter().find(|action| action.id == *id)?;
                    if heca_reactive::untrack(action.disabled(&pending.forms)) {
                        return None;
                    }
                }
                None => {}
            }
        }
        let Pending {
            forms, complete, ..
        } = self.withdraw(overlay)?;
        let result = match answer {
            Some(id) => ModalResult::Action {
                id,
                data: forms.collect(),
            },
            None => ModalResult::Dismissed,
        };
        Some((complete, result))
    }

    /// Detach one transaction. Its owner may retire it without submitting a user answer.
    fn withdraw(&mut self, overlay: OverlayId) -> Option<Pending> {
        self.pending.remove(&overlay)
    }

    /// A session change discards callbacks as well as form fields.
    fn discard(&mut self) -> impl Iterator<Item = OverlayId> + '_ {
        self.pending.drain().map(|(id, _)| id)
    }
}

pub(crate) fn discard_overlays(state: &mut AppState) {
    for overlay in state.overlays.discard() {
        state.layers.remove(state.window_root.tree_mut(), overlay.0);
    }
    if matches!(state.input_mode, InputMode::ConfirmDelete) {
        state.input_mode = InputMode::Normal;
    }
    state.session_dialog = None;
    state.open_palette = None;
}

/// Reattachment can keep the same session id when another window restarted it. The
/// required choice is obsolete even though the user cannot dismiss it themselves.
pub(crate) fn withdraw_session_dialog(state: &mut AppState) {
    if let Some(overlay) = state.session_dialog.take() {
        state.overlays.withdraw(overlay);
        remove_layer(state, overlay);
    }
}

fn remove_layer(state: &mut AppState, overlay: OverlayId) {
    // A replacement may already be open when the previous palette's close arrives.
    state.open_palette.take_if(|up| up.id == overlay);
    state.layers.remove(state.window_root.tree_mut(), overlay.0);
    state.needs_redraw = true;
}

/// Remove the layer before a completion can open another one. Host layers without a
/// completion (such as the exposé) still close. Only the first answer runs the callback.
pub(super) fn resolve(
    state: &mut AppState,
    registry: &ActionRegistry,
    overlay: OverlayId,
    answer: Option<String>,
) {
    let pending = state.overlays.take(overlay, answer);
    if state.overlays.pending.contains_key(&overlay) {
        return;
    }
    remove_layer(state, overlay);
    if let Some((complete, result)) = pending {
        complete(state, registry, result);
    }
}

/// Build the dialog before attaching it and registering its completion. The returned id
/// lets the caller address the same dialog even when another one opens above it.
pub(crate) fn open_modal(
    state: &mut AppState,
    spec: ModalSpec,
    completion: impl FnOnce(&mut AppState, &ActionRegistry, ModalResult) + 'static,
) -> Result<OverlayId, heca_view_realize::RealizeError> {
    // The emitter and dismissal gesture need the identity before the tree is mounted.
    let id = OverlayId(state.layers.reserve_id());
    let emit = crate::chrome::layer_emitter(
        &state.event_proxy,
        crate::chrome::surface_key_of(None, id.0),
    );

    let mut forms = FormBindings::default();
    let root = build_modal_root(
        &spec,
        id,
        // The theme this tree is built with: a `PropValue::Color` naming a token resolves against
        // it now. A theme reload rebuilds every overlay, so the token follows.
        &crate::chrome::chrome_gui_theme(state),
        &emit,
        &state.action_shortcuts,
        &mut forms,
    )
    .inspect_err(report_view_error)?;
    mount_registered_overlay(state, id, root);
    state
        .overlays
        .register(id, forms, Box::new(completion), Some(spec));
    Ok(id)
}

/// Mount an on-demand surface above the current layer. The widget owns focus and modality.
pub(crate) fn mount_registered_overlay(
    state: &mut AppState,
    id: OverlayId,
    root: heca_grid_ui::WidgetModel,
) {
    let parent = state.layers.current();
    state
        .layers
        .insert(id.0, parent, root, state.window_root.tree_mut());
    state.needs_redraw = true;
}

/// Failed descriptions leave no mounted placeholder or pending confirmation behind.
fn report_view_error(error: &heca_view_realize::RealizeError) {
    crate::notification::Notification::warning(format!("Could not render UI: {error}"))
        .tag(format!("view.realize:{error}"))
        .send();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_a_result_releases_only_its_form_and_discard_drops_the_others() {
        let mut host = OverlayHost::default();
        let mut layers = crate::chrome::LayerRegistry::default();
        let dialog = OverlayId(layers.reserve_id());
        let palette = OverlayId(layers.reserve_id());
        let mut fields = FormBindings::default();
        let emit: heca_view_realize::IntentEmitter = std::rc::Rc::new(|_| {});
        use crate::chrome::ModalAction;
        use heca_view::build::{Input, Parent, VStack};
        let input = VStack::new()
            .child(Input::new().name("name").default_value("logs"))
            .child(Input::new().name("blank").default_value("   "));
        let _tree = crate::chrome::realize(
            &input.into(),
            &heca_grid_ui::Theme::default(),
            &emit,
            &mut fields,
        )
        .expect("valid input");
        host.register(
            dialog,
            fields,
            Box::new(|_, _, _| panic!("unresolved")),
            Some(
                ModalSpec::message("test", "")
                    .dismissible(false)
                    .action(ModalAction::new("confirm", "OK").disabled_when_empty("name"))
                    .action(ModalAction::new("blank", "Blank").disabled_when_empty("blank"))
                    .action(ModalAction::new("missing", "Missing").disabled_when_empty("absent")),
            ),
        );
        for answer in ["unknown", "blank", "missing"] {
            assert!(
                host.take(dialog, Some(answer.into())).is_none(),
                "{answer} must not consume the dialog"
            );
        }
        assert!(host.take(dialog, None).is_none());
        host.on_resolve(palette, |_, _, _| panic!("discarded"));
        let (_, ModalResult::Action { id, data }) = host
            .take(dialog, Some("confirm".into()))
            .expect("pending dialog")
        else {
            panic!("expected the submitted form");
        };
        assert_eq!(id, "confirm");
        assert_eq!(
            data.get("name").and_then(heca_view::PropValue::as_text),
            Some("logs")
        );
        assert!(host.take(dialog, None).is_none());
        assert_eq!(host.discard().collect::<Vec<_>>(), [palette]);
        assert!(host.take(palette, None).is_none());
    }

    #[test]
    fn the_host_can_retire_a_required_dialog_without_answering_it_or_discarding_its_siblings() {
        let mut host = OverlayHost::default();
        let mut layers = crate::chrome::LayerRegistry::default();
        let dialog = OverlayId(layers.reserve_id());
        let palette = OverlayId(layers.reserve_id());
        host.on_resolve(palette, |_, _, _| panic!("unrelated palette"));
        host.register(
            dialog,
            FormBindings::default(),
            Box::new(|_, _, _| panic!("no answer was chosen")),
            Some(
                ModalSpec::message("Restart", "")
                    .dismissible(false)
                    .action(crate::chrome::ModalAction::new("restart", "Restart")),
            ),
        );
        assert!(host.take(dialog, None).is_none());
        assert!(host.withdraw(dialog).is_some());
        assert!(host.take(dialog, Some("restart".into())).is_none());
        assert!(host.take(palette, None).is_some());
    }

    #[test]
    fn dismissal_consumes_the_result_before_a_late_answer() {
        let mut host = OverlayHost::default();
        let id = OverlayId(crate::chrome::LayerRegistry::default().reserve_id());
        host.on_resolve(id, |_, _, _| panic!("the caller owns the completion"));
        assert!(matches!(
            host.take(id, None),
            Some((_, ModalResult::Dismissed))
        ));
        assert!(host.take(id, Some("late".into())).is_none());
    }
}

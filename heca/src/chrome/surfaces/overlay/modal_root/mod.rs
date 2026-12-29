use heca_grid_ui::builders::{LayoutExt as _, Parent as _};
use heca_grid_ui::{Button, ButtonVariant, Dialog, EventExt as _};

use super::spec::{ModalSpec, OverlayId};
use crate::chrome::{ChromeIntentEmitter, FormBindings};

/// Build the realized `Dialog` tree for a modal. Each action becomes a real `Button` wired the SAME
/// centralized way as every chrome button (action, tooltip and pick, never hand-rolled): its click
/// and its `prefix+/` pick both carry `SubmitOverlay`, and the button is wrapped in
/// [`action_tooltip`](crate::chrome::action_tooltip) so its tip + shortcut come from the action,
/// never a hand-picked string. The `Dialog` itself owns focus/nav/activation.
pub(crate) fn build_modal_root(
    spec: &ModalSpec,
    id: OverlayId,
    theme: &heca_grid_ui::Theme,
    emit: &ChromeIntentEmitter,
    shortcuts: &crate::chrome::ActionShortcuts,
    forms: &mut FormBindings,
) -> Result<heca_grid_ui::WidgetModel, heca_view_realize::RealizeError> {
    // One sink for the body's click and its `prefix+/` pick alike.
    crate::chrome::input::identity::report_unkeyed_description("modal body", &spec.body);
    let body = crate::chrome::realize(&spec.body, theme, &emit.intent_sink(), forms)?;
    let mut dialog = Dialog::new(spec.title.clone())
        .child(body)
        .danger(spec.danger);
    for action in &spec.actions {
        let variant = if action.danger {
            ButtonVariant::Destructive
        } else {
            ButtonVariant::Secondary
        };
        // **The button names its answer**: `submit_overlay` with its id, for a click and its
        // `prefix+/` letter alike. The dialog's layer listens, so the call is stamped with this
        // dialog and answers it, whichever modal is in front.
        let button = Button::from(action.label.clone())
            .variant(variant)
            .disabled(action.disabled(forms))
            .on_press(
                crate::chrome::Intent::new("submit_overlay")
                    .arg("action", crate::chrome::PropValue::Text(action.id.clone())),
            );
        // Tooltip + live shortcut from the action id — the one centralized path. The pick
        // declaration goes on the button itself, which is what `on_hint` is for
        //: a `KeyHint` wrapper used to carry it, costing the
        // button a second pick target.
        dialog = dialog.action(crate::chrome::action_tooltip(
            button,
            &action.id,
            &action.label,
            shortcuts,
        ));
    }
    // Esc / scrim dismissal flows through the same emitter as the buttons, resolved to
    // `ModalResult::Dismissed` in `dispatch_intent`.
    Ok(heca_grid_ui::WidgetModel::new(
        dialog
            .dismissible(spec.dismissible)
            .on_dismiss(id.closer(emit))
            .default_open(true),
    ))
}

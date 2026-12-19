//! Shared fixtures for the pane surface's tests, so each test reads as its assertion rather than
//! its setup.

use heca_core::layout::PaneId;

use super::model::PaneShellModel;
use super::shell::PaneCallbacks;

/// A pane at a plain rect with the default frame — the starting point every test varies one field
/// of.
pub(crate) fn model(pane_id: u64) -> PaneShellModel {
    PaneShellModel {
        pane_id: PaneId(pane_id),
        x: 100.0,
        y: 50.0,
        w: 400.0,
        h: 300.0,
        frame: heca_config::appearance::BorderStyle::Bordered,
        border_color: heca_config::theme::Theme::default().effective_pane_border(),
        active_border_color: heca_config::theme::Theme::default().effective_pane_active_border(),
        border_width: 1.5,
        border_radius: 4.0,
        active_glow: (10.0, 0.55),
        float: None,
        move_modifier: heca_config::theme::ModifierKey::Super,
    }
}

/// The same pane, at a rect a caller chooses — what a column's tests vary.
pub(crate) fn model_at(pane_id: PaneId, x: f32, y: f32, w: f32, h: f32) -> PaneShellModel {
    PaneShellModel {
        pane_id,
        x,
        y,
        w,
        h,
        ..model(pane_id.0)
    }
}

/// Callbacks that record which panes were picked, instead of reaching the event loop — the app's
/// edges and nothing else.
pub(crate) fn recording_callbacks() -> (PaneCallbacks, std::rc::Rc<std::cell::RefCell<Vec<PaneId>>>)
{
    recording_callbacks_following(heca_reactive::signal(None))
}

/// [`recording_callbacks`] whose pane with the keyboard is `active` — the test's own value, set to
/// move the keyboard as the app's `set_active_pane` does.
pub(crate) fn recording_callbacks_following(
    active: heca_reactive::Signal<Option<PaneId>>,
) -> (PaneCallbacks, std::rc::Rc<std::cell::RefCell<Vec<PaneId>>>) {
    let picked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = picked.clone();
    (
        PaneCallbacks {
            pick: std::rc::Rc::new(move |id| sink.borrow_mut().push(id)),
            active_pane: active.read_only(),
        },
        picked,
    )
}

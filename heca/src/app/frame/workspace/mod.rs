//! Mount the workspace before measuring the panes cell; publish changed layout inputs
//! after that measurement and before paint. Each window owns its own controller.

use heca_grid_ui::IdentityExt;
use std::rc::Rc;

mod gather;
use crate::app_state::AppState;
use crate::chrome::panes::workspace::{
    MountedWorkspace, PaneMount, WORKSPACE_KEY, WORKSPACE_SEAT, WorkspaceSurface,
    workspace_node_mut,
};
use gather::gather;

#[derive(Default)]
pub(crate) struct Controller {
    surface: Option<Rc<MountedWorkspace>>,
    last: Option<Inputs>,
    moving: bool,
}

#[derive(PartialEq)]
struct Inputs {
    revision: u64,
    area: heca_core::layout::Rectangle,
    places: bool,
    picks: Option<Vec<(char, crate::app_state::ColumnPickTarget)>>,
}

impl Controller {
    fn needs_sample(&mut self, inputs: Inputs, moving: bool) -> bool {
        let last_motion_frame = std::mem::replace(&mut self.moving, moving);
        if !moving && !last_motion_frame && self.last.as_ref() == Some(&inputs) {
            return false;
        }
        self.last = Some(inputs);
        true
    }
}

pub(crate) fn mount_workspace(state: &mut AppState) {
    if state.workspace_surface.surface.is_some() {
        return;
    }
    state.chrome_state.workspace.session_changed(&state.session);
    let pane = &state.appearance.pane;
    let info_bar = !state.pane_chips.shown(&pane.title_segments).is_empty()
        || !state.pane_buttons.shown(&pane.title_actions).is_empty();
    let seams = PaneMount {
        pane: crate::chrome::panes::pane::callbacks(state),
        header_env: info_bar.then(|| {
            Rc::new(crate::chrome::HeaderEnv {
                segment_names: pane.title_segments.clone(),
                action_names: pane.title_actions.clone(),
                chips: state.pane_chips.clone(),
                buttons: state.pane_buttons.clone(),
                programs: state.client.programs.clone(),
                shortcuts: state.action_shortcuts.clone(),
                catalog: state.action_catalog.clone(),
            })
        }),
        registered: registered_content(state),
    };
    let surface = MountedWorkspace::new(crate::store().workspace(), seams);
    let node = surface
        .values
        .rect()
        .place(WorkspaceSurface::new(surface.values.clone()).key(WORKSPACE_SEAT));
    crate::chrome::seat_in_window(state.window_root.tree_mut(), &[WORKSPACE_SEAT], node.into());
    state.workspace_surface.surface = Some(surface);
}

pub(crate) fn seat_workspace(state: &mut AppState) {
    let inputs = Inputs {
        revision: state.view.revision(),
        area: state.pane_area(),
        places: state.places_open,
        picks: state.input_mode.col_candidates().map(<[_]>::to_vec),
    };
    let moving = state.layout().are_animations_ongoing();
    if !state.workspace_surface.needs_sample(inputs, moving) {
        return;
    }
    let surface = state
        .workspace_surface
        .surface
        .clone()
        .expect("workspace mounted before projection");
    let model = gather(state, &surface);
    surface.project(&model, || {
        workspace_node_mut(state)
            .expect("workspace rendered by the preliminary layout")
            .base_mut()
    });
}

/// Drop the workspace, and with it every pane in it: a config reload changes what they were built
/// from (the theme, the fonts, the shortcuts), and the next frame builds them afresh.
pub(crate) fn clear_workspace(state: &mut AppState) {
    if !state.workspace_ui {
        return;
    }
    crate::chrome::seat_in_window(
        state.window_root.tree_mut(),
        &[WORKSPACE_KEY, WORKSPACE_SEAT],
        heca_grid_ui::WidgetModel::new(crate::chrome::empty_seat(WORKSPACE_SEAT)),
    );
    state.workspace_surface = Controller::default();
    state.chrome_state.workspace.clear_visible();
}

/// Described content uses the window's normal widget registry, theme and intent dispatcher.
fn registered_content(
    state: &AppState,
) -> std::rc::Rc<crate::chrome::panes::workspace::RegisteredContent> {
    let theme = crate::chrome::chrome_gui_theme(state);
    let emit = crate::chrome::ChromeIntentEmitter::new(
        &state.event_proxy,
        crate::app::interaction::InteractionSource::MouseContent,
    )
    .intent_sink();
    std::rc::Rc::new(move |description| {
        match crate::entry::widgets::realize_managed(description, &theme, &emit) {
            Ok(widget) => widget,
            Err(error) => {
                heca_grid_ui::WidgetModel::new(heca_grid_ui::widgets::Alert::new(error.to_string()))
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use heca_core::layout::{Rectangle, Size};

    #[test]
    fn a_settled_window_does_not_sample_layout_again_until_its_inputs_change() {
        let inputs = |width, places| Inputs {
            revision: 1,
            area: Rectangle::from_size(Size::new(width, 200.0)),
            places,
            picks: None,
        };
        let mut controller = Controller::default();
        assert!(controller.needs_sample(inputs(800.0, false), false));
        for _ in 0..10 {
            assert!(!controller.needs_sample(inputs(800.0, false), false));
        }
        assert!(
            controller.needs_sample(inputs(600.0, false), false),
            "resize"
        );
        assert!(
            controller.needs_sample(inputs(600.0, true), false),
            "drop targets opened"
        );
        for moving in [true, true, false] {
            assert!(
                controller.needs_sample(inputs(600.0, true), moving),
                "including the last animation position"
            );
        }
        assert!(!controller.needs_sample(inputs(600.0, true), false));
        assert!(controller.needs_sample(
            Inputs {
                revision: 2,
                ..inputs(600.0, true)
            },
            false
        ));
    }
}

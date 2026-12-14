//! **Seating the workspace in the window tree**, and handing it its model each frame.

use heca_grid_ui::Component;

use super::{WORKSPACE_KEY, WORKSPACE_SEAT, WorkspaceSeams, gather, workspace};
use crate::app_state::AppState;

/// **Tell the workspace what the columns and the floats are this frame**, seating it first if the
/// window has none. It goes at the **start** of the window root's children, so everything after it —
/// the chrome and every surface — is drawn over it and answers the pointer before it.
pub(crate) fn seat_workspace(state: &mut AppState) {
    let headers = crate::chrome::pane_header_inputs(state);
    let info_bar = headers.is_some();
    let model = gather(state, headers);
    let is_workspace =
        |c: &heca_grid_ui::WidgetModel| c.base().key.as_deref() == Some(WORKSPACE_KEY);
    let seated = state
        .window_root
        .tree()
        .base()
        .children
        .iter()
        .any(is_workspace);
    if !seated {
        let seams = WorkspaceSeams {
            column: crate::chrome::panes::column::callbacks(state),
            pane: crate::chrome::panes::pane::callbacks(state),
            header_env: info_bar.then(|| crate::chrome::HeaderEnv::of(state)),
            registered: registered_content(state),
            resize_column: {
                let emit = resize_emitter(state);
                std::rc::Rc::new(move |col_idx, delta| {
                    emit(crate::input::WmAction::ResizeColumnBy { col_idx, delta })
                })
            },
            resize_pane: {
                let emit = resize_emitter(state);
                std::rc::Rc::new(move |col_idx, pane_idx, delta| {
                    emit(crate::input::WmAction::ResizePaneHeightBy {
                        col_idx,
                        pane_idx,
                        delta,
                    })
                })
            },
        };
        crate::chrome::seat_in_window(
            state.window_root.tree_mut(),
            &[WORKSPACE_SEAT],
            heca_grid_ui::WidgetModel::new(workspace(seams)),
        );
    }
    let took = state
        .window_root
        .tree_mut()
        .base_mut()
        .children
        .iter_mut()
        .find(|c| is_workspace(c))
        .is_some_and(|ws| ws.set_props(&model));
    if !took {
        crate::chrome::warn_author(
            "[heca] the workspace did not take its model, so the panes will not update".to_string(),
        );
    }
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
}

/// Described content uses the window's normal widget registry, theme and intent dispatcher.
fn registered_content(state: &AppState) -> std::rc::Rc<super::RegisteredContent> {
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

/// What posts a resize the way every action is posted: to the event loop, as a mouse gesture on the
/// content, through the same interaction policy and follow-up a key press gets.
fn resize_emitter(state: &AppState) -> impl Fn(crate::input::WmAction) + 'static {
    let proxy = state.event_proxy.clone();
    move |action| {
        crate::chrome::ChromeIntentEmitter::new(
            &proxy,
            crate::app::interaction::InteractionSource::MouseContent,
        )
        .fire(crate::app::interaction::InteractionIntent::ActivateAction(
            action,
        ));
    }
}

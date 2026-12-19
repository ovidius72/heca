//! A pane belongs to its ID, not to the scope of a column's keyed list. Take the live
//! subtree out of the old seat before publishing a change that can remove that seat.

use super::{PaneMount, WorkspaceModel, workspace_surface::seat_key};
use crate::chrome::panes::pane::{PanePresentation, PaneShell};
use heca_core::layout::{ColumnId, PaneId};
use heca_grid_ui::{Base, WidgetModel};
use heca_reactive::{KeyedVec, Signal, SignalUpdate, signal};
use std::{cell::RefCell, collections::HashMap};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Home {
    Column(ColumnId, bool),
    Floating,
}

#[derive(Default)]
pub(super) struct Seats {
    homes: RefCell<HashMap<PaneId, Home>>,
    waiting: RefCell<HashMap<PaneId, WidgetModel>>,
}

impl Seats {
    pub(super) fn contains(&self, id: PaneId) -> bool {
        self.homes.borrow().contains_key(&id)
    }
    pub(super) fn prepare(
        &self,
        model: &WorkspaceModel,
        seams: &PaneMount,
        looks: &KeyedVec<PaneId, Signal<PanePresentation>>,
    ) -> Vec<(PaneId, Home)> {
        let mut homes = self.homes.borrow_mut();
        let mut next = HashMap::new();
        let mut moving = Vec::new();
        let mut waiting = self.waiting.borrow_mut();
        let tiled = model.columns.iter().flat_map(|col| {
            col.panes
                .iter()
                .map(move |p| (p, Home::Column(col.col_id, col.focus_pane.is_some())))
        });
        for (pane, home) in tiled.chain(model.floats.iter().map(|p| (p, Home::Floating))) {
            let id = pane.pane_id;
            next.insert(id, home);
            match homes.get(&id) {
                Some(old) => {
                    if *old != home && !waiting.contains_key(&id) {
                        moving.push((id, *old));
                    }
                    looks
                        .get_untracked(&id)
                        .expect("retained pane")
                        .set(pane.presentation());
                }
                None => {
                    looks
                        .push(id, || {
                            let look = signal(pane.presentation());
                            let content = model
                                .panes
                                .get(&id)
                                .expect("a new pane has a content factory")
                                .mount(seams);
                            let node = PaneShell {
                                model: pane,
                                cb: &seams.pane,
                                content,
                            }
                            .with_presentation(look);
                            waiting.insert(id, node.into());
                            look
                        })
                        .expect("unique pane identity");
                }
            }
        }
        *homes = next;
        moving
    }

    pub(super) fn lift(&self, moving: Vec<(PaneId, Home)>, root: &mut Base) {
        for (id, home) in moving {
            let seat = find_seat(root, id, home);
            let [pane]: [WidgetModel; 1] = std::mem::take(&mut seat.base_mut().children)
                .try_into()
                .unwrap_or_else(|_| panic!("the old seat must hold exactly pane {id}"));
            self.waiting.borrow_mut().insert(id, pane);
        }
    }

    pub(super) fn finish(
        &self,
        root: &mut Base,
        looks: &KeyedVec<PaneId, Signal<PanePresentation>>,
    ) {
        let homes = self.homes.borrow();
        for (id, pane) in self.waiting.take() {
            find_seat(root, id, homes[&id])
                .base_mut()
                .fill_content(None, pane);
        }
        looks.retain(|id| homes.contains_key(id));
    }
}

fn find_seat(root: &mut Base, id: PaneId, home: Home) -> &mut dyn heca_grid_ui::Component {
    let key = seat_key(id);
    let parent = match home {
        Home::Floating => root,
        Home::Column(id, _) => {
            let key = crate::chrome::column_key(id);
            root.children
                .iter_mut()
                .find(|c| c.base().key.as_deref() == Some(key.as_str()))
                .expect("the committed layout contains the column")
                .base_mut()
        }
    };
    parent
        .children
        .iter_mut()
        .find(|c| c.base().key.as_deref() == Some(key.as_str()))
        .map(|node| node.as_mut())
        .expect("the committed layout contains the pane seat")
}

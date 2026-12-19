use crate::chrome::{ChromeEvent, ChromeEventBus, ChromeSubscription, IntoEventNames};

/// Window events and mount-owned value effects for a native widget, view or dock.
pub struct MountCx {
    events: ChromeEventBus,
    effects: Option<heca_grid_ui::component::MountEffects>,
}

impl heca_grid_ui::runtime::MountContext for MountCx {
    fn in_mount<R>(
        &self,
        effects: heca_grid_ui::component::MountEffects,
        visit: impl FnOnce(&Self) -> R,
    ) -> R {
        visit(&Self {
            events: self.events.clone(),
            effects: Some(effects),
        })
    }

    fn publish(&self, event: crate::TreeEvent) {
        self.events.emit(ChromeEvent::Tree(event));
    }
}

impl MountCx {
    pub(crate) fn new(events: ChromeEventBus) -> Self {
        Self {
            events,
            effects: None,
        }
    }

    /// Act on the latest distinct value before the next input or paint in this window.
    /// [`Initial::Run`](crate::Initial::Run) includes the first value; `Skip` uses it only as
    /// the baseline. Only the source is tracked; reads inside `action` are not dependencies.
    /// A borrowed live view field follows replacement props. Hiding or moving the owner keeps
    /// its effect; removing it cancels pending delivery, not work the callback already started.
    /// Unlike [`Self::on`] this observes values, not named events.
    ///
    /// ```
    /// use heca::{Initial, MountCx};
    /// use heca_grid_ui::{Component, Label, builders::LiveValue, component::View};
    ///
    /// #[heca_grid_ui::view]
    /// #[derive(PartialEq)]
    /// struct Preview { file: LiveValue<String> }
    ///
    /// #[heca_grid_ui::lifecycle]
    /// impl Preview {
    ///     fn on_mount(&self, cx: &MountCx) {
    ///         cx.effect(&self.file, Initial::Run, |file| println!("Loading {file}"));
    ///     }
    /// }
    ///
    /// impl View for Preview {
    ///     fn render(&self) -> impl Component { Label::new(self.file.clone()) }
    /// }
    /// ```
    pub fn effect<T: Clone + PartialEq + 'static>(
        &self,
        source: impl heca_grid_ui::builders::IntoLive<T>,
        initial: crate::Initial,
        action: impl FnMut(T) + 'static,
    ) {
        self.effects
            .as_ref()
            .expect("effects belong to the context lent to on_mount")
            .effect(source, initial, action);
    }

    /// Listen to a name, any of an array of names, or `"*"` for all window events.
    /// Each matching emission calls `listener` once, even if a name is repeated.
    /// Return the subscription from `on_mount` and it lives until after this instance's `on_unmount`.
    ///
    /// ```
    /// use heca::{ChromeEvent, ChromeSubscription, MountCx, TreeEvent};
    /// fn listen(cx: &MountCx) -> ChromeSubscription {
    ///     cx.on("component.parent.changed", |event| {
    ///         if let ChromeEvent::Tree(TreeEvent::ParentChanged {
    ///             component, previous_parent, current_parent,
    ///         }) = event {
    ///             println!("{}: {} -> {}", component.id, previous_parent.id, current_parent.id);
    ///         }
    ///     })
    /// }
    /// ```
    #[must_use = "return the subscription from on_mount to keep it alive"]
    pub fn on<Shape>(
        &self,
        names: impl IntoEventNames<Shape>,
        listener: impl FnMut(&ChromeEvent) + 'static,
    ) -> ChromeSubscription {
        self.events.subscribe(names, listener)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WorkspaceApp;
    use heca_grid_ui::component::View;
    use heca_grid_ui::prelude::*;
    use heca_grid_ui::{
        Size, WindowContext,
        runtime::{WindowFrame, WindowTree},
    };
    use heca_reactive::{SignalUpdate, signal};
    use std::{cell::RefCell, rc::Rc};

    #[derive(PartialEq)]
    #[heca_grid_ui::view(root)]
    struct Monitor {
        seen: Rc<RefCell<Vec<ChromeEvent>>>,
    }

    #[heca_grid_ui::lifecycle]
    impl Monitor {
        fn on_mount(&self, cx: &MountCx) -> ChromeSubscription {
            let seen = self.seen.clone();
            cx.on(["session.changed", "pane.status.changed"], move |ev| {
                seen.borrow_mut().push(ev.clone());
            })
        }
    }

    impl View for Monitor {
        fn render(&self) -> impl Component {
            Label::new("Monitor")
        }
    }

    #[test]
    fn two_mounts_of_the_same_application_keep_separate_window_subscriptions() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let program = WorkspaceApp::from(Monitor::new(seen.clone()));
        let hidden = signal(false);
        let make = || {
            let bus = ChromeEventBus::default();
            WindowContext::install_mount_context(MountCx::new(bus.clone()));
            let seat = WindowContext::capture();
            let ui = WindowTree::new(
                Flex::column().hidden(hidden).child(program.window_tree()),
                Theme::default(),
            );
            (bus, seat, ui)
        };
        let (a, first, mut left) = make();
        let (b, second, mut right) = make();
        let size = Size::new(200.0, 60.0);
        first.enter();
        left.frame(size, 0.0);
        second.enter();
        right.frame(size, 0.0);
        let session = ChromeEvent::SessionChanged {
            kind: crate::SessionChange::Renamed,
            session: crate::SessionEntry::new(
                crate::SessionKey::generate(),
                "build".into(),
                None,
                crate::SessionState::Active,
            ),
        };
        let status = |id| ChromeEvent::PaneStatusChanged {
            pane: crate::PaneId(id),
            status: heca_core::runtime::ProcessStatus::Running,
        };
        a.emit(ChromeEvent::PaneActiveChanged { pane: None });
        a.emit(session.clone());
        hidden.set(true);
        first.enter();
        left.frame(size, 0.0);
        a.emit(status(2));
        a.emit(status(2));
        second.enter();
        drop(left);
        a.emit(session.clone());
        a.emit(status(3));
        b.emit(status(4));
        drop(right);
        b.emit(status(5));
        assert_eq!(&*seen.borrow(), &[session, status(2), status(2), status(4)]);
    }

    #[test]
    fn parent_changes_follow_the_instance_not_its_key_position_or_descendants() {
        let bus = ChromeEventBus::default();
        let cx = MountCx::new(bus);
        let changes = Rc::new(RefCell::new(Vec::new()));
        let seen = changes.clone();
        let _subscription = cx.on("component.parent.changed", move |event| {
            let ChromeEvent::Tree(crate::TreeEvent::ParentChanged {
                component,
                previous_parent,
                current_parent,
            }) = event
            else {
                panic!("unexpected event: {event:?}")
            };
            seen.borrow_mut().push((
                component.clone(),
                previous_parent.clone(),
                current_parent.clone(),
            ));
        });
        WindowContext::install_mount_context(cx);
        let item = Flex::column().child([Label::new("one"), Label::new("two")]);
        let id = item.base().focus_id();
        let left = Flex::column()
            .scope_key("left")
            .child(item)
            .child(Label::new("other"));
        let right = Flex::column();
        let (left_id, right_id) = (left.base().focus_id(), right.base().focus_id());
        let mut window = WindowTree::new(Flex::row().child([left, right]), Theme::default());
        let size = Size::new(320.0, 200.0);
        window.frame(size, 0.0);
        window.tree_mut().base_mut().children[0]
            .base_mut()
            .children
            .swap(0, 1);
        window.frame(size, 0.0);
        assert!(
            changes.borrow().is_empty(),
            "mount and reorder are not transfers"
        );

        let transfer = |tree: &mut Flex, from: usize, to: usize| {
            let item = tree.base_mut().children[from]
                .base_mut()
                .children
                .pop()
                .expect("list");
            tree.base_mut().children[to].base_mut().children.push(item);
        };
        transfer(window.tree_mut(), 0, 1);
        heca_grid_ui::LayoutEngine::new().compute(window.tree_mut(), size);
        transfer(window.tree_mut(), 1, 0);
        window.frame(size, 0.0);
        assert!(
            changes.borrow().is_empty(),
            "a preliminary layout is not a committed move"
        );
        transfer(window.tree_mut(), 0, 1);
        window.frame(size, 0.0);
        transfer(window.tree_mut(), 1, 0);
        window.frame(size, 0.0);
        window.frame(size, 0.0);
        let item =
            heca_grid_ui::unmount_child(window.tree_mut().base_mut().children[0].as_mut(), 1)
                .expect("mounted list");
        window.tree_mut().base_mut().children[1]
            .base_mut()
            .children
            .push(item);
        window.frame(size, 0.0);

        let changes = changes.borrow();
        assert_eq!(
            changes.len(),
            2,
            "only the two transfers, not the rows or a remount"
        );
        let (moved, from, to) = &changes[0];
        assert_eq!((moved.id, from.id, to.id), (id, left_id, right_id));
        assert_eq!(
            (
                moved.name.as_deref(),
                from.name.as_deref(),
                to.name.as_deref()
            ),
            (None, Some("left"), None)
        );
        assert_eq!(changes[1], (moved.clone(), to.clone(), from.clone()));
    }

    #[derive(PartialEq)]
    #[heca_grid_ui::view]
    struct TwoColumns {
        on_right: bool,
        seen: Rc<RefCell<Vec<ChromeEvent>>>,
    }

    #[heca_grid_ui::lifecycle]
    impl TwoColumns {
        fn on_mount(&self, cx: &MountCx) -> ChromeSubscription {
            let seen = self.seen.clone();
            cx.on("component.parent.changed", move |event| {
                seen.borrow_mut().push(event.clone())
            })
        }
    }

    impl View for TwoColumns {
        fn render(&self) -> impl Component {
            let editor = || Input::new().key("editor");
            Flex::row().child([
                Flex::column()
                    .scope_key("left")
                    .child((!self.on_right).then(editor)),
                Flex::column()
                    .scope_key("right")
                    .child(self.on_right.then(editor)),
            ])
        }
    }

    #[test]
    fn a_mounted_view_hears_its_retained_input_move_to_the_other_column() {
        WindowContext::install_mount_context(MountCx::new(ChromeEventBus::default()));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let make = |on_right| TwoColumns::new(on_right, seen.clone());
        let mut window = WindowTree::new(make(false), Theme::default());
        let size = Size::new(320.0, 200.0);
        window.frame(size, 0.0);
        let editor_id = heca_grid_ui::node_with_key(window.tree(), "editor")
            .expect("input")
            .base()
            .focus_id();
        make(true).hand_to(window.tree_mut());
        window.frame(size, 0.0);
        let seen = seen.borrow();
        let [
            ChromeEvent::Tree(crate::TreeEvent::ParentChanged {
                component,
                previous_parent,
                current_parent,
            }),
        ] = seen.as_slice()
        else {
            panic!("expected only the retained input to move, got {seen:?}")
        };
        assert_eq!(component.id, editor_id);
        assert_eq!(
            (
                component.name.as_deref(),
                previous_parent.name.as_deref(),
                current_parent.name.as_deref()
            ),
            (Some("editor"), Some("left"), Some("right"))
        );
    }
}

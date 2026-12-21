//! Identity, focus, and mount lifetime across content versions.

use super::*;

#[test]
fn reconciliation_keeps_a_combined_identity_only_for_the_same_content_version() {
    let registry = WidgetRegistry::builtins().unwrap();
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let realize = |version, explicitly_keyed| {
        let input = build::Input::new().default_value(version);
        let input = if explicitly_keyed {
            input.key("draft")
        } else {
            input
        };
        registry
            .realize(
                &Keyed::new()
                    .key("content")
                    .content_key(version)
                    .child(input),
                &theme,
                &emit,
                &mut FormBindings::default(),
            )
            .unwrap()
    };
    for explicitly_keyed in [false, true] {
        for (fresh, retained) in [("a", true), ("b", false)] {
            let mut old = realize("a", explicitly_keyed);
            let size = Size::new(300.0, 100.0);
            LayoutEngine::new().compute(old.as_mut(), size);
            let original = old.base().children[0].base().focus_id();
            let mut new = realize(fresh, explicitly_keyed);
            assert!(heca_grid_ui::reconcile::carry_keyed(old, &mut new));
            LayoutEngine::new().compute(new.as_mut(), size);
            assert_eq!(
                new.base().children[0].base().focus_id() == original,
                retained,
                "version {fresh}, explicit key {explicitly_keyed}"
            );
        }
    }
}

#[test]
fn reconciliation_keeps_a_version_installed_through_a_registry_update() {
    let registry = WidgetRegistry::builtins().unwrap();
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let size = Size::new(300.0, 100.0);
    let node = |version| {
        Keyed::new()
            .key("content")
            .content_key(version)
            .child(build::Input::new().default_value(version))
    };
    let mut old = registry
        .realize(&node("a"), &theme, &emit, &mut forms)
        .unwrap();
    LayoutEngine::new().compute(old.as_mut(), size);
    registry
        .update(old.as_mut(), &node("b"), &theme, &emit, &mut forms)
        .unwrap();
    LayoutEngine::new().compute(old.as_mut(), size);
    let current = old.base().children[0].base().focus_id();
    let mut fresh = registry
        .realize(&node("b"), &theme, &emit, &mut forms)
        .unwrap();

    assert!(heca_grid_ui::reconcile::carry_keyed(old, &mut fresh));
    LayoutEngine::new().compute(fresh.as_mut(), size);
    assert_eq!(fresh.base().children[0].base().focus_id(), current);
}

#[test]
fn an_explicitly_keyed_child_can_move_within_the_same_version() {
    let registry = WidgetRegistry::builtins().unwrap();
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let size = Size::new(300.0, 100.0);
    let tree = |on_right| {
        let content = Keyed::new()
            .content_key("document")
            .child(build::Input::new().default_value("draft").key("input"));
        let left = build::VStack::new().key("left");
        let right = build::VStack::new().key("right");
        if on_right {
            build::VStack::new().child(left).child(right.child(content))
        } else {
            build::VStack::new().child(left.child(content)).child(right)
        }
    };
    let mut old = registry
        .realize(&tree(false), &theme, &emit, &mut forms)
        .unwrap();
    LayoutEngine::new().compute(old.as_mut(), size);
    let focus_id = named(old.as_ref(), "input").unwrap().base().focus_id();
    let mut fresh = registry
        .realize(&tree(true), &theme, &emit, &mut forms)
        .unwrap();
    assert!(heca_grid_ui::reconcile::carry_keyed(old, &mut fresh));
    LayoutEngine::new().compute(fresh.as_mut(), size);
    let right = named(fresh.as_ref(), "right").unwrap();
    assert_eq!(named(right, "input").unwrap().base().focus_id(), focus_id);
}

#[test]
fn keyed_descendants_move_inside_their_own_version() {
    let registry = WidgetRegistry::builtins().unwrap();
    let emit: IntentEmitter = Rc::new(|_| {});
    let theme = Theme::default();
    let mut forms = FormBindings::default();
    let size = Size::new(300.0, 100.0);
    let node = |version, on_right| {
        let draft = build::Input::new().key("draft");
        let left = build::VStack::new().key("left");
        let right = build::VStack::new().key("right");
        let content = if on_right {
            build::VStack::new().child(left).child(right.child(draft))
        } else {
            build::VStack::new().child(left.child(draft)).child(right)
        };
        Keyed::new()
            .key("outer")
            .content_key(version)
            .child(content)
    };
    for (fresh_version, retained) in [("a", true), ("b", false)] {
        let mut old = registry
            .realize(&node("a", false), &theme, &emit, &mut forms)
            .unwrap();
        LayoutEngine::new().compute(old.as_mut(), size);
        let original = named(old.as_ref(), "draft").unwrap().base().focus_id();
        let mut fresh = registry
            .realize(&node(fresh_version, true), &theme, &emit, &mut forms)
            .unwrap();
        assert!(heca_grid_ui::reconcile::carry_keyed(old, &mut fresh));
        LayoutEngine::new().compute(fresh.as_mut(), size);
        let right = named(fresh.as_ref(), "right").unwrap();
        assert_eq!(
            named(right, "draft").unwrap().base().focus_id() == original,
            retained
        );
    }
}

#[test]
fn reconciliation_passes_a_versioned_root_to_its_new_parent_once() {
    use heca_grid_ui::builders::Parent;
    use heca_grid_ui::{Flex, Input, WidgetModel};
    let make = |on_right| {
        let draft = Input::new().key("draft");
        let left = Flex::column().key("left");
        let right = Flex::column().key("right");
        let mut root = WidgetModel::new(if on_right {
            Flex::row().child(left).child(right.child(draft))
        } else {
            Flex::row().child(left.child(draft)).child(right)
        });
        root.base_mut().built_from = Some("document".into());
        root
    };
    let mut before = make(false);
    let size = Size::new(300.0, 100.0);
    LayoutEngine::new().compute(before.as_mut(), size);
    let id = named(before.as_ref(), "draft").unwrap().base().focus_id();
    let mut after = make(true);
    assert!(heca_grid_ui::reconcile::carry_keyed(before, &mut after));
    LayoutEngine::new().compute(after.as_mut(), size);
    let right = named(after.as_ref(), "right").unwrap();
    assert_eq!(named(right, "draft").unwrap().base().focus_id(), id);
}

struct MountProbe {
    base: heca_grid_ui::Base,
    mounts: Rc<RefCell<Vec<String>>>,
    name: String,
}

#[heca_grid_ui::lifecycle]
impl MountProbe {
    fn on_mount(&self) {
        self.mounts.borrow_mut().push(self.name.clone());
    }
}

#[heca_grid_ui::widget]
impl Component for MountProbe {
    fn base(&self) -> &heca_grid_ui::Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut heca_grid_ui::Base {
        &mut self.base
    }
}

#[test]
fn reconciliation_does_not_reclaim_an_outgoing_version() {
    let mut registry = WidgetRegistry::builtins().unwrap();
    let mounts = Rc::new(RefCell::new(Vec::new()));
    registry
        .register(WidgetDefinition::new("probe", {
            let mounts = mounts.clone();
            move |node, _| {
                Ok(MountProbe {
                    base: heca_grid_ui::Base::new(),
                    mounts: mounts.clone(),
                    name: node
                        .props
                        .get("text")
                        .and_then(heca_view::PropValue::as_text)
                        .unwrap()
                        .to_owned(),
                })
            }
        }))
        .unwrap();
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let size = Size::new(300.0, 100.0);
    let node = |version| {
        Keyed::new().key("content").content_key(version).child(
            ViewNode::new("probe")
                .text(version)
                .prop("animation", "fade".into()),
        )
    };
    let mut old = registry
        .realize(&node("a"), &theme, &emit, &mut forms)
        .unwrap();
    LayoutEngine::new().compute(old.as_mut(), size);
    old.base_mut().children[0].show();
    old.tick(0.3);
    let first = old.base().children[0].base().focus_id();
    registry
        .update(old.as_mut(), &node("b"), &theme, &emit, &mut forms)
        .unwrap();
    LayoutEngine::new().compute(old.as_mut(), size);
    assert!(
        old.base()
            .children
            .iter()
            .any(|child| child.base().presence.is_leaving())
    );

    let mut fresh = registry
        .realize(&node("a"), &theme, &emit, &mut forms)
        .unwrap();
    assert!(heca_grid_ui::reconcile::carry_keyed(old, &mut fresh));
    LayoutEngine::new().compute(fresh.as_mut(), size);
    assert_ne!(fresh.base().children[0].base().focus_id(), first);
    assert_eq!(&*mounts.borrow(), &["a", "b", "a"]);
}

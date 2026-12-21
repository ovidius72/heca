use heca_grid_ui::builders::IdentityExt;
use heca_grid_ui::runtime::{WindowFrame, WindowTree};
use heca_grid_ui::{Component, Event, FrameWalk as _, Label, LayoutEngine, Size, Theme};
use heca_view::{
    Intent, ViewNode,
    build::{self, Keyed, Parent as _, Style as _},
};
use heca_view_realize::{
    FormBindings, IntentEmitter, RealizeError, WidgetDefinition, WidgetRegistry,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[path = "keyed/versioning.rs"]
mod versioning;

#[test]
fn unchanged_keys_skip_child_factories_but_live_texts_still_update() {
    let builds = Rc::new(Cell::new(0));
    let seen = builds.clone();
    let mut registry = WidgetRegistry::builtins().unwrap();
    registry
        .register(WidgetDefinition::new("counted", move |_, _| {
            seen.set(seen.get() + 1);
            Ok(Label::new("Original").key("title"))
        }))
        .unwrap();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let node = |key: &str, text: &str| {
        Keyed::new()
            .content_key(key)
            .texts([("title".into(), text.into())])
            .child(ViewNode::new("counted"))
    };
    let mut widget = registry
        .realize(&node("a", "First"), &Theme::default(), &emit, &mut forms)
        .unwrap();
    let size = Size::new(300.0, 100.0);
    LayoutEngine::new().compute(widget.as_mut(), size);
    let identity = widget.base().children[0].base().visible;
    assert_eq!(builds.get(), 1);
    registry
        .update(
            widget.as_mut(),
            &node("a", "Second"),
            &Theme::default(),
            &emit,
            &mut forms,
        )
        .unwrap();
    LayoutEngine::new().compute(widget.as_mut(), size);
    assert_eq!(builds.get(), 1);
    assert_eq!(widget.base().children[0].base().visible, identity);
    assert_eq!(
        widget.base().children[0].text_summary().as_deref(),
        Some("Second")
    );
    // An equal description does not rewrite words even when native content changed them.
    assert!(heca_grid_ui::hint::set_text_by_key(
        widget.as_ref(),
        "title",
        "Native update"
    ));
    registry
        .update(
            widget.as_mut(),
            &node("a", "Second"),
            &Theme::default(),
            &emit,
            &mut forms,
        )
        .unwrap();
    assert_eq!(
        widget.base().children[0].text_summary().as_deref(),
        Some("Native update")
    );
    registry
        .update(
            widget.as_mut(),
            &node("b", "Third"),
            &Theme::default(),
            &emit,
            &mut forms,
        )
        .unwrap();
    LayoutEngine::new().compute(widget.as_mut(), size);
    assert_eq!(builds.get(), 2);
    assert_ne!(widget.base().children[0].base().visible, identity);
    assert_eq!(
        widget.base().children[0].text_summary().as_deref(),
        Some("Third")
    );
}

#[test]
fn an_implicit_content_version_ignores_the_wrappers_tooltip_slot() {
    let builds = Rc::new(Cell::new(0));
    let mut registry = WidgetRegistry::builtins().unwrap();
    registry
        .register(WidgetDefinition::new("counted", {
            let builds = builds.clone();
            move |_, _| {
                builds.set(builds.get() + 1);
                Ok(Label::new("Content"))
            }
        }))
        .unwrap();
    let node = Keyed::new().child(ViewNode::new("counted")).child(
        ViewNode::new(heca_view::WidgetId::Label)
            .text("Tip")
            .prop("slot", "tooltip".into()),
    );
    let emit: IntentEmitter = Rc::new(|_| {});
    let theme = Theme::default();
    let mut forms = FormBindings::default();
    let mut widget = registry.realize(&node, &theme, &emit, &mut forms).unwrap();
    LayoutEngine::new().compute(widget.as_mut(), Size::new(300.0, 100.0));
    registry
        .update(widget.as_mut(), &node, &theme, &emit, &mut forms)
        .unwrap();
    assert_eq!(builds.get(), 1);
}

fn named<'a>(root: &'a dyn Component, key: &str) -> Option<&'a dyn Component> {
    if root.base().key.as_deref() == Some(key) {
        return Some(root);
    }
    root.base()
        .children
        .iter()
        .find_map(|child| named(child.as_ref(), key))
}

#[test]
fn a_stable_content_version_keeps_the_focused_draft_and_pick_intent() {
    let registry = WidgetRegistry::builtins().unwrap();
    let intents = Rc::new(RefCell::new(Vec::new()));
    let emit: IntentEmitter = {
        let intents = intents.clone();
        Rc::new(move |intent| intents.borrow_mut().push(intent))
    };
    let mut forms = FormBindings::default();
    let expected = Intent::new("pick.document").arg("id", 42_i64.into());
    let node = |text| {
        Keyed::new()
            .content_key("document")
            .texts([("heading".into(), text)])
            .child(
                build::KeyHintGroup::new().open("document.pick").child(
                    build::VStack::new()
                        .child(build::Label::new("Original heading").key("heading"))
                        .child(build::Input::new().name("draft").key("draft"))
                        .child(
                            build::Label::new("Select document")
                                .key("pick")
                                .on_hint(expected.clone()),
                        ),
                ),
            )
    };
    let theme = Theme::default();
    let mut widget = registry
        .realize(&node("First".into()), &theme, &emit, &mut forms)
        .unwrap();
    let layout =
        |widget: &mut dyn Component| LayoutEngine::new().compute(widget, Size::new(390.0, 170.0));
    layout(widget.as_mut());
    let draft = named(widget.as_ref(), "draft").unwrap();
    let focus_id = draft.base().focus_id();
    draft.base().focus(true);
    heca_grid_ui::dispatch(widget.as_mut(), &Event::TextInput("unsaved".into()));

    registry
        .update(
            widget.as_mut(),
            &node("Second".into()),
            &theme,
            &emit,
            &mut forms,
        )
        .unwrap();
    layout(widget.as_mut());
    let draft = named(widget.as_ref(), "draft").unwrap();
    assert_eq!(draft.base().focus_id(), focus_id);
    assert!(draft.base().is_focused());
    assert_eq!(forms.collect().get("draft"), Some(&"unsaved".into()));
    assert_eq!(
        named(widget.as_ref(), "heading")
            .unwrap()
            .text_summary()
            .as_deref(),
        Some("Second")
    );

    assert!(heca_grid_ui::fire_action(widget.as_ref(), "document.pick"));
    widget.tick(0.0);
    layout(widget.as_mut());
    let letter = heca_reactive::SignalGet::get_untracked(
        &named(widget.as_ref(), "pick").unwrap().base().hint_label,
    )
    .unwrap();
    heca_grid_ui::dispatch(widget.as_mut(), &Event::TextInput(letter));
    assert_eq!(&*intents.borrow(), &[expected]);
}

#[test]
fn a_failed_replacement_preserves_the_visible_version_and_its_form_readers() {
    let mut registry = WidgetRegistry::builtins().unwrap();
    registry
        .register(WidgetDefinition::new(
            "broken",
            |node, _| -> Result<Label, _> {
                Err(RealizeError::invalid_property(
                    node.kind.clone(),
                    "value",
                    "factory refused",
                ))
            },
        ))
        .unwrap();
    let mut forms = FormBindings::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let theme = Theme::default();
    let original = Keyed::new().content_key("original").child(
        build::Input::new()
            .name("draft")
            .key("draft")
            .default_value("original"),
    );
    let mut widget = registry
        .realize(&original, &theme, &emit, &mut forms)
        .unwrap();
    LayoutEngine::new().compute(widget.as_mut(), Size::new(390.0, 170.0));
    let id = named(widget.as_ref(), "draft").unwrap().base().focus_id();
    let replacement = Keyed::new()
        .content_key("replacement")
        .child(
            build::Input::new()
                .name("draft")
                .default_value("replacement"),
        )
        .child(ViewNode::new("broken"));
    let error = registry
        .update(widget.as_mut(), &replacement, &theme, &emit, &mut forms)
        .unwrap_err();
    assert_eq!(error.path, [1]);
    assert_eq!(forms.collect().get("draft"), Some(&"original".into()));
    assert_eq!(
        named(widget.as_ref(), "draft").unwrap().base().focus_id(),
        id
    );
    registry
        .update(widget.as_mut(), &original, &theme, &emit, &mut forms)
        .unwrap();
    assert_eq!(
        named(widget.as_ref(), "draft").unwrap().base().focus_id(),
        id
    );
}

#[test]
fn replacement_words_change_only_the_incoming_animation() {
    let registry = WidgetRegistry::builtins().unwrap();
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let node = |version: &str, text: &str| {
        Keyed::new()
            .content_key(version)
            .texts([("word".into(), text.into())])
            .child(
                build::Label::new("Label")
                    .key("word")
                    .animation(heca_view::ViewAnimation::Fade),
            )
    };
    let mut widget = registry
        .realize(&node("a", "Outgoing"), &theme, &emit, &mut forms)
        .unwrap();
    let size = Size::new(300.0, 100.0);
    LayoutEngine::new().compute(widget.as_mut(), size);
    widget.base_mut().children[0].show();
    widget.tick(0.3);

    registry
        .update(
            widget.as_mut(),
            &node("b", "Incoming"),
            &theme,
            &emit,
            &mut forms,
        )
        .unwrap();
    LayoutEngine::new().compute(widget.as_mut(), size);
    let leaving = |child: &heca_grid_ui::WidgetModel| {
        child
            .presence()
            .is_some_and(heca_grid_ui::animation::Presence::is_leaving)
    };
    let children = &widget.base().children;
    let old = children.iter().find(|child| leaving(child)).unwrap();
    let new = children.iter().find(|child| !leaving(child)).unwrap();
    assert_eq!(old.text_summary().as_deref(), Some("Outgoing"));
    assert_eq!(new.text_summary().as_deref(), Some("Incoming"));
}

#[test]
fn text_updates_still_target_a_current_child_playing_its_own_exit() {
    let registry = WidgetRegistry::builtins().unwrap();
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let node = |text: &str| {
        Keyed::new()
            .content_key("a")
            .texts([("word".into(), text.into())])
            .child(
                build::Label::new("Label")
                    .key("word")
                    .animation(heca_view::ViewAnimation::Fade),
            )
    };
    let mut widget = registry
        .realize(&node("Before"), &theme, &emit, &mut forms)
        .unwrap();
    let size = Size::new(300.0, 100.0);
    LayoutEngine::new().compute(widget.as_mut(), size);
    widget.base_mut().children[0].show();
    widget.tick(0.3);
    widget.base_mut().children[0].close();
    assert!(widget.base().children[0].base().presence.is_leaving());

    registry
        .update(widget.as_mut(), &node("Updated"), &theme, &emit, &mut forms)
        .unwrap();
    assert_eq!(
        widget.base().children[0].text_summary().as_deref(),
        Some("Updated")
    );
}

#[test]
fn a_text_update_walks_current_children_of_nested_ranges() {
    let registry = WidgetRegistry::builtins().unwrap();
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let size = Size::new(300.0, 100.0);
    let inner = |version, text| {
        Keyed::new().key("inner").content_key(version).child(
            build::Label::new(text)
                .key("word")
                .animation(heca_view::ViewAnimation::Fade),
        )
    };
    let outer = |text| {
        Keyed::new()
            .content_key("outer")
            .texts([("word".into(), text)])
            .child(inner("a", "Unpatched"))
    };
    let mut widget = registry
        .realize(&outer("Outgoing".into()), &theme, &emit, &mut forms)
        .unwrap();
    LayoutEngine::new().compute(widget.as_mut(), size);
    assert_eq!(
        named(widget.as_ref(), "word")
            .unwrap()
            .text_summary()
            .as_deref(),
        Some("Outgoing")
    );
    heca_grid_ui::node_with_key_mut(widget.as_mut(), "word")
        .unwrap()
        .show();
    widget.tick(0.3);

    let target = heca_grid_ui::node_with_key_mut(widget.as_mut(), "inner").unwrap();
    registry
        .update(target, &inner("b", "Incoming"), &theme, &emit, &mut forms)
        .unwrap();
    registry
        .update(
            widget.as_mut(),
            &outer("Updated".into()),
            &theme,
            &emit,
            &mut forms,
        )
        .unwrap();
    LayoutEngine::new().compute(widget.as_mut(), size);
    let nested = named(widget.as_ref(), "inner").unwrap();
    let leaving = |child: &heca_grid_ui::WidgetModel| child.base().presence.is_leaving();
    let outgoing = nested
        .base()
        .children
        .iter()
        .find(|child| leaving(child))
        .unwrap();
    let incoming = nested
        .base()
        .children
        .iter()
        .find(|child| !leaving(child))
        .unwrap();
    assert_eq!(outgoing.text_summary().as_deref(), Some("Outgoing"));
    assert_eq!(incoming.text_summary().as_deref(), Some("Updated"));
}

#[test]
fn a_text_update_missed_while_hidden_can_be_retried_after_showing() {
    let registry = WidgetRegistry::builtins().unwrap();
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let node = |text| {
        Keyed::new()
            .content_key("a")
            .texts([("word".into(), text)])
            .child(build::Label::new("Before").key("word").hidden(true))
    };
    let mut widget = registry
        .realize(&node("Before".into()), &theme, &emit, &mut forms)
        .unwrap();
    let size = Size::new(300.0, 100.0);
    LayoutEngine::new().compute(widget.as_mut(), size);
    let update = node("After".into());
    registry
        .update(widget.as_mut(), &update, &theme, &emit, &mut forms)
        .unwrap();
    heca_grid_ui::node_with_key_mut(widget.as_mut(), "word")
        .unwrap()
        .base_mut()
        .set_hidden(false);
    registry
        .update(widget.as_mut(), &update, &theme, &emit, &mut forms)
        .unwrap();
    LayoutEngine::new().compute(widget.as_mut(), size);
    assert_eq!(
        named(widget.as_ref(), "word")
            .unwrap()
            .text_summary()
            .as_deref(),
        Some("After")
    );
}

#[test]
fn a_standalone_layout_attaches_the_live_range_to_its_requester() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let registry = WidgetRegistry::builtins().unwrap();
    let theme = Theme::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let mut forms = FormBindings::default();
    let node = |version| {
        Keyed::new()
            .content_key(version)
            .child(build::Label::new(version))
    };
    let mut widget = registry
        .realize(&node("a"), &theme, &emit, &mut forms)
        .unwrap();
    let requests = Arc::new(AtomicUsize::new(0));
    let seen = requests.clone();
    heca_grid_ui::component::install_frame_request(move || {
        seen.fetch_add(1, Ordering::Relaxed);
    });
    LayoutEngine::new().compute(widget.as_mut(), Size::new(300.0, 100.0));
    heca_grid_ui::frame_served();
    requests.store(0, Ordering::Relaxed);
    registry
        .update(widget.as_mut(), &node("b"), &theme, &emit, &mut forms)
        .unwrap();
    assert_eq!(requests.load(Ordering::Relaxed), 1);
}

#[test]
fn a_new_content_version_wakes_an_idle_window_and_can_clear_its_content() {
    assert_content_updates_wake_an_idle_window(false);
}

#[test]
fn a_content_version_wakes_a_window_after_its_requester_is_replaced() {
    assert_content_updates_wake_an_idle_window(true);
}

fn assert_content_updates_wake_an_idle_window(replace_requester: bool) {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let requests = Arc::new(AtomicUsize::new(0));
    let registry = WidgetRegistry::builtins().unwrap();
    let mut forms = FormBindings::default();
    let emit: IntentEmitter = Rc::new(|_| {});
    let theme = Theme::default();
    let size = Size::new(300.0, 100.0);
    let label = |text| {
        Keyed::new()
            .content_key("a")
            .texts([("word".into(), text)])
            .child(build::Label::new("First").key("word"))
    };
    let first = label("First".into());
    let mut window = WindowTree::new(
        registry.realize(&first, &theme, &emit, &mut forms).unwrap(),
        theme.clone(),
    );
    if replace_requester {
        heca_grid_ui::component::install_frame_request(|| {});
    }
    window.frame(size, 0.0);
    let seen = requests.clone();
    heca_grid_ui::component::install_frame_request(move || {
        seen.fetch_add(1, Ordering::Relaxed);
    });
    // The first update must wake the idle window without a priming frame.
    heca_grid_ui::frame_served();
    requests.store(0, Ordering::Relaxed);

    window
        .interact(|widget| registry.update(widget.as_mut(), &first, &theme, &emit, &mut forms))
        .unwrap();
    assert_eq!(requests.load(Ordering::Relaxed), 0);

    window
        .interact(|widget| {
            registry.update(
                widget.as_mut(),
                &label("Revised".into()),
                &theme,
                &emit,
                &mut forms,
            )
        })
        .unwrap();
    assert_eq!(requests.load(Ordering::Relaxed), 1);
    let scene = window.frame(size, 0.0);
    assert!(scene.iter().any(
        |entry| matches!(entry, heca_grid_ui::DrawCommand::Text(text) if text.text == "Revised")
    ));
    heca_grid_ui::frame_served();
    requests.store(0, Ordering::Relaxed);

    let empty = Keyed::new().content_key("empty");
    window
        .interact(|widget| registry.update(widget.as_mut(), &empty, &theme, &emit, &mut forms))
        .unwrap();
    assert_eq!(requests.load(Ordering::Relaxed), 1);
    let scene = window.frame(size, 0.0);
    assert!(
        !scene
            .iter()
            .any(|entry| matches!(entry, heca_grid_ui::DrawCommand::Text(_)))
    );
}

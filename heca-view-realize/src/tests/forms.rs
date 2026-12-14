//! Containers, change bindings and form fields.

use heca_view::WidgetId;

use super::*;

/// A newly-mapped container attaches its realized children. `Surface` injects no title, so
/// its child count is exactly the content (unlike `Card`/`DockFrame`, whose `new(title)` adds
/// a title child first).
#[test]
fn container_kind_attaches_children() {
    let node = ViewNode::new(WidgetId::Surface)
        .child(ViewNode::new(WidgetId::Label).text("a"))
        .child(ViewNode::new(WidgetId::Label).text("b"));
    let realized = realize(
        &node,
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    assert_eq!(
        realized.base().children.len(),
        2,
        "surface holds its two content children"
    );

    // `Card` prepends a title child, so title + 2 content = 3.
    let card = realize(
        &ViewNode::new(WidgetId::Card)
            .text("Title")
            .child(ViewNode::new(WidgetId::Label).text("a")),
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    assert_eq!(card.base().children.len(), 2, "card = title + 1 content");
}

/// A `"change"` binding (value widgets) fires the intent but is NOT what a pick does (a value
/// change isn't a gesture a letter can stand for); a `"press"` binding (Item) is.
#[test]
fn change_binding_declares_no_hint_but_press_does() {
    let input = realize(
        &ViewNode::new(WidgetId::Input).on("change", Intent::new("q_changed")),
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    // Lettered because it holds the keyboard — a pick gives it the keyboard — but the change
    // binding is not what a pick does.
    assert_eq!(
        hints(input.as_ref()).len(),
        1,
        "a field holds the keyboard, so it is lettered"
    );
    assert_eq!(
        heca_grid_ui::hint_intent(input.as_ref(), &[]),
        None,
        "a change binding is not what a pick does"
    );

    let item = realize(
        &ViewNode::new(WidgetId::Row)
            .child(ViewNode::new(WidgetId::Label).text("Row"))
            .on_press(Intent::new("row_activated")),
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    assert_eq!(
        hints(item.as_ref()),
        vec![Vec::<usize>::new()],
        "an actionable Item is"
    );
}

/// A value widget with a `"name"` prop is bound into the form; `collect()` reads its current
/// value under that name. An unnamed value widget is not collected.
#[test]
fn named_value_widgets_are_collected() {
    let mut forms = FormBindings::default();
    let node = ViewNode::new(WidgetId::VStack)
        .child(
            ViewNode::new(WidgetId::Input)
                .text("hello")
                .prop("name", PropValue::Text("q".into())),
        )
        .child(
            ViewNode::new(WidgetId::Checkbox)
                .prop("value", PropValue::Bool(true))
                .prop("name", PropValue::Text("agree".into())),
        )
        // Unnamed → not collected.
        .child(ViewNode::new(WidgetId::Input).text("ignored"));
    let _ = realize(&node, &Theme::default(), &noop_emitter(), &mut forms)
        .expect("valid described test widget");

    let data = forms.collect();
    assert_eq!(data.len(), 2, "only the two named widgets are collected");
    assert_eq!(data.get("q").and_then(PropValue::as_text), Some("hello"));
    assert_eq!(data.get("agree").and_then(PropValue::as_bool), Some(true));
}

/// A named `Select` is a form field: `collect()` returns the **value** of the chosen option.
#[test]
fn named_select_is_collected_as_its_chosen_value() {
    let option = |value: &str, label: &str| {
        ViewNode::new(WidgetId::Choice)
            .prop("value", PropValue::Text(value.into()))
            .text(label)
    };
    let mut forms = FormBindings::default();
    let node = ViewNode::new(WidgetId::Select)
        .prop("name", PropValue::Text("priority".into()))
        .prop("value", PropValue::Text("high".into()))
        .child(option("low", "Low"))
        .child(option("medium", "Medium"))
        .child(option("high", "High"));
    let _ = realize(&node, &Theme::default(), &noop_emitter(), &mut forms)
        .expect("valid described test widget");

    assert_eq!(
        forms.collect().get("priority").and_then(PropValue::as_text),
        Some("high"),
        "the chosen option's value, not its index",
    );
}

/// A rich modal body with one of every value-widget kind marshals each named field into
/// `collect()` under its own name — the end-to-end shape `ModalResult::Action.data` returns.
#[test]
fn rich_modal_body_marshals_every_named_field() {
    let mut forms = FormBindings::default();
    let node = ViewNode::new(WidgetId::VStack)
        .child(
            ViewNode::new(WidgetId::Input)
                .text("nginx")
                .prop("name", PropValue::Text("host".into())),
        )
        .child(
            ViewNode::new(WidgetId::Toggle)
                .prop("value", PropValue::Bool(true))
                .prop("name", PropValue::Text("tls".into())),
        )
        .child(
            ViewNode::new(WidgetId::Checkbox)
                .prop("value", PropValue::Bool(false))
                .prop("name", PropValue::Text("force".into())),
        )
        .child(
            ViewNode::new(WidgetId::Select)
                .prop("name", PropValue::Text("region".into()))
                .prop("value", PropValue::Text("us".into()))
                .child(
                    ViewNode::new(WidgetId::Choice)
                        .prop("value", PropValue::Text("eu".into()))
                        .text("Europe"),
                )
                .child(
                    ViewNode::new(WidgetId::Choice)
                        .prop("value", PropValue::Text("us".into()))
                        .text("US"),
                ),
        );
    let _ = realize(&node, &Theme::default(), &noop_emitter(), &mut forms)
        .expect("valid described test widget");

    let data = forms.collect();
    assert_eq!(data.len(), 4, "every named field is collected");
    assert_eq!(data.get("host").and_then(PropValue::as_text), Some("nginx"));
    assert_eq!(data.get("tls").and_then(PropValue::as_bool), Some(true));
    assert_eq!(data.get("force").and_then(PropValue::as_bool), Some(false));
    assert_eq!(data.get("region").and_then(PropValue::as_text), Some("us"));
}

/// A named text `Input` exposes its **live value signal** for reactive validation (used to
/// disable a submit button while empty). Only text inputs register; other kinds / unnamed
/// inputs do not.
#[test]
fn named_input_exposes_what_it_holds_to_follow() {
    let mut forms = FormBindings::default();
    let node = ViewNode::new(WidgetId::Input)
        .text("term")
        .prop("name", PropValue::Text("name".into()));
    let _ = realize(&node, &Theme::default(), &noop_emitter(), &mut forms)
        .expect("valid described test widget");

    let text = forms
        .text("name")
        .expect("a named input says what it holds");
    assert_eq!(text.get_untracked(), "term", "its first value");
    assert_eq!(
        forms.collect().get("name").and_then(PropValue::as_text),
        Some("term"),
        "the same value the form collects",
    );
    assert!(forms.text("missing").is_none());
}

/// **A described control's value, as React has it.** Under `value` it is the plugin's: a flip only
/// sends `change` with the new value, and the control — and the form — stay where the plugin put
/// them until it describes them again. Under `default_value` it is where the control starts: a flip
/// moves it, and the form reads what the user left.
#[test]
fn a_described_value_is_the_plugins_and_a_default_is_where_the_control_starts() {
    use heca_grid_ui::{Event, WidgetIntent};
    for (kind, key, controlled) in [
        (WidgetId::Toggle, "value", true),
        (WidgetId::Checkbox, "value", true),
        (WidgetId::Toggle, "default_value", false),
        (WidgetId::Checkbox, "default_value", false),
    ] {
        let (emit, fired) = recording_emitter();
        let mut forms = FormBindings::default();
        let node = ViewNode::new(kind)
            .prop(key, PropValue::Bool(true))
            .prop("name", PropValue::Text("field".into()))
            .on("change", Intent::new("changed"));
        let mut control =
            realize(&node, &Theme::default(), &emit, &mut forms).expect("valid described widget");
        assert_eq!(
            forms.collect().get("field").and_then(PropValue::as_bool),
            Some(true),
            "{key}: it starts where the plugin put it"
        );
        heca_grid_ui::FocusManager::new().advance(control.as_mut(), true);
        heca_grid_ui::dispatch(control.as_mut(), &Event::Widget(WidgetIntent::Activate));
        assert_eq!(
            forms.collect().get("field").and_then(PropValue::as_bool),
            Some(controlled),
            "{key}: the plugin's value stays until it describes it again; a default one moves"
        );
        let sent = fired.borrow();
        assert_eq!(sent.len(), 1, "{key}: the plugin hears it once");
        assert_eq!(
            sent[0].args.get("value").and_then(PropValue::as_bool),
            Some(false),
            "{key}: with the new value"
        );
    }
}

/// **A described tag says what its `label` says** — the words of its first segment.
#[test]
fn a_described_tag_shows_its_label() {
    let node = ViewNode::new(WidgetId::Tag).prop("label", PropValue::Text("main".into()));
    let tag = realize(
        &node,
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid described widget");
    assert_eq!(tag.text_summary().as_deref(), Some("main"));
}

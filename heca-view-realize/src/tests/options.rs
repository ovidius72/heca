//! Options: choice, select and tabs.

use heca_view::WidgetId;

use super::*;

// ── Options (Choice / Select / Tabs) ──

/// An option node: a `value` plus composed content.
fn option_node(value: &str, label: &str) -> ViewNode {
    ViewNode::new(WidgetId::Choice)
        .prop("value", PropValue::Text(value.into()))
        .child(ViewNode::new(WidgetId::Icon).prop("icon", PropValue::Glyph("circle".into())))
        .child(ViewNode::new(WidgetId::Label).text(label))
}

/// A `Select`'s options are its **children** — not a list of strings in a prop — so each one
/// composes its own content (here an icon + a label), exactly like a native `Choice`.
#[test]
fn select_node_realizes_its_choice_children_as_options() {
    let node = ViewNode::new(WidgetId::Select)
        .prop("value", PropValue::Text("high".into()))
        .child(option_node("low", "LOW"))
        .child(option_node("high", "HIGH"));

    let select = realize(
        &node,
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    let options = &heca_grid_ui::area(select.as_ref(), "list")
        .expect("the select's list")
        .base()
        .children;
    assert_eq!(options.len(), 2, "one option per Choice child");
    assert_eq!(
        options[1].base().children.len(),
        2,
        "the option composes its own content: icon + label",
    );
    assert_eq!(
        options[1].text_summary().as_deref(),
        Some("HIGH"),
        "the option is named by the content it composes",
    );
}

/// **The point of the whole model.** The value is the chosen option's `value`, never its position —
/// a position is meaningless to a plugin and breaks the moment the options are reordered — so the
/// author's intent fires with `{"value": "high"}`.
#[test]
fn the_change_intent_carries_the_chosen_options_value_not_its_index() {
    use heca_core::layout::{Point, Size};
    use heca_grid_ui::{Event, LayoutEngine};
    use std::cell::RefCell;

    let fired: Rc<RefCell<Vec<Intent>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = fired.clone();
    let emit: IntentEmitter = Rc::new(move |i| sink.borrow_mut().push(i));

    let node = ViewNode::new(WidgetId::Select)
        .on("change", Intent::new("set_level"))
        .child(option_node("low", "LOW"))
        .child(option_node("high", "HIGH"));
    let mut select = realize(
        &node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    LayoutEngine::new().compute(select.as_mut(), Size::new(400.0, 300.0));

    // Open the dropdown, then click the second option where it actually is (its real bounds).
    let trigger = select.base().bounds;
    heca_grid_ui::dispatch(
        select.as_mut(),
        &Event::pointer_pressed(
            Point::new(trigger.loc.x + 5.0, trigger.loc.y + 5.0),
            heca_grid_ui::PointerButton::Left,
        ),
    );
    let high = heca_grid_ui::area(select.as_ref(), "list")
        .expect("the select's list")
        .base()
        .children[1]
        .base()
        .bounds;
    heca_grid_ui::dispatch(
        select.as_mut(),
        &Event::pointer_pressed(
            Point::new(high.loc.x + 5.0, high.loc.y + high.size.h / 2.0),
            heca_grid_ui::PointerButton::Left,
        ),
    );

    let fired = fired.borrow();
    let [intent] = fired.as_slice() else {
        panic!("expected exactly one intent, got {fired:?}");
    };
    assert_eq!(intent.action, "set_level");
    assert_eq!(
        intent.args.get("value"),
        Some(&PropValue::Text("high".into())),
        "the chosen option's value, not an opaque index",
    );
}

/// The same model, and the same value mapping, drives a `Tabs` node — one option primitive, two
/// consumers.
#[test]
fn tabs_node_realizes_choice_children_and_reports_the_chosen_value() {
    use heca_core::layout::Size;
    use heca_grid_ui::{Event, LayoutEngine, WidgetIntent};
    use std::cell::RefCell;

    let fired: Rc<RefCell<Vec<Intent>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = fired.clone();
    let emit: IntentEmitter = Rc::new(move |i| sink.borrow_mut().push(i));

    let node = ViewNode::new(WidgetId::Tabs)
        .on("change", Intent::new("show_tab"))
        .child(option_node("files", "FILES"))
        .child(option_node("issues", "ISSUES"));
    let mut tabs = realize(
        &node,
        &Theme::default(),
        &emit,
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    LayoutEngine::new().compute(tabs.as_mut(), Size::new(400.0, 100.0));
    assert_eq!(tabs.base().children.len(), 2, "one tab per Choice child");

    // A described tree is driven by the keyboard exactly like a hand-built one: an intent goes
    // to the focus owner, so the tab strip has to be holding the keyboard to answer one.
    heca_reactive::SignalUpdate::set(&tabs.base_mut().focused, true);
    heca_grid_ui::dispatch(tabs.as_mut(), &Event::Widget(WidgetIntent::ItemNext));
    let fired = fired.borrow();
    let [intent] = fired.as_slice() else {
        panic!("expected exactly one intent, got {fired:?}");
    };
    assert_eq!(intent.action, "show_tab");
    assert_eq!(
        intent.args.get("value"),
        Some(&PropValue::Text("issues".into()))
    );
}

/// A **childless** `Choice` falls back to the scalar sugar — `text` → one `Label` child, the very
/// child the composed form would build. Same precedence rule as `Button`: children win.
#[test]
fn childless_choice_node_desugars_its_text_to_a_label_child() {
    let node = ViewNode::new(WidgetId::Choice)
        .prop("value", PropValue::Text("high".into()))
        .text("HIGH");
    let choice = realize(
        &node,
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid described test widget");
    assert_eq!(
        choice.base().children.len(),
        1,
        "text desugars to a Label child"
    );
    assert_eq!(choice.text_summary().as_deref(), Some("HIGH"));
}

/// Invalid option content is diagnosed without losing the valid options around it.
#[test]
fn a_non_choice_child_of_a_select_is_reported() {
    let node = ViewNode::new(WidgetId::Select)
        .child(option_node("low", "LOW"))
        .child(ViewNode::new(WidgetId::Button).text("I am not an option"))
        .child(option_node("high", "HIGH"));
    let select = realize(
        &node,
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("valid options survive malformed content");
    let options = &heca_grid_ui::area(select.as_ref(), "list")
        .expect("the select's list")
        .base()
        .children;
    assert_eq!(options.len(), 2);
    assert_eq!(options[0].text_summary().as_deref(), Some("LOW"));
    assert_eq!(options[1].text_summary().as_deref(), Some("HIGH"));
}

/// A described select, realized and laid out, with its list opened and row `at` clicked where it
/// actually is.
fn pick_row(select: &mut heca_grid_ui::WidgetModel, at: usize) {
    use heca_core::layout::{Point, Size};
    use heca_grid_ui::{Event, LayoutEngine, PointerButton};
    let room = Size::new(400.0, 300.0);
    LayoutEngine::new().compute(select.as_mut(), room);
    let trigger = select.base().bounds;
    heca_grid_ui::dispatch(
        select.as_mut(),
        &Event::pointer_pressed(
            Point::new(trigger.loc.x + 5.0, trigger.loc.y + 5.0),
            PointerButton::Left,
        ),
    );
    LayoutEngine::new().compute(select.as_mut(), room);
    let row = heca_grid_ui::area(select.as_ref(), "list")
        .expect("the select's list")
        .base()
        .children[at]
        .base()
        .bounds;
    heca_grid_ui::dispatch(
        select.as_mut(),
        &Event::pointer_pressed(
            Point::new(row.loc.x + 5.0, row.loc.y + row.size.h / 2.0),
            PointerButton::Left,
        ),
    );
}

/// **A value keeps the type the plugin wrote** — options valued with numbers send a number with
/// `change`, and a form field submits the same number: one mapping, so the two never disagree.
#[test]
fn a_numeric_option_value_reaches_the_intent_and_the_form_as_a_number() {
    let (emit, fired) = recording_emitter();
    let mut forms = FormBindings::default();
    let numbered = |value: i64, label: &str| {
        ViewNode::new(WidgetId::Choice)
            .prop("value", PropValue::Int(value))
            .text(label)
    };
    let node = ViewNode::new(WidgetId::Select)
        .prop("name", PropValue::Text("level".into()))
        .on("change", Intent::new("set_level"))
        .child(numbered(1, "ONE"))
        .child(numbered(2, "TWO"));
    let mut select =
        realize(&node, &Theme::default(), &emit, &mut forms).expect("valid described test widget");
    pick_row(&mut select, 1);

    assert_eq!(
        fired
            .borrow()
            .last()
            .and_then(|i| i.args.get("value").cloned()),
        Some(PropValue::Int(2)),
        "the intent carries the number",
    );
    assert_eq!(
        forms.collect().get("level"),
        Some(&PropValue::Int(2)),
        "the form submits the same number",
    );
}

/// **A named select the plugin only starts follows the user** — the form submits the option the
/// user picked, not the one it started on; and with no start at all, the first option.
#[test]
fn a_named_select_submits_the_users_pick_or_else_its_first_option() {
    let option = |value: &str| {
        ViewNode::new(WidgetId::Choice)
            .prop("value", PropValue::Text(value.into()))
            .text(value)
    };
    let named = || {
        ViewNode::new(WidgetId::Select)
            .prop("name", PropValue::Text("scope".into()))
            .child(option("pane"))
            .child(option("column"))
    };

    let mut forms = FormBindings::default();
    let mut select = realize(&named(), &Theme::default(), &noop_emitter(), &mut forms)
        .expect("valid described test widget");
    heca_grid_ui::LayoutEngine::new()
        .compute(select.as_mut(), heca_core::layout::Size::new(400.0, 300.0));
    assert_eq!(
        forms.collect().get("scope").and_then(PropValue::as_text),
        Some("pane"),
        "no start: the first option",
    );

    let mut forms = FormBindings::default();
    let started = named().prop("default_value", PropValue::Text("pane".into()));
    let mut select = realize(&started, &Theme::default(), &noop_emitter(), &mut forms)
        .expect("valid described test widget");
    pick_row(&mut select, 1);
    assert_eq!(
        forms.collect().get("scope").and_then(PropValue::as_text),
        Some("column"),
        "the user's pick",
    );
}

/// **A form submits what the user sees** — a plugin's value naming no option shows the first
/// option, so the form submits the first option's value, not the stray text.
#[test]
fn a_described_value_naming_no_option_submits_the_first_option() {
    let mut forms = FormBindings::default();
    let node = ViewNode::new(WidgetId::Select)
        .prop("name", PropValue::Text("scope".into()))
        .prop("value", PropValue::Text("gone".into()))
        .child(ViewNode::new(WidgetId::Choice).prop("value", PropValue::Text("pane".into())))
        .child(ViewNode::new(WidgetId::Choice).prop("value", PropValue::Text("column".into())));
    let _ = realize(&node, &Theme::default(), &noop_emitter(), &mut forms)
        .expect("valid described test widget");
    assert_eq!(
        forms.collect().get("scope").and_then(PropValue::as_text),
        Some("pane")
    );
}

#[test]
fn a_described_select_can_start_open_and_dismiss_via_its_own_control() {
    use heca_view::build::{self, Parent as _};
    let node = build::Select::new()
        .default_open(true)
        .child(build::Choice::new().value("first"));
    let mut widget = realize(
        &node,
        &Theme::default(),
        &noop_emitter(),
        &mut FormBindings::default(),
    )
    .expect("described select");
    heca_grid_ui::LayoutEngine::new()
        .compute(widget.as_mut(), heca_core::layout::Size::new(300.0, 170.0));
    assert!(widget.overlay_active());
    widget.base().focus(true);
    assert_eq!(
        heca_grid_ui::dispatch(
            widget.as_mut(),
            &heca_grid_ui::Event::Widget(heca_grid_ui::WidgetIntent::Dismiss)
        ),
        heca_grid_ui::Handled::Yes
    );
    assert!(!widget.overlay_active());
}

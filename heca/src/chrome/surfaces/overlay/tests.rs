use heca_grid_ui::Component;
use heca_grid_ui::FrameWalk as _;
use heca_view::{PropValue, WidgetId};

use super::modal_root::build_modal_root;
use super::spec::{ModalAction, ModalSpec, OverlayId};
use crate::app::interaction::{InteractionIntent, InteractionSource};
use crate::chrome::{ChromeIntentEmitter, FormBindings};
use crate::input::WmAction;

fn noop_emit() -> ChromeIntentEmitter {
    ChromeIntentEmitter::of(InteractionSource::MouseContent, |_, _| {})
}

#[test]
fn message_spec_wraps_body_in_a_label() {
    let spec = ModalSpec::message("Delete pane?", "This cannot be undone.");
    assert_eq!(spec.body.kind, WidgetId::Label);
    assert_eq!(
        spec.body.props.get("text").and_then(PropValue::as_text),
        Some("This cannot be undone."),
    );
    assert!(spec.dismissible && !spec.danger && spec.actions.is_empty());
}

#[test]
fn session_confirmation_starts_on_cancel_and_requires_navigation_to_proceed() {
    use heca_grid_ui::{
        Event, Flex, Length, WidgetIntent,
        builders::{LayoutExt, Parent},
    };
    for owner in ["terminate_session", "delete_session"] {
        let words = heca_config::settings::SessionText::default();
        let confirm = crate::actions::ConfirmSpec::for_session(owner, &words).unwrap();
        let spec = crate::handlers::confirmation_modal_spec(
            owner.into(),
            confirm.message.replace("{name}", "Project A"),
            &confirm,
        );
        let id = OverlayId(crate::chrome::LayerRegistry::default().reserve_id());
        let emit = ChromeIntentEmitter::of(InteractionSource::MouseContent, move |_, _| {});
        // The answer each button sends by name; built alone, the dialog sits in no layer, so it
        // reaches the host's sink.
        let fired: std::rc::Rc<std::cell::RefCell<Vec<String>>> = Default::default();
        let seen = fired.clone();
        heca_grid_ui::intent::install_intent_sink(move |intent| {
            if intent.action == "submit_overlay"
                && let Some(PropValue::Text(answer)) = intent.args.get("action")
            {
                seen.borrow_mut().push(answer.clone());
            }
        });
        let theme = heca_grid_ui::Theme::default();
        let root = build_modal_root(
            &spec,
            id,
            &theme,
            &emit,
            &crate::chrome::ActionShortcuts::default(),
            &mut FormBindings::default(),
        )
        .unwrap();
        let mut root = Flex::column()
            .width(Length::FULL)
            .height(Length::FULL)
            .child(root);
        root.tick(1.0);
        crate::chrome::paint_chrome_root(&mut root, 640.0, 480.0, &theme);
        heca_grid_ui::dispatch(&mut root, &Event::Widget(WidgetIntent::Activate));
        assert_eq!(
            fired.borrow().first().map(String::as_str),
            Some("cancel"),
            "Enter must select Cancel before any destructive action"
        );
        heca_grid_ui::dispatch(&mut root, &Event::Widget(WidgetIntent::ItemNext));
        heca_grid_ui::dispatch(&mut root, &Event::Widget(WidgetIntent::Activate));
        assert_eq!(
            *fired.borrow(),
            ["cancel", "confirm"],
            "each activation emits exactly one response"
        );
    }
}

#[test]
fn session_unavailable_dialog_swallows_dismiss_and_keeps_all_choices() {
    use heca_grid_ui::{Event, Handled, Point, WidgetIntent};
    let words = heca_config::settings::SessionText::default();
    let theme = heca_grid_ui::Theme::default();
    use crate::handlers::SessionChoice;
    for reason in [
        SessionChoice::Detached,
        SessionChoice::Terminated,
        SessionChoice::Deleted,
        SessionChoice::ServerLost,
    ] {
        let spec = crate::handlers::session_choice_spec(
            &words,
            reason,
            "Choose session",
            "Create session",
        );
        let choices = spec.actions.len();
        let mut root = build_modal_root(
            &spec,
            OverlayId(crate::chrome::LayerRegistry::default().reserve_id()),
            &theme,
            &noop_emit(),
            &crate::chrome::ActionShortcuts::default(),
            &mut FormBindings::default(),
        )
        .unwrap();
        assert_eq!(
            heca_grid_ui::dispatch(root.as_mut(), &Event::Widget(WidgetIntent::Dismiss)),
            Handled::Yes
        );
        assert!(
            root.overlay_active() && root.focusable(),
            "the dialog must remain open for input"
        );
        assert!(
            root.overlay_occludes(Point::new(0.0, 0.0)),
            "the dialog must still block content"
        );
        assert_eq!(heca_grid_ui::collect_hints(root.as_ref()).len(), choices);
    }
}

#[test]
fn a_long_confirmation_message_wraps_and_preserves_the_complete_warning() {
    use heca_grid_ui::{
        DrawCommand, Flex, Length,
        builders::{LayoutExt, Parent},
    };
    let message = "Trust /opt/example/projects/really-long-worktree/target/p102/harness-icons-preview/.heca/config.toml? It can bind keys to commands, so only trust a project you know.";
    let theme = heca_grid_ui::Theme::default();
    for width in [360.0, 640.0, 2000.0] {
        let spec = ModalSpec::message("Trust project settings", message)
            .action(ModalAction::new("cancel", "Cancel"))
            .action(ModalAction::new("trust", "Trust"));
        let root = build_modal_root(
            &spec,
            OverlayId(crate::chrome::LayerRegistry::default().reserve_id()),
            &theme,
            &noop_emit(),
            &crate::chrome::ActionShortcuts::default(),
            &mut FormBindings::default(),
        )
        .expect("valid modal fixture");
        let mut root = Flex::column()
            .width(Length::FULL)
            .height(Length::FULL)
            .child(root);
        // Advance the normal arrival before inspecting what the dialog actually paints.
        root.tick(1.0);
        let scene = crate::chrome::paint_chrome_root(&mut root, width, 480.0, &theme);
        let dialog = &root.base().children[0];
        let overlay = &dialog.base().children[0];
        let panel = &overlay.base().children[0];
        let layout = heca_grid_ui::area(dialog.as_ref(), "dialog-layout").expect("dialog layout");
        for child in &layout.base().children {
            let bounds = child.base().bounds;
            assert!(
                bounds.loc.y + bounds.size.h
                    <= panel.base().bounds.loc.y + panel.base().bounds.size.h + 1.0,
                "dialog child escapes panel at {width}px: panel {:?}; child {:?}",
                panel.base().bounds,
                bounds
            );
        }
        assert!(
            panel.base().bounds.size.w
                <= f64::from(theme.font_size() * theme.colors.dialog.max_width_em) + 1.0
        );
        let body = heca_grid_ui::area(dialog.as_ref(), "dialog-body")
            .expect("dialog body")
            .base()
            .bounds;
        let lines: Vec<_> = scene
            .iter()
            .filter_map(|cmd| match cmd {
                DrawCommand::Text(text)
                    if text.rect.loc.y >= body.loc.y
                        && text.rect.loc.y < body.loc.y + body.size.h =>
                {
                    Some(text)
                }
                _ => None,
            })
            .collect();
        assert!(
            lines.len() > 1,
            "a long warning was still one truncated line at {width}px; body {body:?}; lines {lines:?}"
        );
        let compact = |text: &str| {
            text.chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
        };
        let painted = lines
            .iter()
            .map(|line| compact(&line.text))
            .collect::<String>();
        assert_eq!(painted, compact(message), "part of the warning was lost");
        for line in lines {
            // Taffy rounds the label box; painted line metrics retain fractional pixels.
            assert!(line.rect.loc.y + line.rect.size.h <= body.loc.y + body.size.h + 1.0);
            assert!(line.rect.loc.x >= body.loc.x);
            assert!(line.rect.loc.x + line.rect.size.w <= body.loc.x + body.size.w + 0.01);
        }
    }
}

/// Every modal action button declares what a `prefix+/` pick does to it, and it is the same
/// `submit_overlay` its click sends, by name — so the picker reaches a dialog's buttons with nothing
/// registered anywhere. Which dialog it answers comes from the layer that sends it (the resolver
/// reads the source), tested on the layer registry.
#[test]
fn each_action_button_declares_the_submit_its_click_would_fire() {
    let spec = ModalSpec::message("Delete pane?", "Gone forever.")
        .action(ModalAction::new("cancel", "Cancel"))
        .action(ModalAction::new("confirm", "Delete").danger(true))
        .dismissible(false);
    let id = OverlayId(crate::chrome::LayerRegistry::default().reserve_id());
    let shortcuts = crate::chrome::ActionShortcuts::default();
    let emit: ChromeIntentEmitter =
        ChromeIntentEmitter::of(InteractionSource::MouseContent, move |_, _| {});
    // Built alone, the dialog sits in no layer, so what its buttons send reaches the host's sink.
    let fired: std::rc::Rc<std::cell::RefCell<Vec<crate::chrome::Intent>>> = Default::default();
    let seen = fired.clone();
    heca_grid_ui::intent::install_intent_sink(move |intent| seen.borrow_mut().push(intent));
    let mut root = build_modal_root(
        &spec,
        id,
        &heca_grid_ui::Theme::default(),
        &emit,
        &shortcuts,
        &mut FormBindings::default(),
    )
    .expect("valid modal fixture");
    // Letters are collected from the laid-out tree, as in a window.
    heca_grid_ui::LayoutEngine::new().compute(root.as_mut(), heca_grid_ui::Size::new(800.0, 600.0));

    let targets = heca_grid_ui::collect_hints(root.as_ref());
    assert_eq!(targets.len(), 2, "two actions → two pick targets");
    for (offset, action_id) in [(0, "cancel"), (1, "confirm")] {
        assert!(heca_grid_ui::fire_hint(root.as_mut(), &targets[offset].0));
        let intent = fired.borrow().last().cloned().unwrap();
        assert_eq!(intent.action, "submit_overlay", "target {offset}");
        assert_eq!(
            intent.args.get("action"),
            Some(&PropValue::Text(action_id.into())),
            "target {offset} should submit '{action_id}', got {intent:?}",
        );
    }

    let layout = heca_grid_ui::area(root.as_ref(), "dialog-layout").expect("dialog layout");
    assert_eq!(layout.base().children.len(), 3, "title + body + action row");
    assert!(heca_grid_ui::area(root.as_ref(), "dialog-title").is_some());
    assert!(heca_grid_ui::area(root.as_ref(), "dialog-body").is_some());
    let actions = heca_grid_ui::area(root.as_ref(), "dialog-actions").expect("dialog actions");
    assert_eq!(actions.base().children.len(), 2, "two buttons");
}

/// **A modal's action button is one pick target, not two**.
///
/// `on_hint` is on `HintExt`, so the `Button` already answers for itself — wrapping it in
/// a `KeyHint` used to add a second pick target on top of the button's own actionability, the
/// same bug the exposé's pane card had once. This pins `build_modal_root` to the
/// fix: one action button, one target — and that the target IS the button, not a wrapper
/// standing in front of it.
///
/// The count alone can't catch a reintroduced wrapper: `collect_hints`'s own "one letter per
/// thing, not per layer" rule already collapses a `KeyHint` with no box of its own and the single
/// actionable child it holds into one target (`heca-grid-ui/src/hint/collect.rs`), so a
/// wrapped button and a bare one both report exactly one. What differs is *which node* survives
/// — the wrapper's declaration outranks the button's mere actionability, so a reintroduced
/// `KeyHint` would make the surviving target the wrapper, not the button.
#[test]
fn a_modal_button_is_one_pick_target_not_two() {
    let spec = ModalSpec::message("Delete pane?", "Gone forever.")
        .action(ModalAction::new("confirm", "Delete").danger(true))
        .dismissible(false);
    let id = OverlayId(crate::chrome::LayerRegistry::default().reserve_id());
    let shortcuts = crate::chrome::ActionShortcuts::default();
    let emit = noop_emit();
    let mut root = build_modal_root(
        &spec,
        id,
        &heca_grid_ui::Theme::default(),
        &emit,
        &shortcuts,
        &mut FormBindings::default(),
    )
    .expect("valid modal fixture");
    // Letters are collected from the laid-out tree, as in a window.
    heca_grid_ui::LayoutEngine::new().compute(root.as_mut(), heca_grid_ui::Size::new(800.0, 600.0));

    let targets = heca_grid_ui::collect_hints(root.as_ref());
    assert_eq!(
        targets.len(),
        1,
        "one action button must be exactly one pick target, not the button plus its wrapper",
    );

    let mut node: &dyn Component = root.as_ref();
    for &step in &targets[0].0 {
        node = node.base().children[step].as_ref();
    }
    assert!(
        !node.base().is_contents(),
        "the pick target must be the button itself, not a KeyHint with no box wrapped around \
         it",
    );
}

/// **An overlay's close gesture closes that overlay** — the one door every dismiss hook and every
/// finished menu goes through, so it is the id it was asked for and nothing else.
#[test]
fn the_close_gesture_targets_its_own_overlay() {
    let mut registry = crate::chrome::LayerRegistry::default();
    let id = OverlayId(registry.reserve_id());
    let other = OverlayId(registry.reserve_id());
    let fired: std::rc::Rc<std::cell::RefCell<Vec<InteractionIntent>>> = Default::default();
    let emit = {
        let fired = fired.clone();
        ChromeIntentEmitter::of(InteractionSource::MouseContent, move |_, intent| {
            fired.borrow_mut().push(intent)
        })
    };

    id.closer(&emit)();
    other.submitter("confirm", &emit)();

    let fired = fired.borrow();
    assert!(
        matches!(
            &fired[0],
            InteractionIntent::ActivateAction(WmAction::CloseOverlay { overlay }) if *overlay == Some(id)
        ),
        "closes this overlay, got {:?}",
        fired[0],
    );
    assert!(
        matches!(
            &fired[1],
            InteractionIntent::ActivateAction(WmAction::SubmitOverlay { overlay, action })
                if *overlay == Some(other) && action == "confirm"
        ),
        "answers the other one with its action, got {:?}",
        fired[1],
    );
}

/// **A required field's button follows the field** — off while it is blank (spaces too), on as
/// soon as something is typed, with nothing rebuilt.
#[test]
fn a_required_fields_button_is_off_while_the_field_is_blank() {
    use heca_reactive::SignalGet;
    // Every widget that reads "OK" — the button, and what it holds.
    fn disabled_flags(c: &dyn Component, words: &str, out: &mut Vec<heca_reactive::Signal<bool>>) {
        if c.text_summary().as_deref() == Some(words) {
            out.push(c.base().disabled);
        }
        for child in &c.base().children {
            disabled_flags(child.as_ref(), words, out);
        }
    }
    let spec = ModalSpec {
        title: "Rename".into(),
        body: heca_view::build::Input::new()
            .default_value("logs")
            .name("name")
            .into(),
        actions: vec![ModalAction::new("ok", "OK").disabled_when_empty("name")],
        danger: false,
        dismissible: true,
    };
    let mut forms = FormBindings::default();
    let root = build_modal_root(
        &spec,
        OverlayId(crate::chrome::LayerRegistry::default().reserve_id()),
        &heca_grid_ui::Theme::default(),
        &noop_emit(),
        &crate::chrome::ActionShortcuts::default(),
        &mut forms,
    )
    .unwrap();
    let field = forms.text("name").expect("the field is bound");
    // The dialog builds its parts on its first layout, as on screen.
    let theme = heca_grid_ui::Theme::default();
    let mut root = {
        use heca_grid_ui::builders::{LayoutExt, Parent};
        heca_grid_ui::Flex::column()
            .width(heca_grid_ui::Length::FULL)
            .height(heca_grid_ui::Length::FULL)
            .child(root)
    };
    root.tick(1.0);
    crate::chrome::paint_chrome_root(&mut root, 640.0, 480.0, &theme);
    let mut flags = Vec::new();
    disabled_flags(&root, "OK", &mut flags);
    assert!(!flags.is_empty(), "the OK button is in the dialog");
    let off = || flags.iter().any(|flag| flag.get_untracked());
    assert!(!off(), "a filled field leaves OK on");
    // The user clicks into the field — the keyboard goes to it, as on screen.
    fn holding<'a>(c: &'a dyn Component, text: &str) -> Option<&'a dyn Component> {
        let own = c.focusable() && c.text_summary().as_deref() == Some(text);
        own.then_some(c).or_else(|| {
            c.base()
                .children
                .iter()
                .find_map(|child| holding(child.as_ref(), text))
        })
    }
    holding(&root, "logs")
        .expect("the field")
        .base()
        .focus(false);
    // It empties the field and types blanks.
    let key = |key| heca_grid_ui::Event::Key { key, pressed: true };
    for _ in 0.."logs".len() {
        heca_grid_ui::dispatch(&mut root, &key(heca_grid_ui::GridKey::Backspace));
    }
    heca_grid_ui::dispatch(&mut root, &heca_grid_ui::Event::TextInput("   ".into()));
    assert_eq!(field.get_untracked(), "   ", "the keys reached the field");
    assert!(off(), "a blank one turns it off");
    heca_grid_ui::dispatch(&mut root, &heca_grid_ui::Event::TextInput("notes".into()));
    assert!(!off(), "typing turns it back on");
}

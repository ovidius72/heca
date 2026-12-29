use super::*;
use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};

/// **The stack enables the countdown bar for a spec that carries a lifetime** — the host sets
/// `ToastSpec::countdown(..)` and the stack turns the widget's `progress` prop on, so a timed toast
/// draws a bar without the app wiring it per card.
#[test]
fn a_spec_with_a_lifetime_draws_a_countdown_bar() {
    use heca_grid_ui::{DrawCommand, ToastSpec, ToastStack};
    use std::time::Duration;
    let hovered = signal(false);
    let items = signal(vec![
        ToastSpec::new(1, "Configuration reloaded").countdown(Duration::from_secs(4)),
    ]);
    let mut stack = ToastStack::new(items).hovered(hovered);
    settled_stack(&mut stack, Size::new(800.0, 600.0));
    let scene = common::paint(stack.cards()[0].as_ref(), &heca_grid_ui::Theme::default());
    let bar = scene
        .iter()
        .any(|c| matches!(c, DrawCommand::Rect(r) if (r.rect.size.h - 3.0).abs() < 0.6));
    assert!(
        bar,
        "a spec with a lifetime draws a countdown bar in the stack"
    );
}

#[test]
fn toast_stack_is_overlay_active_only_when_it_has_toasts() {
    use heca_grid_ui::{ToastSpec, ToastStack};

    let items = signal(Vec::<ToastSpec>::new());
    let mut stack = ToastStack::new(items).area(ToastStack::CARDS);
    let viewport = Size::new(800.0, 600.0);
    heca_grid_ui::testing::frame(&mut stack, viewport);
    assert!(!stack.overlay_active(), "empty stack doesn't grab input");
    assert_eq!(stack.hit_bounds(), None);

    items.set(vec![ToastSpec::new(1, "Saved"), ToastSpec::new(2, "Done")]);
    heca_grid_ui::testing::frame(&mut stack, viewport);
    // On arrival the card can still be translated away from its final layout box.
    let destination = common::centre(stack.cards()[0].base().bounds);
    assert_eq!(
        heca_grid_ui::overlay_occluded_at(&stack, destination),
        heca_grid_ui::hit_test(&stack, destination).is_some(),
        "the host and pointer must agree while the card is sliding in"
    );
    settled_stack(&mut stack, viewport);
    assert!(
        stack.overlay_active(),
        "a non-empty stack is overlay-active"
    );
    let [first, second] = stack.cards() else {
        panic!("the stack must expose the two cards");
    };
    let (a, b) = (first.base().bounds, second.base().bounds);
    assert_eq!(stack.hit_bounds(), Some(a.union(b)));
    assert!(stack.overlay_occludes(common::centre(a)));
    assert!(stack.overlay_occludes(common::centre(b)));
    let gap = Point::new(common::centre(a).x, (a.loc.y + a.size.h + b.loc.y) / 2.0);
    assert!(!stack.overlay_occludes(gap));
    assert!(!heca_grid_ui::overlay_occluded_at(&stack, gap));
    assert!(heca_grid_ui::hit_test(&stack, gap).is_none());
    assert!(heca_grid_ui::hit_test(&stack, common::centre(a)).is_some());
    assert_eq!(
        heca_grid_ui::dispatch(
            &mut stack,
            &Event::pointer_pressed(gap, PointerButton::Left)
        ),
        Handled::No
    );
}

#[test]
fn toast_stack_dismiss_reports_the_clicked_id() {
    use heca_grid_ui::{ToastPosition, ToastSpec, ToastStack};
    use std::cell::Cell;
    use std::rc::Rc;

    let dismissed = Rc::new(Cell::new(0u64));
    let d = dismissed.clone();
    let items = signal(vec![ToastSpec::new(7, "Connection lost").body("Retrying")]);
    let mut stack = ToastStack::new(items)
        .position(ToastPosition::TopLeft)
        .on_dismiss(move |id| d.set(id));
    settled_stack(&mut stack, Size::new(800.0, 600.0));

    // The × is the card's last child. Ask the ENGINE where it landed rather than guessing a
    // gutter: the card composes its content, so only the layout pass knows.
    let card = stack.cards()[0].base();
    let x_bounds = card.children[2].base().bounds;
    let at = Point::new(
        x_bounds.loc.x + x_bounds.size.w / 2.0,
        x_bounds.loc.y + x_bounds.size.h / 2.0,
    );
    let _ = heca_grid_ui::dispatch(&mut stack, &Event::pointer_pressed(at, PointerButton::Left));
    let hit = heca_grid_ui::dispatch(
        &mut stack,
        &Event::pointer_released(at, PointerButton::Left),
    );
    assert!(
        matches!(hit, Handled::Yes),
        "a click on a toast's × is consumed"
    );
    assert_eq!(
        dismissed.get(),
        7,
        "the dismissed toast's id is reported to the host"
    );
}

#[test]
fn toast_stack_passes_through_clicks_that_miss_every_toast() {
    use heca_grid_ui::{ToastPosition, ToastSpec, ToastStack};

    let items = signal(vec![ToastSpec::new(1, "Hi")]);
    let mut stack = ToastStack::new(items).position(ToastPosition::TopLeft);
    settled_stack(&mut stack, Size::new(800.0, 600.0));
    // Far from the top-left toast → not consumed, so the UI behind still gets it.
    let hit = heca_grid_ui::dispatch(
        &mut stack,
        &Event::pointer_pressed(Point::new(700.0, 500.0), PointerButton::Left),
    );
    assert!(
        matches!(hit, Handled::No),
        "clicks that miss every toast pass through"
    );
}

/// **A stacked card's action is reachable by keyboard** — the whole reason the cards had to be in
/// the tree. The picker walks the laid-out tree, so a card kept in a private list beside it could
/// never be lettered, and a notification's action was a mouse-only gesture.
#[test]
fn a_stacked_cards_action_is_a_pick_target() {
    use heca_grid_ui::{ToastPosition, ToastSpec, ToastStack};

    let items = signal(vec![
        ToastSpec::new(1, "Build failed").action("retry", "Retry"),
    ]);
    let mut stack = ToastStack::new(items).position(ToastPosition::TopRight);
    settled_stack(&mut stack, Size::new(800.0, 600.0));

    let targets = heca_grid_ui::hint::collect_hints(&stack);
    assert!(
        !targets.is_empty(),
        "nothing inside a stacked card can be picked — the cards are not in the tree",
    );
    // The action and the × are both real controls, so both are offered a letter, and both are
    // inside the card rather than at the stack's own origin.
    let card = stack.cards()[0].base().bounds;
    assert!(
        targets.iter().all(|(_, r)| card.contains(r.loc)),
        "a pick target landed outside the card that holds it: {targets:?}",
    );
}

/// **Hover reaches inside a stacked card**, and stops there. The framework marks hover along the
/// hit-test target's ancestor chain; while the cards were hand-routed nothing was ever marked, so
/// a stacked card's action and × stayed dark under the pointer (reported twice).
#[test]
fn hovering_a_stacked_cards_action_lights_it_and_claims_the_move() {
    use heca_grid_ui::{ToastPosition, ToastSpec, ToastStack};

    let items = signal(vec![
        ToastSpec::new(1, "Build failed").action("retry", "Retry"),
    ]);
    let mut stack = ToastStack::new(items).position(ToastPosition::TopLeft);
    settled_stack(&mut stack, Size::new(800.0, 600.0));

    // The action lives in the card's text column, in the action row under the body.
    let action = stack.cards()[0].base().children[1].base().children[2]
        .base()
        .children[0]
        .base()
        .bounds;
    assert!(action.size.w > 0.0, "the action was never laid out");
    let at = Point::new(
        action.loc.x + action.size.w / 2.0,
        action.loc.y + action.size.h / 2.0,
    );

    let hit = heca_grid_ui::dispatch(&mut stack, &Event::pointer_moved(at));
    assert!(
        matches!(hit, Handled::Yes),
        "a move over a card is claimed, or the page behind lights up under a toast",
    );
    let action_widget = &stack.cards()[0].base().children[1].base().children[2]
        .base()
        .children[0];
    assert!(
        action_widget.base().hovered(),
        "the action under the pointer is not lit"
    );

    // …and a move that misses every card is not claimed, so the page keeps hovering normally.
    let miss = heca_grid_ui::dispatch(&mut stack, &Event::pointer_moved(Point::new(700.0, 560.0)));
    assert!(
        matches!(miss, Handled::No),
        "a move between the cards must fall through"
    );
}

#[test]
fn a_replaced_stack_releases_the_old_hold_and_follows_the_new_cards() {
    use heca_grid_ui::{ToastSpec, ToastStack};

    let previous = signal(false);
    let current = signal(false);
    let items = signal(vec![ToastSpec::new(1, "Saved")]);
    let stack = |held| ToastStack::new(items).hovered(held);
    let enter = |stack: &mut ToastStack| {
        settled_stack(stack, Size::new(800.0, 600.0));
        let on = common::centre(stack.cards()[0].base().bounds);
        heca_grid_ui::dispatch(stack, &Event::pointer_moved(on));
        stack.tick(heca_grid_ui::testing::FRAME_SECONDS);
    };
    let mut kept = stack(previous);
    enter(&mut kept);
    assert!(previous.get_untracked());
    stack(current).hand_to(&mut kept);
    enter(&mut kept);
    assert!(!previous.get_untracked());
    assert!(current.get_untracked());
}

/// **A held countdown resumes once the pointer leaves the card.** The move that leaves a card for
/// the content below is delivered to that content, never to the stack, so `on_event` never sees the
/// pointer go — the stack must clear the hover from the framework's own state in its `tick`.
/// Without that, the stack stayed hovered for good and the countdown never resumed (and the toast
/// never expired).
#[test]
fn a_held_countdown_resumes_when_the_pointer_leaves_the_card() {
    use heca_grid_ui::{ToastSpec, ToastStack};
    use std::time::Duration;

    let hovered = signal(false);
    let items = signal(vec![
        ToastSpec::new(1, "Saved").countdown(Duration::from_secs(4)),
    ]);
    let mut stack = ToastStack::new(items).hovered(hovered);
    settled_stack(&mut stack, Size::new(800.0, 600.0));
    let card = stack.cards()[0].base().bounds;

    // Pointer onto the card → the stack reports it is held.
    let on = common::centre(card);
    heca_grid_ui::dispatch(&mut stack, &Event::pointer_moved(on));
    stack.tick(heca_grid_ui::testing::FRAME_SECONDS);
    assert!(
        hovered.get_untracked(),
        "a pointer resting on a card holds the stack"
    );

    // Pointer leaves downward for the content below. Even when the stack never hears the move, the
    // framework has cleared the card's hover, and the tick publishes it.
    heca_grid_ui::dispatch(
        &mut stack,
        &Event::pointer_moved(Point::new(on.x, card.loc.y + card.size.h + 300.0)),
    );
    stack.tick(heca_grid_ui::testing::FRAME_SECONDS);
    assert!(
        !hovered.get_untracked(),
        "leaving the card clears the hold so the countdown resumes"
    );
    heca_grid_ui::dispatch(&mut stack, &Event::pointer_moved(on));
    stack.tick(heca_grid_ui::testing::FRAME_SECONDS);
    assert!(hovered.get_untracked());
    drop(stack);
    assert!(
        !hovered.get_untracked(),
        "unmount releases a held countdown"
    );
}

/// **A widget that changes the shape of its own tree asks the host to lay it out again.**
///
/// A repaint cannot fix a structural change: the siblings are still laid out around the shape the
/// tree used to have. The stack drops a card only once its exit has played — several frames after
/// the click — and nothing re-laid-out at that moment, so the cards below kept their old positions
/// until an unrelated click happened to trigger a pass.
#[test]
fn a_dismissed_card_asks_for_the_relayout_that_moves_the_others_up() {
    use heca_grid_ui::{ToastSpec, ToastStack};

    let items = signal(vec![
        ToastSpec::new(1, "one"),
        ToastSpec::new(2, "two"),
        ToastSpec::new(3, "three"),
    ]);
    let mut stack = ToastStack::new(items);
    settled_stack(&mut stack, Size::new(800.0, 600.0));
    // Clear whatever the arrivals asked for; we are testing the dismissal.
    let _ = heca_grid_ui::take_needs_layout(&stack);
    assert!(
        !heca_grid_ui::take_needs_layout(&stack),
        "a settled stack keeps asking for layout"
    );

    // Drop the MIDDLE one — the case where the others must move.
    items.set(vec![ToastSpec::new(1, "one"), ToastSpec::new(3, "three")]);
    stack.tick(0.0);
    assert_eq!(stack.cards().len(), 3, "it should still be leaving");
    assert!(
        !heca_grid_ui::take_needs_layout(&stack),
        "nothing structural has happened yet — the card is still on screen, playing its exit",
    );

    // Play the exit out. The frame the card actually leaves the tree is the frame that must ask.
    heca_grid_ui::testing::settle(|| stack.tick(heca_grid_ui::testing::FRAME_SECONDS));
    assert_eq!(stack.cards().len(), 2, "the card should be gone");
    assert!(
        heca_grid_ui::take_needs_layout(&stack),
        "the card left the tree and nobody asked for a layout — the cards below it stay put",
    );
    assert!(
        !heca_grid_ui::take_needs_layout(&stack),
        "the flag is cleared as it is read"
    );
}

/// **A card offers as many actions as its spec lists, and says WHICH was pressed.** One action was
/// a widget limitation written into the data: a notification that can be retried *and* inspected
/// needs two, and "which card" alone cannot say what to do.
#[test]
fn a_spec_with_two_actions_renders_two_and_reports_the_pressed_key() {
    use heca_grid_ui::{ButtonVariant, ToastAction, ToastPosition, ToastSpec, ToastStack};
    use std::cell::RefCell;
    use std::rc::Rc;

    let pressed: Rc<RefCell<Vec<(u64, String)>>> = Rc::new(RefCell::new(Vec::new()));
    let p = pressed.clone();
    let items = signal(vec![
        ToastSpec::new(9, "Build failed")
            .action("rebuild", "Retry")
            .action_with(ToastAction::new("open_log", "View log").variant(ButtonVariant::Ghost)),
    ]);
    let mut stack = ToastStack::new(items)
        .position(ToastPosition::TopLeft)
        .on_action(move |id, key| p.borrow_mut().push((id, key.to_string())));
    settled_stack(&mut stack, Size::new(800.0, 600.0));

    // The action row is the third child of the card's text column.
    let row = &stack.cards()[0].base().children[1].base().children[2];
    assert_eq!(
        row.base().children.len(),
        2,
        "two actions in the spec, two controls on the card"
    );

    // Press the SECOND one — the point is that the key distinguishes them.
    let b = row.base().children[1].base().bounds;
    let at = Point::new(b.loc.x + b.size.w / 2.0, b.loc.y + b.size.h / 2.0);
    let _ = heca_grid_ui::dispatch(&mut stack, &Event::pointer_pressed(at, PointerButton::Left));
    let _ = heca_grid_ui::dispatch(
        &mut stack,
        &Event::pointer_released(at, PointerButton::Left),
    );
    assert_eq!(
        pressed.borrow().as_slice(),
        &[(9, "open_log".to_string())],
        "the pressed action's own key comes back, not just the card id",
    );
}

/// **No actions means no action row at all** — an unfilled slot leaves the layout rather than
/// sitting empty, so a bare notification costs neither space nor a gap.
#[test]
fn a_spec_with_no_actions_renders_no_action_row() {
    use heca_grid_ui::{ToastPosition, ToastSpec, ToastStack};

    let items = signal(vec![ToastSpec::new(1, "Saved")]);
    let mut stack = ToastStack::new(items).position(ToastPosition::TopLeft);
    settled_stack(&mut stack, Size::new(800.0, 600.0));

    let row = &stack.cards()[0].base().children[1].base().children[2];
    assert!(
        row.base().children.is_empty(),
        "an empty action slot built controls"
    );
    assert_eq!(
        row.base().bounds.size.h,
        0.0,
        "an empty action row still takes {}px",
        row.base().bounds.size.h
    );
}

/// **A card the host drops leaves, and is gone once its exit has played** — not the frame its id
/// disappears, which would cut a notification off mid-gesture.
#[test]
fn a_dropped_card_plays_its_exit_before_it_goes() {
    use heca_grid_ui::{ToastSpec, ToastStack};

    let items = signal(vec![ToastSpec::new(1, "Saved"), ToastSpec::new(2, "Done")]);
    let mut stack = ToastStack::new(items);
    settled_stack(&mut stack, Size::new(800.0, 600.0));
    assert_eq!(stack.cards().len(), 2);

    items.set(vec![ToastSpec::new(2, "Done")]);
    stack.tick(0.0);
    assert_eq!(
        stack.cards().len(),
        2,
        "the dropped card went the frame its id did — its exit had nothing to play over",
    );
    heca_grid_ui::testing::settle(|| stack.tick(heca_grid_ui::testing::FRAME_SECONDS));
    assert_eq!(
        stack.cards().len(),
        1,
        "…and once it has played, it is gone"
    );
}

/// **A card arrives and leaves on its own** — the library's verbs, not a mechanism of its own, and
/// a closed one takes no space rather than leaving a hole.
#[test]
fn a_toast_opens_hides_and_takes_no_space_while_closed() {
    use heca_grid_ui::{Component, Flex, LayoutExt, Length, Parent, Toast};

    let mut page = Flex::column()
        .width(Length::Px(400.0))
        .child(Toast::info("Saved").default_open(false))
        .child(Toast::info("Also saved"));
    LayoutEngine::new().compute(&mut page, Size::new(400.0, 300.0));
    let closed = page.base().children[0].base().bounds.size.h;
    assert_eq!(closed, 0.0, "a closed card still occupies {closed}px");

    // Opening puts it back in the flow; hiding takes it out again.
    page.base_mut().children[0].show();
    LayoutEngine::new().compute(&mut page, Size::new(400.0, 300.0));
    assert!(
        page.base().children[0].base().bounds.size.h > 0.0,
        "open, it is laid out"
    );

    // Hiding starts the exit. **It stays laid out while it plays** — that is what the gesture has
    // to play over — and takes no space only once it has finished (the card's default is a slide).
    page.base_mut().children[0].close();
    LayoutEngine::new().compute(&mut page, Size::new(400.0, 300.0));
    assert!(
        page.base().children[0].base().bounds.size.h > 0.0,
        "a leaving card is still laid out, or its exit has nothing to play over",
    );
    while page.base_mut().children[0].tick(heca_grid_ui::testing::FRAME_SECONDS) {}
    LayoutEngine::new().compute(&mut page, Size::new(400.0, 300.0));
    assert_eq!(
        page.base().children[0].base().bounds.size.h,
        0.0,
        "gone, it is gone"
    );
}

/// **A toast's × sends from its callback to the container that listens** — the stack hands the
/// callback only the toast's id, and `send` takes it to the surface's listener, so the host needs
/// no emitter in the callback.
#[test]
fn a_dismiss_sends_to_the_surface_that_listens() {
    use heca_grid_ui::builders::EventExt;
    use heca_grid_ui::{ToastSpec, ToastStack};
    use heca_view::{Intent, PropValue};
    use std::cell::RefCell;
    use std::rc::Rc;
    let items = signal(vec![ToastSpec::new(9, "Configuration reloaded")]);
    let mut stack = ToastStack::new(items).on_dismiss(|id| {
        heca_grid_ui::intent::send(Intent::new("dismiss").arg("id", PropValue::Int(id as i64)))
    });
    settled_stack(&mut stack, Size::new(800.0, 600.0));
    let heard: Rc<RefCell<Vec<Intent>>> = Rc::default();
    let seen = heard.clone();
    let mut surface = heca_grid_ui::Flex::column()
        .on_dispatch(move |intent| seen.borrow_mut().push(intent))
        .child(stack);
    LayoutEngine::new().compute(&mut surface, Size::new(800.0, 600.0));
    // The ×, found as the one thing on the card a pick can press (the card itself has no click).
    let targets = heca_grid_ui::collect_hints(&surface);
    assert_eq!(targets.len(), 1, "the × is the card's one target");
    let _ = heca_grid_ui::click(&mut surface, &targets[0].0);
    let heard = heard.borrow();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].action, "dismiss");
    assert_eq!(heard[0].args.get("id"), Some(&PropValue::Int(9)));
}

/// **The stack says how many cards fit the window**: more in a taller window, and as many as
/// there is room for — so the host can show that many instead of a fixed few.
#[test]
fn the_stack_reports_how_many_cards_fit() {
    use heca_grid_ui::{ToastSpec, ToastStack};
    let measure = |height: f64| {
        let room = signal(0usize);
        let items = signal(vec![ToastSpec::new(1, "Saved"), ToastSpec::new(2, "Done")]);
        let mut stack = ToastStack::new(items).room(room);
        settled_stack(&mut stack, Size::new(800.0, height));
        let card = stack.cards()[0].base().bounds.size.h;
        (room.get_untracked(), card)
    };
    let (short, card) = measure(400.0);
    let (tall, _) = measure(1200.0);
    assert!(short >= 2, "two cards fit 400 px: {short}");
    assert!(tall > short, "a taller window fits more: {tall} vs {short}");
    assert!(
        tall as f64 * card <= 1200.0,
        "no more than the window holds: {tall} cards of {card}"
    );
}

/// **A card follows its spec**: the host saying new words under the same id changes the card's
/// words in place — the same card, kept by its id, not one made again.
#[test]
fn a_card_follows_its_specs_words_in_place() {
    use heca_grid_ui::{ToastSpec, ToastStack};
    let items = signal(vec![ToastSpec::new(1, "Saving…")]);
    let mut stack = ToastStack::new(items);
    settled_stack(&mut stack, Size::new(800.0, 600.0));
    let card = stack.cards()[0].base().focus_id();
    items.set(vec![ToastSpec::new(1, "Saved")]);
    settled_stack(&mut stack, Size::new(800.0, 600.0));
    let shown = &stack.cards()[0];
    assert_eq!(shown.base().focus_id(), card, "the same card");
    assert_eq!(
        shown.text_summary().as_deref(),
        Some("Saved"),
        "with the new words"
    );
}

/// **The stack's corner can change while cards are up**: given as a value, the cards move to the
/// new corner on the next layout — the column and the layer both follow it.
#[test]
fn the_cards_move_when_the_stacks_corner_changes() {
    use heca_grid_ui::{ToastPosition, ToastSpec, ToastStack};
    let corner = signal(ToastPosition::TopLeft);
    let items = signal(vec![ToastSpec::new(1, "Saved")]);
    let viewport = Size::new(800.0, 600.0);
    let mut stack = ToastStack::new(items).position(corner);
    settled_stack(&mut stack, viewport);
    let at = |stack: &ToastStack| stack.cards()[0].base().bounds.loc;
    let before = at(&stack);
    assert!(before.x < 400.0 && before.y < 300.0, "top left: {before:?}");
    corner.set(ToastPosition::BottomRight);
    settled_stack(&mut stack, viewport);
    let after = at(&stack);
    assert!(
        after.x > 400.0 && after.y > 300.0,
        "bottom right: {after:?}"
    );
}

/// **A card already up shows what its spec says now** — its words, hue, icon, body and × follow
/// the host's spec, so it looks like a card made fresh from the new spec.
#[test]
fn a_card_follows_its_spec_when_it_changes() {
    use heca_grid_ui::{ButtonVariant, ToastAction, ToastSeverity, ToastSpec, ToastStack};
    let viewport = Size::new(800.0, 600.0);
    let changed = || {
        ToastSpec::new(1, "Build failed")
            .severity(ToastSeverity::Danger)
            .body("3 errors")
            .action_with(ToastAction::new("log", "View errors").variant(ButtonVariant::Destructive))
            .action("retry", "Retry")
            .dismissible(false)
    };
    let looks = |stack: &ToastStack| {
        format!(
            "{:?}",
            common::paint(stack.cards()[0].as_ref(), &heca_grid_ui::Theme::default())
        )
    };
    let action_id = |stack: &ToastStack, label: &str| {
        heca_grid_ui::area(stack, "action")
            .unwrap()
            .base()
            .children
            .iter()
            .find(|button| button.text_summary().as_deref() == Some(label))
            .expect("visible notification action")
            .base()
            .focus_id()
    };
    let items = signal(vec![
        ToastSpec::new(1, "Building").action("log", "View log"),
    ]);
    let mut stack = ToastStack::new(items);
    settled_stack(&mut stack, viewport);
    let before = looks(&stack);
    let log_button = action_id(&stack, "View log");
    items.set(vec![changed()]);
    settled_stack(&mut stack, viewport);
    assert_eq!(action_id(&stack, "View errors"), log_button);
    let mut fresh = ToastStack::new(signal(vec![changed()]));
    settled_stack(&mut fresh, viewport);
    assert_ne!(looks(&stack), before, "the card changed with its spec");
    assert_eq!(
        looks(&stack),
        looks(&fresh),
        "and looks as one made from it"
    );
    items.set(vec![ToastSpec::new(1, "Done")]);
    settled_stack(&mut stack, viewport);
    let actions = heca_grid_ui::area(&stack, "action").unwrap();
    assert!(actions.base().children.is_empty());
    assert_eq!(actions.base().bounds.size.h, 0.0);
}

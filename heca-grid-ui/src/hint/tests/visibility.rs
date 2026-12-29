//! **A target you cannot see gets no letter** — the second half of the visibility
//! rule, beside the clip. A widget squeezed to nothing draws nothing, so there is nothing to aim at.

use crate::builders::{EventExt as _, IdentityExt as _};
use crate::component::Component;
use crate::hint::*;
use crate::widgets::{Flex, Surface};
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::SignalGet as _;

/// A clickable widget laid out at `x`,`y` with size `w`x`h`.
fn target_at(x: f64, y: f64, w: f64, h: f64) -> crate::WidgetModel {
    let mut s = Surface::new().on_click(|_| {});
    s.base_mut().bounds = Rectangle::new(Point::new(x, y), Size::new(w, h));
    crate::WidgetModel::new(s)
}

/// A laid-out page holding one target — so each test below reads as its assertion.
fn page_with(child: crate::WidgetModel) -> Flex {
    let mut root = Flex::column();
    root.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(600.0, 800.0));
    root.base_mut().children.push(child);
    root
}

/// The defect: two sidebars in a narrow window squeezed the scrolling area to nothing, and every
/// pane in it laid out at 0x728 — still lettered, its keycap drawn half a cap to the left of a
/// pane with no inside, several of them stacked in the gutter.
#[test]
fn a_target_squeezed_to_no_width_is_not_lettered() {
    let root = page_with(target_at(318.0, 40.0, 0.0, 728.0));

    assert!(
        collect_hints(&root).is_empty(),
        "a pane with no width has nothing to aim at, and must not spend one of the 52",
    );
}

/// The same for the other axis — a row collapsed to a line.
#[test]
fn a_target_squeezed_to_no_height_is_not_lettered() {
    let root = page_with(target_at(10.0, 40.0, 280.0, 0.0));

    assert!(collect_hints(&root).is_empty());
}

/// The counterpart, so the rule cannot be satisfied by lettering nothing: a target with real
/// geometry is still a target.
#[test]
fn a_target_with_a_real_box_is_still_lettered() {
    let root = page_with(target_at(318.0, 40.0, 386.0, 728.0));

    assert_eq!(collect_hints(&root).len(), 1);
}

/// ⚠️ **A tree that has not been laid out yet is not "invisible"** — no position and no size is
/// *no answer yet*. The chrome tree is rebuilt with zero bounds and laid out afterwards; judging
/// it in between called every sidebar row hidden and took back its letter.
#[test]
fn a_target_that_has_not_been_laid_out_keeps_its_candidacy() {
    // Deliberately NOT `page_with`: nothing here has been laid out, root included.
    let mut root = Flex::column();
    root.base_mut().children.push(target_at(0.0, 0.0, 0.0, 0.0));

    assert_eq!(
        collect_hints(&root).len(),
        1,
        "no bounds at all is 'not laid out yet', never 'not visible'",
    );
}

/// The offer walk asks the **same** question, so a letter aimed at a squeezed view by name is
/// refused exactly as the collector would have refused to spend one on it.
#[test]
fn a_letter_is_not_handed_to_a_squeezed_view_by_name() {
    let mut row = Surface::new().key("pane:7").on_click(|_| {});
    row.base_mut().bounds = Rectangle::new(Point::new(318.0, 40.0), Size::new(0.0, 728.0));
    let root = page_with(crate::WidgetModel::new(row));

    assert!(
        !offer_hint_by_key(&root, "pane:7", Some("a".into())),
        "nothing here can show it",
    );
    assert!(
        root.base().children[0]
            .base()
            .hint_label
            .get_untracked()
            .is_none(),
    );
}

/// **A pane you cannot see is still pickable — through its other views**.
///
/// One pane is shown in several places: its own view in the scrolling area, its row in the
/// sidebar, its card in the exposé. They all name it. The visibility rule filters the **view**,
/// never the candidate — so the squeezed view loses the letter and the sidebar row wears it, and
/// the pane stays reachable by keyboard however narrow the window.
#[test]
fn a_squeezed_view_loses_its_letter_and_the_other_views_keep_it() {
    // The pane itself, squeezed to nothing by two sidebars in a narrow window.
    let mut pane = Surface::new().key("pane:7").on_click(|_| {});
    pane.base_mut().bounds = Rectangle::new(Point::new(318.0, 40.0), Size::new(0.0, 728.0));
    // …and its sidebar row, which is perfectly visible.
    let mut row = Surface::new().key("pane:7").on_click(|_| {});
    row.base_mut().bounds = Rectangle::new(Point::new(6.0, 90.0), Size::new(276.0, 28.0));

    let mut root = Flex::column();
    root.base_mut().bounds = Rectangle::new(Point::new(0.0, 0.0), Size::new(600.0, 800.0));
    root.base_mut().children.push(crate::WidgetModel::new(pane));
    root.base_mut().children.push(crate::WidgetModel::new(row));

    assert!(
        offer_hint_by_key(&root, "pane:7", Some("a".into())),
        "the pane is still pickable — one of its views can show the letter",
    );
    assert!(
        root.base().children[0]
            .base()
            .hint_label
            .get_untracked()
            .is_none(),
        "not on the view squeezed to nothing, where the cap would land outside the pane",
    );
    assert_eq!(
        root.base().children[1]
            .base()
            .hint_label
            .get_untracked()
            .as_deref(),
        Some("a"),
        "on the sidebar row, which you can see and can aim at",
    );
}

/// **Withdrawal is never refused.** A view that was lettered and has since collapsed must still
/// give the letter back, or the keycap outlives the picker that put it up.
#[test]
fn a_squeezed_view_still_gives_its_letter_back() {
    let mut row = Surface::new().key("pane:7").on_click(|_| {});
    row.base_mut().bounds = Rectangle::new(Point::new(318.0, 40.0), Size::new(386.0, 728.0));
    let mut root = page_with(crate::WidgetModel::new(row));

    assert!(offer_hint_by_key(&root, "pane:7", Some("a".into())));
    // …and now the window narrows and the pane is squeezed away.
    root.base_mut().children[0].base_mut().bounds =
        Rectangle::new(Point::new(318.0, 40.0), Size::new(0.0, 728.0));

    assert!(
        offer_hint_by_key(&root, "pane:7", None),
        "taking a letter back must reach a view wherever it has gone",
    );
    assert!(
        root.base().children[0]
            .base()
            .hint_label
            .get_untracked()
            .is_none(),
    );
}

#[test]
fn a_disabled_button_only_accepts_withdrawal_of_its_existing_letter() {
    use crate::builders::{HintExt, LayoutExt, Parent};
    use crate::widgets::Button;
    use heca_reactive::{SignalUpdate, signal};

    let off = signal(false);
    for button in [
        Button::from("Restart").on_hint(|| {}),
        Button::from("Restart").on_click(|_| {}),
        Button::from("Restart").on_press(heca_view::Intent::new("restart")),
    ] {
        let button = button.key("command").disabled(off);
        let letter = button.base().hint_label;
        let mut root = Flex::row().child(button);
        crate::LayoutEngine::new().compute(&mut root, Size::new(480.0, 100.0));
        let path = collect_hints(&root).remove(0).0;
        for via in ["path", "key", "identity", "clear"] {
            assert!(offer_hint(&root, &path, Some("a".into())));
            off.set(true);
            assert!(collect_hints(&root).is_empty());
            assert!(!offer_hint_by_key(&root, "command", Some("z".into())));
            match via {
                "path" => assert!(offer_hint(&root, &path, None)),
                "key" => assert!(offer_hint_by_key(&root, "command", None)),
                "identity" => {
                    let paths = hint_targets_of(&root, "command");
                    assert_eq!(paths, std::slice::from_ref(&path));
                    assert!(offer_hint(&root, &paths[0], None));
                }
                _ => clear_hints(&root),
            }
            off.set(false);
            assert_eq!(letter.get_untracked(), None, "{via}");
        }
    }
}

/// A retained copy can disappear while another view of the same command remains active.
#[test]
fn hiding_a_branch_allows_withdrawal_but_never_activation_of_the_old_letter() {
    use crate::builders::{HintExt, Parent, PresenceExt};
    use crate::widgets::Button;
    use heca_reactive::{SignalUpdate, signal};

    let hidden = signal(false);
    let clicked = signal(0);
    let button = |n| {
        Button::from("Restart")
            .key("command")
            .on_hint(move || clicked.set(n))
    };
    let mut root = Flex::row()
        .child(Flex::column().hidden(hidden).child(button(1)))
        .child(button(2));
    let mut engine = crate::LayoutEngine::new();
    for by_key in [false, true] {
        hidden.set(false);
        engine.compute(&mut root, Size::new(480.0, 100.0));
        let paths = hint_targets_of(&root, "command");
        assert_eq!(paths.len(), 2);
        for path in &paths {
            assert!(offer_hint(&root, path, Some("a".into())));
        }
        hidden.set(true);
        engine.compute(&mut root, Size::new(480.0, 100.0));
        assert!(!fire_hint(&mut root, &paths[0]));
        assert!(!offer_hint(&root, &paths[0], Some("b".into())));
        let current = hint_targets_of(&root, "command");
        assert!(fire_hint(&mut root, &current[0]));
        assert_eq!(clicked.get_untracked(), 2);
        if by_key {
            assert!(offer_hint_by_key(&root, "command", None));
        } else {
            for path in &current {
                assert!(offer_hint(&root, path, None));
            }
        }
        hidden.set(false);
        engine.compute(&mut root, Size::new(480.0, 100.0));
        for path in &paths {
            let node = crate::node_at(&root, path).unwrap();
            assert!(node.base().hint_label.get_untracked().is_none());
        }
    }
}

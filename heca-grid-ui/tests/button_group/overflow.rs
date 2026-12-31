use super::*;
use heca_grid_ui::FrameWalk as _;

#[test]
fn a_collapsed_group_keeps_the_parent_gap_clear_beside_a_segmented_title() {
    use heca_grid_ui::{Label, Spacing, Tag, TagSegment};
    let group = ButtonGroup::new()
        .size(WidgetSize::Header)
        .display_mode(DisplayMode::IconOnly)
        .child(Button::from("Split").icon(Glyph::Plus))
        .child(Button::from("Zoom").icon(Glyph::FrameCorners))
        .child(Button::from("Close").icon(Glyph::Minus));
    let mut parent = Flex::row()
        .width("100%")
        .gap(Spacing::S2)
        .align("center")
        .child(
            Tag::new("/a/very/long/path")
                .segment(TagSegment::new(Label::new("zsh")).shrink(0.0))
                .segment_text("feature/a-long-branch")
                .segment(TagSegment::new(Label::new("+8 ~87")).shrink(0.0)),
        )
        .child(group);
    for font in [15.0, 24.0, 12.0] {
        let mut layout = LayoutEngine::new().base_font(font);
        for width in (100..=600).rev().chain(100..=600) {
            layout.compute(&mut parent, Size::new(f64::from(width), 60.0));
            let tag = parent.base().children[0].base().bounds;
            let actions = parent.base().children[1].as_ref();
            // The parent's gap at the UI font this pass laid out at.
            let theme = heca_theme::Theme::default().with_root_font(font);
            let gap = parent
                .base()
                .style
                .layout
                .gap
                .resolve_in(parent.base().font, &theme);
            for action in actions
                .base()
                .children
                .iter()
                .filter(|c| !c.base().style.layout.hidden)
            {
                assert!(
                    action.base().bounds.loc.x - (tag.loc.x + tag.size.w) >= f64::from(gap) - 1.0,
                    "at {width}px the action {:?} consumes the gap after {:?}",
                    action.base().bounds,
                    tag
                );
            }
        }
    }
}

/// **Too narrow, and what does not fit leaves the row** — rather than every button being squashed,
/// which is what a plain row does and what this widget exists to replace.
#[test]
fn what_does_not_fit_leaves_the_row() {
    // 40px: narrow enough that three buttons cannot fit even once they are down to their icons.
    // A wider strip is not a test — three icon buttons genuinely *do* fit in 100px, and asserting
    // they collapse there passes only because the assertion was too weak to notice.
    let parent = lay(group(), 40.0);
    let hidden = row(&parent)
        .base()
        .children
        .iter()
        .filter(|c| c.base().style.layout.hidden)
        .count();
    assert!(
        hidden > 0,
        "what cannot fit leaves the row rather than being squashed"
    );
    assert!(
        row(&parent).base().children.len() > 3,
        "…and a trigger appears for it"
    );
}

/// **The group never exceeds the box it is given** — the assertion a component computing geometry
/// of its own always fails, and the one the pane header needed.
#[test]
fn the_group_never_exceeds_the_box_it_is_given() {
    for w in [900.0, 400.0, 220.0, 120.0, 70.0] {
        let parent = lay(group(), w);
        let got = parent.base().children[0].base().bounds.size.w;
        assert!(got <= w + 0.5, "group laid out {got} wide in a {w} box");
    }
}

/// **Pinning the display governs the words, never the collapsing.** `Full` does not mean "overflow
/// anyway" — that would bring back the squashing.
#[test]
fn a_pinned_display_still_gives_way_when_there_is_no_room() {
    let g = ButtonGroup::new()
        .display_mode(DisplayMode::Full)
        .child(Button::from("Split").icon(Glyph::Plus))
        .child(Button::from("Zoom").icon(Glyph::FrameCorners))
        .child(Button::from("Close").icon(Glyph::Minus));
    let parent = lay(g, 40.0);
    assert!(visible(&parent) < 3, "Full still gives way when it must");
}

/// **A button with no icon keeps its words** whatever it is told — hiding them would leave an empty
/// box.
#[test]
fn a_wordless_button_is_refused_rather_than_emptied() {
    let mut b = Button::from("Rename").icon_only(true);
    LayoutEngine::new()
        .base_font(13.0)
        .compute(&mut b, Size::new(400.0, 60.0));
    assert!(
        b.base()
            .children
            .iter()
            .any(|c| !c.base().style.layout.hidden),
        "a button with no icon still shows something"
    );
}

/// **The ⋮ gets a letter for being a button, having declared nothing.**
///
/// It used to have to declare a pick of its own, because the picker switched off letters for
/// anything inside something that had declared one — and a pane's shell declares. That made a
/// button's letter depend on where it had been put, which is the one thing a widget must never care
/// about, and it left this control — the only one the widget builds for itself, so with no author
/// to write the declaration — silently unpickable.
#[test]
fn the_overflow_trigger_says_what_picking_it_does() {
    let parent = lay(group(), 40.0);
    let targets = heca_grid_ui::collect_hints(row(&parent));
    // The ⋮ is found by its name, wherever it sits among the children.
    let trigger = row(&parent)
        .base()
        .children
        .iter()
        .position(|c| c.base().grid_area.as_deref() == Some("overflow"))
        .expect("the ⋮");
    assert!(
        targets.iter().any(|(path, _)| path == &vec![trigger]),
        "the ⋮ is offered a letter, with nothing declared on it: {targets:?}"
    );
}

/// **Giving way is not one-way** — the room coming back brings the buttons back.
#[test]
fn a_collapsed_group_fills_up_again_when_the_room_returns() {
    let g = group();
    // Collapse it hard, then widen the same group and let it settle.
    let mut parent = Flex::row().width(Length::Px(40.0)).child(g);
    for _ in 0..6 {
        LayoutEngine::new()
            .base_font(13.0)
            .compute(&mut parent, Size::new(40.0, 60.0));
    }
    let collapsed = row(&parent)
        .base()
        .children
        .iter()
        .filter(|c| !c.base().style.layout.hidden)
        .count();

    parent.base_mut().style.layout.width = Length::Px(900.0);
    for _ in 0..12 {
        LayoutEngine::new()
            .base_font(13.0)
            .compute(&mut parent, Size::new(900.0, 60.0));
    }
    let reopened = row(&parent)
        .base()
        .children
        .iter()
        .filter(|c| !c.base().style.layout.hidden)
        .count();

    assert!(
        reopened > collapsed,
        "the group stayed collapsed at 900px after being squeezed at 40px ({collapsed} shown, then {reopened})"
    );
}

/// **The ⋮ is a button like the others, and keeps a button's width.**
///
/// A group hides what does not fit rather than squashing anything — but that only holds if nothing
/// in the row can give way. The ⋮ was the one child that could, and it was therefore the one the
/// layout took the room from: with a title beside the group competing for the same strip, the row
/// fitted by squeezing the ⋮ instead of pushing a button out, so the group never saw an overflow,
/// never moved anything into its menu, and its own affordance shrank to a sliver — four to eight
/// pixels wide beside a twenty-four pixel sibling, and barely clickable.
///
/// Laid out in the pane header's actual shape, because that is what exposes it: a title that wants
/// room and the actions at the far end. A group alone in its parent never reproduces it.
#[test]
fn the_overflow_trigger_is_never_squeezed_by_a_title_beside_it() {
    for i in 40..200 {
        let w = i as f64;
        let g = ButtonGroup::new()
            .size(WidgetSize::Header)
            .display_mode(DisplayMode::IconOnly)
            .child(Button::from("Split").icon(Glyph::Plus))
            .child(Button::from("Zoom").icon(Glyph::FrameCorners))
            .child(Button::from("Close").icon(Glyph::Minus));
        let mut parent = Flex::row()
            .justify(Justify::SpaceBetween)
            .align(Align::Center)
            .width(Length::Px(w as f32))
            .child(Label::new("a rather long pane title here"))
            .child(g);
        for _ in 0..4 {
            LayoutEngine::new()
                .base_font(13.0)
                .compute(&mut parent, Size::new(w, 60.0));
        }

        let group = parent.base().children[1].as_ref();
        let shown: Vec<f64> = group
            .base()
            .children
            .iter()
            .filter(|c| !c.base().style.layout.hidden)
            .map(|c| c.base().bounds.size.w)
            .collect();
        let (Some(&trigger), Some(&widest)) =
            (shown.last(), shown.iter().max_by(|a, b| a.total_cmp(b)))
        else {
            continue;
        };
        // Whole-pixel rounding of a fractional width moves a box by at most one pixel.
        assert!(
            widest - trigger <= 1.5,
            "at {w}px the row is {shown:?} — the ⋮ gave way where a button would not"
        );
    }
}

/// **A button coming back into the row does not appear in the corner of the screen first.**
///
/// Hidden is `display: none`, so the layout leaves the widget a zero rect at the origin, and
/// revealing it does not undo that. Most of a widget draws from its bounds and so draws nothing —
/// but an icon is a glyph at the font's size, painted wherever its box says it is. So a revealed
/// button dropped its icon at the window's top-left corner for the frame before the next layout
/// reached it: continuous while a divider is dragged, and red when the button is the destructive
/// one
///
/// The assertion is on the painted scene rather than on the bounds, because it is the *drawing*
/// that was wrong — the bounds were honestly reporting that nothing had placed the widget yet.
#[test]
fn a_button_the_room_brings_back_paints_nothing_until_it_has_a_box() {
    use heca_grid_ui::Theme;
    use heca_grid_ui::scene::DrawCommand;

    let g = group();
    let mut parent = Flex::row().width(Length::Px(40.0)).child(g);
    for _ in 0..6 {
        LayoutEngine::new()
            .base_font(13.0)
            .compute(&mut parent, Size::new(40.0, 60.0));
    }

    // The room returns. ONE layout — the pass that reveals — then the frame that paints it.
    parent.base_mut().style.layout.width = Length::Px(900.0);
    LayoutEngine::new()
        .base_font(13.0)
        .compute(&mut parent, Size::new(900.0, 60.0));

    let theme = Theme::default();
    let scene = common::paint_via_child(&parent, &theme);

    // The three buttons that were squeezed out at 40px — check each got its own new box painted,
    // not just that nothing landed at the corner.
    let painted_in_own_box = row(&parent)
        .base()
        .children
        .iter()
        .filter(|c| c.base().grid_area.as_deref() != Some("overflow"))
        .take(3)
        .all(|c| {
            let b = c.base().bounds;
            scene.iter().any(|d| match d {
                DrawCommand::Text(t) => {
                    t.rect.loc.x >= b.loc.x - 0.5
                        && t.rect.loc.x <= b.loc.x + b.size.w + 0.5
                        && t.rect.loc.y >= b.loc.y - 0.5
                        && t.rect.loc.y <= b.loc.y + b.size.h + 0.5
                }
                _ => false,
            })
        });
    assert!(
        painted_in_own_box,
        "a returning button must paint inside its own new box, not just avoid the corner"
    );

    let corner: Vec<String> = scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text(t) if t.rect.loc.x < 1.0 && t.rect.loc.y < 1.0 => {
                Some(format!("{:?} at {:?}", t.text, t.rect))
            }
            _ => None,
        })
        .collect();
    assert!(
        corner.is_empty(),
        "a widget with no box yet drew in the window corner: {corner:?}"
    );
}

/// **A collapsed button's menu row presses the button itself** — the same click the mouse and
/// Enter deliver, so a button that did not fit does exactly what it does on screen.
#[test]
fn a_menu_row_presses_the_collapsed_button() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let closed = Rc::new(Cell::new(0));
    let count = closed.clone();
    let g = ButtonGroup::new()
        .size(WidgetSize::Small)
        .child(Button::from("Split").icon(Glyph::Plus))
        .child(Button::from("Zoom").icon(Glyph::FrameCorners))
        .child(
            Button::from("Close")
                .icon(Glyph::Minus)
                .on_click(move |_| count.set(count.get() + 1)),
        );
    let mut parent = lay(g, 40.0);

    let mut trigger = Vec::new();
    assert!(
        path_to_tip(&parent, "More actions", &mut trigger),
        "the ⋮ is shown"
    );

    let opened: Rc<RefCell<Option<heca_grid_ui::widgets::ContextMenu>>> = Rc::default();
    let sink = opened.clone();
    heca_grid_ui::install_menu_sink(move |menu, _, _| *sink.borrow_mut() = Some(menu));
    let _ = heca_grid_ui::click(&mut parent, &trigger);
    parent.tick(0.0);
    let menu = opened.borrow_mut().take().expect("the ⋮ opened its menu");
    let items = menu.menu().clone().into_items();
    let close = items
        .iter()
        .position(|item| item.label_text() == Some("Close"))
        .expect("Close did not fit, so it is in the menu");
    items[close].activate();
    assert_eq!(
        closed.get(),
        0,
        "the row only says which; the group presses it on its frame"
    );
    parent.tick(0.0);
    assert_eq!(closed.get(), 1, "the collapsed button's own click ran");
}

/// **The ⋮ takes the group's variant too** — it is built before the group is told one, so a variant
/// set only on the buttons left it drawn in the default style.
#[test]
fn the_overflow_button_takes_the_groups_variant() {
    use heca_grid_ui::ButtonVariant;
    use heca_grid_ui::{DrawCommand, Theme};
    // What is drawn inside the ⋮ (the group's last child), in `variant`.
    let drawn_in_the_overflow = |variant: ButtonVariant| {
        let parent = lay(group().variant(variant), 40.0);
        let group = row(&parent);
        let trigger = heca_grid_ui::area(group, "overflow")
            .expect("the ⋮")
            .base()
            .bounds;
        assert!(trigger.size.w > 0.0, "the ⋮ is shown");
        let inside = |r: &heca_grid_ui::Rectangle| {
            let (x, y) = (r.loc.x + r.size.w / 2.0, r.loc.y + r.size.h / 2.0);
            x >= trigger.loc.x
                && x <= trigger.loc.x + trigger.size.w
                && y >= trigger.loc.y
                && y <= trigger.loc.y + trigger.size.h
        };
        common::paint(&parent, &Theme::default())
            .iter()
            .filter_map(|draw| match draw {
                DrawCommand::Rect(r) if inside(&r.rect) => Some(format!("{:?}", r.fill)),
                DrawCommand::Text(t) if inside(&t.rect) => Some(format!("{:?}", t.color)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_ne!(
        drawn_in_the_overflow(ButtonVariant::Primary),
        drawn_in_the_overflow(ButtonVariant::Ghost),
        "the ⋮ is drawn in the variant the group was given"
    );
}

/// **A menu row says its button's words as they are when the ⋮ opens** — read from the button
/// itself (`text_summary`), so words that follow a value are never shown stale.
#[test]
fn a_menu_row_says_its_buttons_words_as_they_are_when_the_menu_opens() {
    use heca_reactive::{SignalGet, SignalUpdate, signal};
    use std::cell::RefCell;
    use std::rc::Rc;

    let words = signal(String::from("Close"));
    let g = ButtonGroup::new()
        .size(WidgetSize::Small)
        .child(Button::from("Split").icon(Glyph::Plus))
        .child(Button::from("Zoom").icon(Glyph::FrameCorners))
        .child(Button::from(move || words.get()).icon(Glyph::Minus));
    let mut parent = lay(g, 40.0);
    words.set("Close the pane".into());
    LayoutEngine::new().compute(&mut parent, Size::new(40.0, 100.0));

    let opened: Rc<RefCell<Option<heca_grid_ui::widgets::ContextMenu>>> = Rc::default();
    let sink = opened.clone();
    heca_grid_ui::install_menu_sink(move |menu, _, _| *sink.borrow_mut() = Some(menu));
    let mut trigger = Vec::new();
    assert!(
        path_to_tip(&parent, "More actions", &mut trigger),
        "the ⋮ is shown"
    );
    let _ = heca_grid_ui::click(&mut parent, &trigger);
    parent.tick(0.0);
    let menu = opened.borrow_mut().take().expect("the ⋮ opened its menu");
    let items = menu.menu().clone().into_items();
    assert!(
        items
            .iter()
            .any(|item| item.label_text() == Some("Close the pane")),
        "the row says the words of now"
    );
}

/// **The path to the widget whose tooltip says `words`** — the ⋮ is found by what it says, never
/// by where it sits.
fn path_to_tip(node: &dyn Component, words: &str, at: &mut Vec<usize>) -> bool {
    use heca_reactive::SignalGet;
    if node
        .base()
        .tooltip
        .as_ref()
        .is_some_and(|t| t.text.get_untracked() == words)
    {
        return true;
    }
    for (i, child) in node.base().children.iter().enumerate() {
        at.push(i);
        if path_to_tip(child.as_ref(), words, at) {
            return true;
        }
        at.pop();
    }
    false
}

/// **The ⋮ comes after every button the row still shows**, whatever order they were added in — it
/// says so itself (CSS `order`), so a button added after it is never laid out past it.
#[test]
fn the_overflow_trigger_is_laid_out_after_every_shown_button() {
    let mut seen_with_buttons = false;
    for width in (40..=200).step_by(4) {
        let parent = lay(group(), f64::from(width));
        let group = row(&parent);
        let trigger = heca_grid_ui::area(group, "overflow").expect("the ⋮").base();
        if trigger.style.layout.hidden {
            continue;
        }
        for button in group
            .base()
            .children
            .iter()
            .map(|c| c.base())
            .filter(|b| b.grid_area.as_deref() != Some("overflow") && !b.style.layout.hidden)
        {
            seen_with_buttons = true;
            assert!(
                button.bounds.loc.x < trigger.bounds.loc.x,
                "width {width}: a button at {} is past the ⋮ at {}",
                button.bounds.loc.x,
                trigger.bounds.loc.x
            );
        }
    }
    assert!(seen_with_buttons, "some width shows the ⋮ beside a button");
}

/// **A button that takes the group's variant takes its whole look** — the frame a `Link` has none
/// of — and one that named its own keeps it, frame included.
#[test]
fn a_button_takes_the_groups_variant_look_and_all_unless_it_named_its_own() {
    use heca_grid_ui::ButtonVariant;
    let parent = lay(
        ButtonGroup::new()
            .variant(ButtonVariant::Link)
            .child(Button::from("Split").icon(Glyph::Plus))
            .child(
                Button::from("Close")
                    .icon(Glyph::Minus)
                    .variant(ButtonVariant::Destructive),
            ),
        400.0,
    );
    let outline = |c: &dyn Component| format!("{:?}", c.base().outline);
    let group = row(&parent);
    let link = Button::from("x").variant(ButtonVariant::Link);
    let danger = Button::from("x").variant(ButtonVariant::Destructive);
    assert_ne!(
        outline(group.base().children[0].as_ref()),
        outline(&Button::from("x")),
        "not the look of the default it started from"
    );
    assert_eq!(
        outline(group.base().children[0].as_ref()),
        outline(&link),
        "a button left at the default wears the group's look"
    );
    assert_eq!(
        outline(group.base().children[1].as_ref()),
        outline(&danger),
        "a button that named its own keeps it"
    );
}

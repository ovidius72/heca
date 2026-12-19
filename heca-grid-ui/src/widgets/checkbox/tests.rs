//! The checkbox: its box is the control, its label clicks the box, and what it shows of its state
//! is the library's.

use super::*;
use crate::FrameWalk as _;
use crate::component::{PaintCx, paint_widget};
use crate::event::{Event, WidgetIntent};
use crate::layout::LayoutEngine;
use crate::scene::{DrawCommand, RectCmd, Scene};
use crate::theme::Theme;
use heca_core::layout::{Point, Rectangle, Size};
use heca_reactive::SignalUpdate as _;

/// How far two amounts may differ and still be the same frame's.
const SAME: f32 = 1e-3;

/// The room every checkbox here is laid out in — wider than any of them.
const ROOM: Size = Size::new(400.0, 40.0);

fn laid_out(checkbox: Checkbox) -> Checkbox {
    let mut checkbox = checkbox;
    LayoutEngine::new().compute(&mut checkbox, ROOM);
    checkbox.tick(0.0);
    checkbox
}

/// The box part, by its area.
fn the_box(checkbox: &Checkbox) -> &crate::WidgetModel {
    crate::testing::part(&checkbox.base, BOX_AREA).expect("the box part")
}

/// The label part, by its area.
fn the_label(checkbox: &Checkbox) -> &crate::WidgetModel {
    crate::testing::part(&checkbox.base, LABEL_AREA).expect("the label part")
}

fn painted(checkbox: &Checkbox, theme: &Theme) -> Scene {
    let mut scene = Scene::new();
    paint_widget(checkbox, &mut PaintCx::new(&mut scene, theme));
    scene
}

/// The rects drawn exactly on `area`.
fn rects_on(scene: &Scene, area: Rectangle) -> Vec<RectCmd> {
    scene
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Rect(r) if r.rect == area => Some(*r),
            _ => None,
        })
        .collect()
}

/// How far the mark has filled: the indicator's width over its full width, 0 when none is drawn.
fn mark(checkbox: &Checkbox, theme: &Theme) -> f32 {
    let bx = the_box(checkbox).base().bounds;
    let full = bx.size.w * metrics().checkbox.inner_frac;
    painted(checkbox, theme)
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Rect(r)
                if r.rect != bx && r.rect.size.w < bx.size.w && r.rect.loc.x > bx.loc.x =>
            {
                Some((r.rect.size.w / full) as f32)
            }
            _ => None,
        })
        .fold(0.0, f32::max)
}

/// A click on a point of the checkbox: a press and its release, through the library's delivery.
fn click_at(checkbox: &mut Checkbox, at: Point) {
    let left = crate::event::PointerButton::Left;
    let _ = crate::dispatch(checkbox, &Event::pointer_pressed(at, left));
    let _ = crate::dispatch(checkbox, &Event::pointer_released(at, left));
}

fn centre(r: Rectangle) -> Point {
    Point::new(r.loc.x + r.size.w / 2.0, r.loc.y + r.size.h / 2.0)
}

/// **Checked before it is shown, the mark starts full** — nothing fills.
#[test]
fn set_checked_it_starts_full() {
    let theme = Theme::default();
    let mut checkbox = laid_out(Checkbox::new().value(true));
    assert!((mark(&checkbox, &theme) - 1.0).abs() < SAME);
    assert!(!checkbox.tick(full_fill() / 2.0), "nothing moves");
}

/// The theme's time for the mark to fill, in seconds.
fn full_fill() -> f32 {
    let metrics = metrics();
    metrics.seconds(metrics.checkbox.anim_duration)
}

/// **A click fills the mark at an even pace; a click back half-way takes half the time.**
#[test]
fn a_click_back_takes_the_way_it_undoes() {
    let theme = Theme::default();
    let full = full_fill();
    let mut checkbox = laid_out(Checkbox::new());
    crate::component::click(&mut checkbox, &[0]);
    assert!(checkbox.tick(full / 4.0));
    assert!((mark(&checkbox, &theme) - 0.25).abs() < SAME, "even pace");
    assert!(checkbox.tick(full / 4.0));
    crate::component::click(&mut checkbox, &[0]);
    assert!(checkbox.tick(full / 4.0));
    assert!((mark(&checkbox, &theme) - 0.25).abs() < SAME);
    checkbox.tick(full / 4.0 + SAME);
    assert!(
        mark(&checkbox, &theme).abs() < SAME,
        "empty after half the time"
    );
}

/// **The caller's state drives it, and a click writes the caller's state** — one value, both
/// ways, for as long as the widget lives.
#[test]
fn the_callers_state_goes_both_ways() {
    let state = signal(false);
    let mut checkbox = laid_out(Checkbox::new().value(state));
    state.set(true);
    assert!(checkbox.checked.current(), "the caller's signal sets it");
    crate::component::click(&mut checkbox, &[0]);
    assert!(!state.get_untracked(), "a click writes the caller's signal");
}

/// **A click on the label flips it once** — the label clicks the box, as a `<label>` its input.
#[test]
fn clicking_the_label_flips_it_once() {
    let mut checkbox = laid_out(Checkbox::new().label("Wrap lines"));
    let at = centre(the_label(&checkbox).base().bounds);
    click_at(&mut checkbox, at);
    assert!(checkbox.checked.current(), "the label flipped it");
    assert!(
        the_box(&checkbox).base().press_amount() > 0.0,
        "and lit the box's press"
    );
}

/// **A click on the box flips it once, not twice** — the click the box used is not handed back
/// to it by the row it rises through.
#[test]
fn clicking_the_box_flips_it_once() {
    let mut checkbox = laid_out(Checkbox::new().label("Wrap lines"));
    let at = centre(the_box(&checkbox).base().bounds);
    click_at(&mut checkbox, at);
    assert!(checkbox.checked.current(), "flipped once, not back again");
}

/// **The `activate` keys on the focused box flip it.**
#[test]
fn activating_the_box_flips_it() {
    let mut checkbox = laid_out(Checkbox::new().label("Wrap lines"));
    the_box(&checkbox).base().focus(true);
    crate::dispatch(&mut checkbox, &Event::Widget(WidgetIntent::Activate));
    assert!(checkbox.checked.current());
}

/// **One pick letter, on the box, and picking it flips the checkbox.**
#[test]
fn it_has_one_letter_and_picking_it_flips_it() {
    let mut checkbox = laid_out(Checkbox::new().label("Wrap lines"));
    let hints = crate::hint::collect_hints(&checkbox);
    assert_eq!(
        hints.len(),
        1,
        "one letter, not one for the row and one for the box"
    );
    assert!(crate::hint::fire_hint(&mut checkbox, &hints[0].0));
    assert!(checkbox.checked.current());
}

/// **A disabled checkbox is not flipped by any use — the box, the label, the keys or its letter —
/// and its box is dimmed once.**
#[test]
fn a_disabled_checkbox_does_not_flip() {
    let theme = Theme::default();
    let mut checkbox = laid_out(Checkbox::new().label("Wrap lines").disabled(true));
    let (bx, label) = (
        the_box(&checkbox).base().bounds,
        the_label(&checkbox).base().bounds,
    );
    click_at(&mut checkbox, centre(bx));
    click_at(&mut checkbox, centre(label));
    the_box(&checkbox).base().focus(true);
    crate::dispatch(&mut checkbox, &Event::Widget(WidgetIntent::Activate));
    for (letter, _) in crate::hint::collect_hints(&checkbox) {
        crate::hint::fire_hint(&mut checkbox, &letter);
    }
    assert!(!checkbox.checked.current(), "no use flipped it");
    let background = theme.colors.background;
    let dims = rects_on(&painted(&checkbox, &theme), bx)
        .into_iter()
        .filter(|r| (r.fill.r, r.fill.g, r.fill.b) == (background.r, background.g, background.b))
        .count();
    assert_eq!(dims, 1, "its box is dimmed once");
}

/// **Its label is drawn muted while disabled**, the faded content a disabled button shows.
#[test]
fn its_label_is_muted_while_disabled() {
    let theme = Theme::default();
    let label_colour = |checkbox: &Checkbox| {
        painted(checkbox, &theme)
            .iter()
            .find_map(|command| match command {
                DrawCommand::Text(t) => Some(t.color),
                _ => None,
            })
    };
    let enabled = laid_out(Checkbox::new().label("Wrap lines"));
    let disabled = laid_out(Checkbox::new().label("Wrap lines").disabled(true));
    let alpha = (metrics().control.disabled_content_alpha * 255.0).round() as u8;
    assert_eq!(
        label_colour(&disabled),
        Some(theme.colors.muted.with_alpha(alpha))
    );
    assert_ne!(label_colour(&enabled), label_colour(&disabled));
}

/// **Disabling the checkbox after it is built disables its box** — one state, followed, not a
/// value copied when the box was made.
#[test]
fn disabling_it_later_disables_its_box() {
    let mut checkbox = laid_out(Checkbox::new().label("Wrap lines"));
    checkbox.base.disabled.set(true);
    assert!(
        the_box(&checkbox).base().disabled.get_untracked(),
        "the box follows"
    );
    crate::component::click(&mut checkbox, &[0]);
    assert!(!checkbox.checked.current(), "and is not used");
}

/// **Without a label it is the box alone** — an empty label takes no room and no gap, so in a row
/// the box sits exactly where a bare box would.
#[test]
fn without_a_label_it_is_the_box_alone() {
    use crate::builders::Parent as _;
    let box_in_a_row = |held: crate::WidgetModel| {
        let mut row = crate::widgets::Flex::row().child(held);
        LayoutEngine::new().compute(&mut row, ROOM);
        let held = crate::testing::part(row.base(), "held").expect("what the row holds");
        let bx = crate::testing::part(held.base(), BOX_AREA)
            .map_or(held.base().bounds, |part| part.base().bounds);
        (bx, row.base().bounds)
    };
    let checkbox = box_in_a_row(crate::WidgetModel::new(Checkbox::new().area("held")));
    let bare = box_in_a_row(crate::WidgetModel::new(
        CheckboxBox::new(crate::builders::Controlled::new(false)).area("held"),
    ));
    assert_eq!(
        checkbox, bare,
        "the box, and the room it takes, are a bare box's"
    );
}

/// **A label on the left sits before the box** — the row laid out from its end.
#[test]
fn a_label_on_the_left_sits_before_the_box() {
    let checkbox = laid_out(
        Checkbox::new()
            .label("Wrap lines")
            .label_side(LabelSide::Left),
    );
    let (bx, label) = (
        the_box(&checkbox).base().bounds,
        the_label(&checkbox).base().bounds,
    );
    assert!(label.loc.x < bx.loc.x, "label {label:?} before box {bx:?}");
    assert_eq!(
        label.loc.x, checkbox.base.bounds.loc.x,
        "starting at the row's start"
    );
}

/// **The library flashes and rings the box — the control — and never the whole row.**
#[test]
fn its_box_is_flashed_and_ringed_and_the_row_is_not() {
    let theme = Theme::default();
    let mut checkbox = laid_out(Checkbox::new().label("Wrap lines"));
    let at = centre(the_label(&checkbox).base().bounds);
    click_at(&mut checkbox, at);
    the_box(&checkbox).base().focus(true);
    let scene = painted(&checkbox, &theme);
    let (bx, row) = (the_box(&checkbox).base().bounds, checkbox.base.bounds);
    let foreground = theme.colors.foreground;
    let flashes_on = |area| {
        rects_on(&scene, area)
            .into_iter()
            .filter(|r| {
                r.border.is_none()
                    && r.fill.a > 0
                    && (r.fill.r, r.fill.g, r.fill.b) == (foreground.r, foreground.g, foreground.b)
            })
            .count()
    };
    assert_eq!(flashes_on(bx), 1, "the box flashes once");
    assert_eq!(flashes_on(row), 0, "the row does not");
    let ring = theme.colors.effective_focus_ring();
    let rings: Vec<_> = scene
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Rect(r) if r.border.is_some_and(|b| b.color == ring) => Some(r.rect),
            _ => None,
        })
        .collect();
    assert_eq!(rings.len(), 1, "one ring");
    assert!(
        rings[0].size.w > bx.size.w && rings[0].size.w < row.size.w,
        "round the box, not the row"
    );
}

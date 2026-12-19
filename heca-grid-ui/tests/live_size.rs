//! A size that follows a value.

use heca_grid_ui::prelude::*;
use heca_grid_ui::widgets::Flex;
use heca_grid_ui::{LayoutEngine, Length, Size};
use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};

/// **A width given as a value that changes is followed** — the next layout lays the box out at the
/// new width, nothing rebuilt; a fixed width given after it stops the following.
#[test]
fn a_width_that_follows_a_value_is_laid_out_at_each_new_value() {
    let wide = signal(false);
    let mut root = Flex::column().child(
        Flex::row()
            .width(move || {
                if wide.get() {
                    Length::Px(300.0)
                } else {
                    Length::Px(100.0)
                }
            })
            .max_height(Length::Px(40.0))
            .height(Length::Px(80.0)),
    );
    let viewport = Size::new(800.0, 600.0);
    let width = |root: &mut Flex| {
        LayoutEngine::new().compute(root, viewport);
        root.base().children[0].base().bounds.size
    };
    assert_eq!(width(&mut root), Size::new(100.0, 40.0));
    wide.set(true);
    assert_eq!(width(&mut root).w, 300.0, "followed into the next layout");
    wide.set(false);
    assert_eq!(width(&mut root).w, 100.0, "and back");
}

/// **A size variant given as a value that changes is followed, by the widget and what it holds** —
/// the next layout lays a badge inside the row out at the new variant, nothing rebuilt; `None` gives
/// the row back its parent's.
#[test]
fn a_size_variant_that_follows_a_value_reaches_what_the_widget_holds() {
    use heca_grid_ui::Badge;
    use heca_grid_ui::style::WidgetSize;
    let small: heca_reactive::Signal<Option<WidgetSize>> = signal(None);
    let mut root = Flex::column().child(Flex::row().size(small).child(Badge::new("3")));
    let viewport = Size::new(800.0, 600.0);
    // The badge's height, found as the deepest box under the row.
    let height = |root: &mut Flex| {
        LayoutEngine::new().compute(root, viewport);
        fn deepest(c: &dyn heca_grid_ui::Component) -> f64 {
            c.base().children.iter().map(|k| deepest(k.as_ref())).fold(
                c.base().bounds.size.h,
                |deep, h| if h > 0.0 { h } else { deep },
            )
        }
        deepest(root)
    };
    let normal = height(&mut root);
    small.set(Some(WidgetSize::Caption));
    let caption = height(&mut root);
    assert!(
        caption < normal,
        "followed into the next layout: {caption} vs {normal}"
    );
    small.set(None);
    assert_eq!(height(&mut root), normal, "and back to the parent's");
}

/// **A `minmax(32px, auto)` row is never shorter than 32 and grows with what it holds** — CSS's
/// `minmax`: a short child leaves the row at 32, a tall one makes it as tall as the child, and the
/// `1fr` row below takes what is left either way.
#[test]
fn a_minmax_row_is_at_least_its_minimum_and_grows_with_its_content() {
    use heca_grid_ui::widgets::Grid;
    let rows = |content: f32| {
        let mut root = Grid::new()
            .template_column("1fr")
            .template_row("minmax(32px, auto) 1fr")
            .width(Length::Px(400.0))
            .height(Length::Px(300.0))
            .child([Flex::row().height(Length::Px(content)), Flex::row()]);
        LayoutEngine::new().compute(&mut root, Size::new(400.0, 300.0));
        // Where the second row starts is how tall the first one came out.
        let second = root.base().children[1].base().bounds;
        (second.loc.y, second.size.h)
    };
    assert_eq!(rows(10.0), (32.0, 268.0), "a short child: the floor");
    assert_eq!(rows(50.0), (50.0, 250.0), "a tall child: the content");
    assert_eq!(
        "minmax(32px, auto) 1fr".parse::<heca_grid_ui::Track>().ok(),
        None,
        "a whole list is not one track"
    );
    assert_eq!(
        heca_grid_ui::Track::list("minmax(32px, auto) 1fr").len(),
        2,
        "the space inside the brackets does not split the track"
    );
}

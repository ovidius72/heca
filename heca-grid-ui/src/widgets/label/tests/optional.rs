use super::*;
use crate::style::{Fill, TextSize, TextToken};

const RED: Color = Color::rgb(255, 0, 0);

/// **A colour that is only sometimes there** — `None` leaves the label as it was: inheriting,
/// or keeping the colour it was given.
#[test]
fn an_absent_colour_leaves_the_label_as_it_was() {
    assert_eq!(Label::new("a").color(None::<Color>).color, None);
    assert_eq!(
        Label::new("a").color(RED).color(None::<Color>).color,
        Some(Fill::Color(RED))
    );
    assert_eq!(
        Label::new("a").color(Some(RED)).color,
        Some(Fill::Color(RED))
    );
}

/// **A size that is only sometimes there** — `None` leaves the surface's own size.
#[test]
fn an_absent_size_leaves_the_label_as_it_was() {
    let size = |label: Label| label.base.style.visual.text_size;
    assert_eq!(size(Label::new("a").font_size(None::<TextSize>)), None);
    assert_eq!(
        size(
            Label::new("a")
                .font_size(TextSize::Sm)
                .font_size(None::<TextSize>)
        ),
        Some(TextToken::Step(TextSize::Sm))
    );
    assert_eq!(
        size(Label::new("a").font_size(Some(TextSize::Sm))),
        Some(TextToken::Step(TextSize::Sm))
    );
}

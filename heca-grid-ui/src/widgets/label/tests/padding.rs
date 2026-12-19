use super::*;
use crate::Parent;
use crate::builders::LayoutExt;
use crate::style::Spacing;
use crate::widgets::Flex;
use crate::{LayoutEngine, Size};

/// A padded label draws its text inside its padding: a letter given room on both sides sits in
/// the middle of its box, not against the left edge.
#[test]
fn a_padded_label_draws_its_text_inside_the_padding() {
    let mut root = Flex::row()
        .width(200.0)
        .height(40.0)
        .child(Label::new("B").padding_x(Spacing::S1));
    LayoutEngine::new().compute(&mut root, Size::new(200.0, 40.0));
    let label = &root.base().children[0];
    let (bounds, content) = (label.base().bounds, label.base().content_rect());
    assert!(
        content.loc.x > bounds.loc.x,
        "the padding is left free: {content:?} in {bounds:?}"
    );
    let left = content.loc.x - bounds.loc.x;
    let right = (bounds.loc.x + bounds.size.w) - (content.loc.x + content.size.w);
    assert!(
        (left - right).abs() < 0.5,
        "even on both sides: {left} / {right}"
    );
}

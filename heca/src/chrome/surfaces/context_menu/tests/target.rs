//! Resolve the declaring pane once, and only look for links when a pointer supplies a cell.

use super::super::{ContextTarget, target_from_subject};
use heca_core::layout::{PaneId, Point, Rectangle, Size};
use heca_grid_ui::widgets::MenuAnchor;

#[test]
fn the_subject_names_the_pane_and_only_a_pointer_can_supply_a_link() {
    let point = Point::new(8.0, 3.0);
    let target = target_from_subject(Some("pane:7"), MenuAnchor::At(point), |pane, at| {
        assert_eq!((pane, at), (PaneId(7), point));
        Some("file:///notes".into())
    });
    assert!(
        matches!(target, ContextTarget::Pane { pane_id: PaneId(7), hyperlink: Some(url) } if url == "file:///notes")
    );
    let bounds = Rectangle::from_size(Size::new(32.0, 20.0));
    for anchor in [MenuAnchor::Center(bounds), MenuAnchor::Under(bounds)] {
        let target = target_from_subject(Some("pane:7"), anchor, |_, _| panic!("no pointer"));
        assert!(matches!(
            target,
            ContextTarget::Pane {
                pane_id: PaneId(7),
                hyperlink: None
            }
        ));
    }
}

#[test]
fn unnamed_and_non_pane_menus_need_no_terminal() {
    for subject in [
        None,
        Some("sidebar.row"),
        Some("pane:"),
        Some("pane:abc"),
        Some("workspace:7"),
    ] {
        let target = target_from_subject(subject, MenuAnchor::At(Point::default()), |_, _| {
            panic!("no pane")
        });
        assert!(matches!(target, ContextTarget::Contribution));
    }
}

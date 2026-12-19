use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct StatusDotBadgeDemo {}

impl heca_grid_ui::component::View for StatusDotBadgeDemo {
    fn render(&self) -> impl Component {
        Flex::row()
            .gap(Spacing::S3)
            .align("center")
            .child(StatusDot::online())
            .child(Badge::success("ONLINE"))
            .child(Badge::warning("DEGRADED"))
            .child(Badge::danger("OFFLINE"))
            .child(Badge::accent("v2.0"))
            .child(Badge::outline("BETA"))
    }
}

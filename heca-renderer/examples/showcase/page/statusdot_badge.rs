use super::*;

pub(super) fn build(_cx: &DemoCx<'_>) -> Flex {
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

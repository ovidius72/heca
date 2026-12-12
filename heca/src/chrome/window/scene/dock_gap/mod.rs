//! The space between two docks in a region: the rule, the drop place and the resize edge.

use crate::chrome::{ChromeDragItem, DragItemRegistry, Flex, Intent, PropValue, WidgetModel};
use heca_grid_ui::builders::{DragExt as _, IdentityExt as _, LayoutExt as _, Parent as _};

/// **The space between two docks**: the rule that tells them apart, with the region's gap above and
/// below it — a place a dock dropped there lands, after the dock above (`after`) — and **the edge
/// that resizes them**: dragged, it sends `chrome.container.resize` for the dock above, the same
/// action a key and a script send.
///
/// A rule rather than a gap alone, so two docks read as two things rather than one long list. It is
/// a sibling, not part of a dock: it asks for no part, so it keeps its natural size and the docks
/// divide what is left exactly as they asked. Its colour comes from the theme's border token, so it
/// follows a reload.
pub(super) fn dock_gap(
    after: &str,
    before: &str,
    gap: heca_grid_ui::style::Space,
    drag: &mut DragItemRegistry,
    ctx: &crate::providers::ChromeCtx<'_>,
) -> WidgetModel {
    let key = format!("dock-gap:{after}");
    drag.register(
        key.clone(),
        ChromeDragItem::DockGap {
            after: after.to_string(),
        },
    );
    WidgetModel::new(
        Flex::column()
            .key(key)
            // syntax-ok: the region's gap as the config hands it out (a `Space`), the one place it
            // is decided.
            .padding_y(gap)
            .accepts([crate::chrome::DOCK_DRAG_KIND])
            // Either neighbour dropped here stays where it is, so neither is offered the place.
            .accepts_when({
                let (above, below) = (after.to_string(), before.to_string());
                move |source| source != above && source != below
            })
            .child(
                heca_grid_ui::widgets::Splitter::horizontal()
                    .line(true)
                    .on_resize({
                        let (emit, dock) = (ctx.emit_intent().cloned(), after.to_string());
                        move |by| {
                            if let Some(emit) = &emit {
                                emit.fire_intent(
                                    Intent::new("chrome.container.resize")
                                        .arg("container_id", PropValue::Text(dock.clone()))
                                        .arg("by", PropValue::Float(f64::from(by))),
                                );
                            }
                        }
                    }),
            ),
    )
}

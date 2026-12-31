//! Generic native composition wrappers, available to described trees without host plumbing.

use super::{RealizeCx, RealizeError, with_props};
use heca_grid_ui::builders::Parent;
use heca_grid_ui::{ChromeRegion, Component, FocusScope, Pane};
use heca_view::{ViewNode, ViewOrientation};
use serde::{Deserialize, Serialize};

pub(super) fn pane(node: &ViewNode, cx: &mut RealizeCx<'_>) -> Result<Pane, RealizeError> {
    let mut pane = with_props(Pane::new(), node, cx.theme());
    pane.base_mut().fill_content(None, cx.children(node)?);
    Ok(pane)
}

pub(super) fn focus_scope(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<FocusScope, RealizeError> {
    let children = cx.children(node)?;
    Ok(with_props(
        FocusScope::new().child(children),
        node,
        cx.theme(),
    ))
}

#[derive(Serialize, Deserialize)]
pub(super) struct RegionInputs {
    orientation: ViewOrientation,
}

impl Default for RegionInputs {
    fn default() -> Self {
        Self {
            orientation: ViewOrientation::Vertical,
        }
    }
}

pub(super) fn chrome_region(
    node: &ViewNode,
    cx: &mut RealizeCx<'_>,
) -> Result<ChromeRegion, RealizeError> {
    let inputs: RegionInputs = cx.state(node)?;
    let region = match inputs.orientation {
        ViewOrientation::Vertical => ChromeRegion::vertical(),
        ViewOrientation::Horizontal => ChromeRegion::horizontal(),
    };
    let mut region = with_props(region, node, cx.theme());
    region.base_mut().fill_content(None, cx.children(node)?);
    Ok(region)
}

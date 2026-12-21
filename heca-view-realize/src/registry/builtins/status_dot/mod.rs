//! The wire description of a status dot and its mapping to the native constructor.

use super::super::state::Inputs;
use super::{RealizeError, WidgetDefinition, WidgetId};
use heca_grid_ui::StatusDot;

#[derive(Default, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Props {
    status: heca_grid_ui::DotStatus,
}

impl Inputs<Props> {
    fn status(&self) -> heca_grid_ui::builders::LiveValue<heca_grid_ui::DotStatus> {
        self.property(|props| props.status)
    }
}

fn status_dot(props: &Inputs<Props>) -> StatusDot {
    StatusDot::new(props.status())
}

pub(super) fn definition() -> Result<WidgetDefinition, RealizeError> {
    Ok(
        WidgetDefinition::from_props(WidgetId::StatusDot, status_dot)?
            .names("StatusDot", "StatusDot")
            .properties::<StatusDot>(),
    )
}

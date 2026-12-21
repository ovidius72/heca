//! Typed live input sources owned by the widget's realized declaration.

use super::{RealizeError, RealizeErrorKind};
use heca_grid_ui::Component;
use heca_view::{ViewNode, WidgetId};
use std::{any::Any, rc::Rc};

pub(super) struct Instance {
    kind: WidgetId,
    inputs: Rc<dyn Any>,
    pub(super) tooltip: super::tooltip::Binding,
}

pub(super) fn share<T: 'static>(component: &mut dyn Component, node: &ViewNode, inputs: Rc<T>) {
    component.base_mut().props = Some(Box::new(Instance {
        kind: node.kind.clone(),
        inputs,
        tooltip: super::tooltip::Binding::new(node),
    }));
}

pub(super) fn get<T: 'static>(
    component: &dyn Component,
    node: &ViewNode,
) -> Result<Rc<T>, RealizeError> {
    component
        .base()
        .props
        .as_ref()
        .and_then(|props| props.downcast_ref::<Instance>())
        .filter(|binding| binding.kind == node.kind)
        .and_then(|binding| binding.inputs.clone().downcast().ok())
        .ok_or_else(|| {
            RealizeError::new(RealizeErrorKind::InvalidDefinition {
                widget: node.kind.clone(),
                detail: "the component has no matching live inputs".into(),
            })
        })
}

pub(super) fn instance(component: &mut dyn Component) -> Option<&mut Instance> {
    component.base_mut().props.as_mut()?.downcast_mut()
}

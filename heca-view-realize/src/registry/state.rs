//! Serializable inputs for native widgets whose controls expose live signals.

use super::RealizeError;
use heca_grid_ui::Theme;
use heca_reactive::{Scope, Signal, SignalUpdate, signal, with_scope};
use heca_view::ViewNode;
use serde::{Serialize, de::DeserializeOwned};
use std::rc::Rc;

/// A control and its named form reader may be dropped in either order. Both read
/// the same inputs until their last owner goes away; neither retains the widget.
pub(super) struct Inputs<T> {
    scope: Scope,
    pub(super) source: Signal<T>,
}

impl<T: Clone + PartialEq + 'static> Inputs<T> {
    pub(super) fn bind(value: T, widget: &mut dyn heca_grid_ui::Component) -> Rc<Self> {
        let scope = Scope::new();
        let inputs = Rc::new(Self {
            scope,
            source: with_scope(scope, || signal(value)),
        });
        let owner = inputs.clone();
        widget.base_mut().props = Some(heca_grid_ui::props::PropsSlot::of(move |next: &T, _| {
            owner.source.set(next.clone());
        }));
        inputs
    }

    pub(super) fn local<V: 'static>(&self, initial: V) -> Signal<V> {
        with_scope(self.scope, || signal(initial))
    }

    pub(super) fn field(
        self: Rc<Self>,
        forms: &mut crate::FormBindings,
        name: Option<String>,
        read: impl Fn(&Self) -> heca_view::PropValue + 'static,
    ) {
        if let Some(name) = name {
            forms.bind(name, Box::new(move || read(&self)));
        }
    }
}

impl<T> Drop for Inputs<T> {
    fn drop(&mut self) {
        self.scope.dispose();
    }
}

pub(super) fn fields<T: Default + Serialize>() -> Result<Vec<String>, String> {
    let value = serde_json::to_value(T::default()).map_err(|error| error.to_string())?;
    value
        .as_object()
        .map(|fields| fields.keys().cloned().collect())
        .ok_or_else(|| "state inputs must be a named object".into())
}

pub(super) fn read<T: Default + Serialize + DeserializeOwned>(
    node: &ViewNode,
    theme: &Theme,
) -> Result<T, RealizeError> {
    let invalid = |property: &str, detail: String| {
        RealizeError::invalid_property(node.kind.clone(), property, detail)
    };
    let defaults =
        serde_json::to_value(T::default()).map_err(|error| invalid("state", error.to_string()))?;
    let Some(mut fields) = defaults.as_object().cloned() else {
        return Err(invalid("state", "inputs must be a named object".into()));
    };
    for (name, current) in fields.clone() {
        let Some(value) = node.props.get(&name) else {
            continue;
        };
        let mut value = crate::style::prop_to_json(value, theme)
            .ok_or_else(|| invalid(&name, "value cannot be represented".into()))?;
        if current.is_number()
            && let Some(text) = value.as_str()
        {
            value = text
                .parse::<f64>()
                .ok()
                .and_then(serde_json::Number::from_f64)
                .map(serde_json::Value::Number)
                .ok_or_else(|| invalid(&name, "expected a finite number".into()))?;
        }
        fields.insert(name.clone(), value);
        serde_json::from_value::<T>(serde_json::Value::Object(fields.clone()))
            .map_err(|error| invalid(&name, error.to_string()))?;
    }
    serde_json::from_value(serde_json::Value::Object(fields))
        .map_err(|error| invalid("state", error.to_string()))
}

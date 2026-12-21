//! Serializable inputs for native widgets whose controls expose live signals.

use super::RealizeError;
use heca_grid_ui::Theme;
use heca_reactive::{Scope, Signal, signal, with_scope};
use heca_view::ViewNode;
use serde::{Serialize, de::DeserializeOwned};
use std::rc::Rc;

/// A control and its named form reader may be dropped in either order. Both read
/// the same inputs until their last owner goes away; neither retains the widget.
pub(super) struct Inputs<T> {
    scope: Scope,
    pub(super) source: Signal<T>,
}

impl<T: 'static> Inputs<T> {
    pub(super) fn new(value: T) -> Rc<Self> {
        let scope = Scope::new();
        Rc::new(Self {
            scope,
            source: with_scope(scope, || signal(value)),
        })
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

pub(super) struct WriteInputs<T>(pub(super) Box<dyn Fn(T)>);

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

impl<T: Clone + PartialEq + 'static> Inputs<T> {
    /// Keep the source alive exactly as long as its widget or a form reader.
    pub(super) fn bind(
        self: &Rc<Self>,
        cx: &super::RealizeCx<'_>,
        node: &ViewNode,
        widget: &mut dyn heca_grid_ui::Component,
    ) {
        use heca_reactive::SignalUpdate as _;
        let owner = self.clone();
        cx.bind_state(node, widget, move |next: T| owner.source.set(next));
    }

    pub(super) fn property<U: Clone + PartialEq + 'static>(
        &self,
        read: fn(T) -> U,
    ) -> heca_grid_ui::builders::LiveValue<U> {
        use heca_grid_ui::builders::IntoLive as _;
        self.source.into_live().map(read)
    }
}

impl super::WidgetDefinition {
    /// The registered constructor sees typed properties. The registry owns the wire format,
    /// validation, input lifetime and future updates.
    pub(super) fn from_props<T, C>(
        id: heca_view::WidgetId,
        make: fn(&Inputs<T>) -> C,
    ) -> Result<Self, RealizeError>
    where
        T: Default + Clone + PartialEq + Serialize + DeserializeOwned + 'static,
        C: heca_grid_ui::Component + 'static,
    {
        Self::new(id, move |node, cx| {
            let props = Inputs::new(cx.state::<T>(node)?);
            let mut widget = make(&props);
            props.bind(cx, node, &mut widget);
            Ok(widget)
        })
        .state::<T>()
    }
}

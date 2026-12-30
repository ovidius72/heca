//! **A built-in action as the catalog names it, with the arguments it carries** — what a request
//! for it says when all that arrived was the [`WmAction`] a window sent.

use serde_json::Value;

use crate::chrome::{PropMap, PropValue};
use crate::input::WmAction;

/// The name `action` has in the catalog and the arguments it carries, as the same kind of data a
/// script's line would have given.
pub(crate) fn describe(action: &WmAction) -> (String, PropMap) {
    let (variant, fields) = match serde_json::to_value(action) {
        Ok(Value::String(variant)) => (variant, None),
        Ok(Value::Object(map)) if map.len() == 1 => match map.into_iter().next() {
            Some((variant, fields)) => (variant, Some(fields)),
            None => (String::new(), None),
        },
        _ => (String::new(), None),
    };
    let name = super::builtin_name(action.kind()).map_or(variant, str::to_owned);
    let args = match fields {
        Some(Value::Object(fields)) => fields
            .into_iter()
            .filter_map(|(key, value)| Some((key, prop(value)?)))
            .collect(),
        Some(other) => prop(other)
            .map(|value| ("value".to_owned(), value))
            .into_iter()
            .collect(),
        None => PropMap::new(),
    };
    (name, args)
}

/// Read plain JSON properties from an action line, or the tagged form of a typed PropMap.
pub(crate) fn parse_widget_args(input: &str) -> Result<PropMap, String> {
    if let Ok(typed) = serde_json::from_str::<PropMap>(input) {
        return Ok(typed);
    }
    let fields = serde_json::from_str::<serde_json::Map<String, Value>>(input)
        .map_err(|error| format!("invalid widget arguments: {error}"))?;
    fields
        .into_iter()
        .map(|(name, value)| {
            let value =
                prop(value).ok_or_else(|| format!("widget argument {name} cannot be null"))?;
            Ok((name, value))
        })
        .collect()
}

fn prop(value: Value) -> Option<PropValue> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(flag) => PropValue::Bool(flag),
        Value::Number(number) => match (number.as_u64(), number.as_i64()) {
            (Some(id), _) => crate::args::unsigned(id),
            (_, Some(n)) => PropValue::Int(n),
            _ => PropValue::Float(number.as_f64().unwrap_or_default()),
        },
        Value::String(text) => PropValue::Text(text),
        Value::Array(items) => PropValue::List(items.into_iter().filter_map(prop).collect()),
        Value::Object(fields) => PropValue::Map(
            fields
                .into_iter()
                .filter_map(|(key, value)| Some((key, prop(value)?)))
                .collect(),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_arguments_keep_unsigned_ids() {
        let args = parse_widget_args(r#"{"data":{"ids":[9223372036854775807,9223372036854775808,18446744073709551615],"service":"00042"}}"#).unwrap();
        let PropValue::Map(data) = &args["data"] else {
            panic!("expected map")
        };
        assert_eq!(
            data["ids"],
            PropValue::List(vec![
                PropValue::Int(i64::MAX),
                PropValue::Text("9223372036854775808".into()),
                PropValue::Text(u64::MAX.to_string()),
            ])
        );
        assert_eq!(data["service"].as_text(), Some("00042"));
        let (_, fields) = describe(&WmAction::FocusPane {
            pane_id: heca_core::layout::PaneId(u64::MAX),
        });
        assert_eq!(fields["pane_id"], PropValue::Text(u64::MAX.to_string()));
    }

    #[test]
    fn a_unit_action_has_its_catalog_name_and_no_arguments() {
        let (name, args) = describe(&WmAction::SplitHorizontal);
        assert_eq!(name, "split_horizontal");
        assert!(args.is_empty());
    }

    #[test]
    fn a_parameterized_action_carries_its_fields_as_arguments() {
        let (name, args) = describe(&WmAction::FocusPane {
            pane_id: heca_core::layout::PaneId(7),
        });
        assert_eq!(
            name,
            crate::actions::builtin_name(
                WmAction::FocusPane {
                    pane_id: heca_core::layout::PaneId(7)
                }
                .kind()
            )
            .unwrap()
        );
        assert_eq!(args.get("pane_id"), Some(&PropValue::Int(7)));
    }
}

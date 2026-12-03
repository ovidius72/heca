//! **A measure that differs by a widget's size variant** — one grid step for each of `caption`,
//! `small`, `normal`, `large` and `header`, so a smaller control takes a smaller step instead of a
//! fraction of one, and nothing lands off the grid.

use serde::{Deserialize, Serialize};

/// **One measure per size variant.** A theme writes one value for all of them, or a table:
///
/// ```toml
/// [widgets.button]
/// base_padding = "md"                                  # every variant
/// base_padding = { small = "xs", normal = "sm", large = "md" }   # a variant left out takes `normal`
/// ```
///
/// A widget reads the one for its own variant (`self.base.sized(&metrics().button.base_padding)`)
/// and never multiplies it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct BySize<T> {
    /// Supporting text: a line of metadata.
    pub caption: T,
    /// A compact control.
    pub small: T,
    /// The default.
    pub normal: T,
    /// A roomy control.
    pub large: T,
    /// An emphasised header control in a tight cluster.
    pub header: T,
}

impl<T: Copy> BySize<T> {
    /// The same measure for every variant.
    pub const fn all(value: T) -> Self {
        Self {
            caption: value,
            small: value,
            normal: value,
            large: value,
            header: value,
        }
    }

    /// A measure for each variant, in the order caption, small, normal, large, header.
    pub const fn each(caption: T, small: T, normal: T, large: T, header: T) -> Self {
        Self {
            caption,
            small,
            normal,
            large,
            header,
        }
    }
}

impl<T: Copy + super::tokens::ThemeValue> super::tokens::ThemeValue for BySize<T> {
    /// Each variant's value the theme-file way.
    fn from_theme<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let read = BySize::<super::tokens::FromTheme<T>>::deserialize(d)?;
        Ok(BySize {
            caption: read.caption.0,
            small: read.small.0,
            normal: read.normal.0,
            large: read.large.0,
            header: read.header.0,
        })
    }
}

/// The variants a size table names, read before the missing ones take `normal`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Each<T> {
    caption: Option<T>,
    small: Option<T>,
    normal: Option<T>,
    large: Option<T>,
    header: Option<T>,
}

/// **One value is every variant; a table names some, and the rest take `normal`.** Told apart by
/// the shape written, so a value that is wrong is told by the value's own reader — `"md"` is said
/// to be no step, not lost behind "matched no variant".
impl<'de, T: Copy + Deserialize<'de>> Deserialize<'de> for BySize<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::{IntoDeserializer, value::MapAccessDeserializer};

        struct Shape<T>(std::marker::PhantomData<T>);

        impl<'de, T: Copy + Deserialize<'de>> serde::de::Visitor<'de> for Shape<T> {
            type Value = BySize<T>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("one value, or a table of size variants")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                map: A,
            ) -> Result<Self::Value, A::Error> {
                let each = Each::<T>::deserialize(MapAccessDeserializer::new(map))?;
                let base = each
                    .normal
                    .or(each.large)
                    .or(each.small)
                    .or(each.caption)
                    .or(each.header)
                    .ok_or_else(|| serde::de::Error::custom("a size table names no variant"))?;
                Ok(BySize {
                    caption: each.caption.unwrap_or(base),
                    small: each.small.unwrap_or(base),
                    normal: base,
                    large: each.large.unwrap_or(base),
                    header: each.header.unwrap_or(base),
                })
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                T::deserialize(v.into_deserializer()).map(BySize::all)
            }
            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                T::deserialize(v.into_deserializer()).map(BySize::all)
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
                T::deserialize(v.into_deserializer()).map(BySize::all)
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
                T::deserialize(v.into_deserializer()).map(BySize::all)
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
                T::deserialize(v.into_deserializer()).map(BySize::all)
            }
            fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Self::Value, E> {
                T::deserialize(v.into_deserializer()).map(BySize::all)
            }
        }

        deserializer.deserialize_any(Shape(std::marker::PhantomData))
    }
}

/// Read by name at no size, a measure per variant is its `normal` one; read at a widget's size
/// ([`Measure::px_by_size`](super::widgets::Measure::px_by_size)), it is that size's.
impl<T: super::widgets::Measure> super::widgets::Measure for BySize<T> {
    fn number(&self) -> Option<f32> {
        self.normal.number()
    }
    fn px(&self, font_px: f32, theme: &super::Theme) -> Option<f32> {
        self.normal.px(font_px, theme)
    }
    /// Each variant's own value — what a widget laid out at that size reads.
    fn px_by_size(&self, font_px: f32, theme: &super::Theme) -> Option<BySize<f32>> {
        let px = |value: &T| value.px(font_px, theme);
        Some(BySize::each(
            px(&self.caption)?,
            px(&self.small)?,
            px(&self.normal)?,
            px(&self.large)?,
            px(&self.header)?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::BySize;
    use crate::{Space, Spacing};

    #[derive(Debug, serde::Deserialize)]
    struct Held {
        pad: BySize<Space>,
    }

    /// **One value is every variant; a table names some, and the rest take `normal`.**
    #[test]
    fn a_theme_writes_one_value_or_a_table() {
        let one: Held = toml::from_str("pad = \"3\"").expect("one");
        assert_eq!(one.pad, BySize::all(Space::Step(Spacing::S3)));
        let table: Held =
            toml::from_str("pad = { small = \"1\", normal = \"2\" }").expect("a table");
        assert_eq!(table.pad.small, Space::Step(Spacing::S1));
        assert_eq!(table.pad.large, Space::Step(Spacing::S2));
    }

    /// **A value that names no step is told by the value's own reader**, in one value and in a
    /// table alike.
    #[test]
    fn a_wrong_value_is_told_as_itself() {
        for text in ["pad = \"md\"", "pad = { small = \"md\" }"] {
            let told = toml::from_str::<Held>(text)
                .expect_err("`md` is no step")
                .to_string();
            assert!(told.contains("a step ("), "{text}: {told}");
        }
    }
}

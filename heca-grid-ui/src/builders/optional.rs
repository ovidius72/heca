//! **A property that is only sometimes set, written with no branch round it** — what a builder
//! that takes an `Option` takes.

use crate::style::{Fill, Space, Spacing, ThemeFill};
use heca_theme::{Color, TextSize, TextToken};

/// **What a builder takes when its property may be left unset**: the value, anything that becomes
/// it, or an `Option` of either. `None` leaves the widget as it was, so a property a caller only
/// sometimes has is passed straight through:
///
/// ```ignore
/// Label::new(name).color(own_colour)        // Option<Color>: unset, it inherits
/// Pane::new().background(look.fill())       // Option<Color>: a tiled pane has none
/// ```
///
/// Static data brings a `T` (`#[prop]` reads it as it reads `Into<T>`).
pub trait IntoOption<T> {
    /// The value, or `None` to leave the widget as it was.
    fn into_option(self) -> Option<T>;
}

/// `IntoOption<$target>` for each source that converts into it, and for an `Option` of each.
macro_rules! into_option {
    ($target:ty: $($source:ty),*) => {$(
        impl IntoOption<$target> for $source {
            fn into_option(self) -> Option<$target> {
                Some(self.into())
            }
        }
        impl IntoOption<$target> for Option<$source> {
            fn into_option(self) -> Option<$target> {
                self.map(Into::into)
            }
        }
    )*};
}

into_option!(Fill: Fill, Color, ThemeFill);
// A font size: a text step or a theme measure by name — never a bare number.
into_option!(TextToken: TextToken, TextSize, &str, &String);
// A measure: a step of the theme's rhythm or a `Space` — never a bare number.
into_option!(Space: Space, Spacing);

impl<V: Into<Option<Color>>> IntoOption<Color> for V {
    fn into_option(self) -> Option<Color> {
        self.into()
    }
}

impl<V: super::IntoName> IntoOption<String> for V {
    fn into_option(self) -> Option<String> {
        self.into_name()
    }
}

impl<V: super::IntoNames> IntoOption<Vec<String>> for V {
    fn into_option(self) -> Option<Vec<String>> {
        self.into_names()
    }
}

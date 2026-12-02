//! **Builder-method traits**: each says one kind of thing about a widget, and the type system keeps
//! the ones that only fit some widgets on those widgets.
//!
//! - [`LayoutExt`] — arrangement; for any container, including layout-only `Flex`.
//! - [`StyleExt`] — visual decoration; for **surface** components only (`Surface`, `Card`,
//!   `Button`). Deliberately *not* implemented for `Flex`, so a pure layout container cannot be
//!   turned into a styled surface.
//! - [`Parent`] — holds children; a `Label` has no `.child()`.
//! - [`PlaceExt`] — where an item goes in the grid that holds it; boxed subtrees too.
//! - What **every** widget gets, one trait per subject, each implemented for every [`Component`]
//!   so nothing opts in: [`EventExt`] (what happens to it), [`DragExt`] (what it does in a drag),
//!   [`MenuExt`] (its right-click menu), [`TooltipExt`], [`HintExt`] (its pick letter),
//!   [`IdentityExt`] (who it is), [`PresenceExt`] (whether and how it is there) and [`ToneExt`]
//!   (its hue). The prelude brings them all.
//!
//! Default methods mutate `base_mut().style`, so a widget opts into a set of builders just by
//! writing `impl LayoutExt for MyWidget {}` (zero boilerplate).
//!
//! [`Component`]: crate::component::Component

mod bound;
mod children;
mod drag;
mod events;
mod flash;
mod focus;
mod hint;
mod identity;
mod layout;
mod live_value;
mod menu;
mod open;
mod place;
mod presence;
mod style;
#[cfg(test)]
mod tests;
mod text_value;
mod tone;
mod tooltip;

pub(crate) use bound::{Bound, apply as apply_bound, apply_tree as apply_bound_tree};
pub use bound::{BoundChildren, MapChildren};
pub use children::{IntoChildren, IntoComponent, IntoContextMenu, Parent};
pub use drag::DragExt;
pub use events::{EventExt, listen, listen_to_dispatch};
pub use flash::FlashExt;
pub use focus::FocusExt;
pub use hint::HintExt;
pub use identity::{IdentityExt, IntoName, IntoNames};
pub use layout::LayoutExt;
pub use live_value::{
    IntoBadgeVariantValue, IntoCountValue, IntoDotStripValue, IntoFontWeightValue, IntoGlyphValue,
    IntoLengthValue, IntoMarks, IntoNumberValue, IntoPictureValue, IntoSizeVariantValue,
    IntoSpaceValue, IntoStatusValue, IntoSuggestions, IntoToneValue, LiveOf, LiveValue,
};
pub(crate) use live_value::{
    SizeField, apply_font_scale_value, apply_size_values, apply_size_variant_value, set_font_scale,
    set_font_size, set_gap, set_size, set_size_variant,
};
pub use menu::MenuExt;
pub use open::{IntoOpen, Open};
pub use place::PlaceExt;
pub use presence::{BoolValue, IntoBoolValue, PresenceExt};
pub use style::StyleExt;
pub use text_value::{IntoTextValue, TextValue};
pub use tone::ToneExt;
pub use tooltip::TooltipExt;

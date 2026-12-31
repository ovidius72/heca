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
//! [`LayoutExt`] (where it sits and how big it is) is one of them too. [`StyleExt`] (decoration) is
//! the one a widget opts into, because only a surface is decorated: `impl StyleExt for MyPanel {}`.
//!
//! [`Component`]: crate::component::Component

mod bound;
mod children;
mod controlled;
mod drag;
mod events;
mod flash;
mod focus;
mod hint;
mod identity;
mod layout;
pub(crate) mod live_option;
mod live_value;
mod menu;
mod open;
mod optional;
mod place;
mod placement;
mod presence;
mod style;
#[cfg(test)]
mod tests;
mod tone;
mod tooltip;

pub(crate) use bound::{
    Bound, apply as apply_bound, apply_tree as apply_bound_tree, settle_children,
};
pub use bound::{BoundChildren, MapChildren};
pub use children::{IntoChildren, IntoComponent, IntoContextMenu, Parent};
pub(crate) use controlled::{Controlled, retain_value};
pub use drag::DragExt;
#[doc(hidden)]
pub use events::bind_view_events;
pub use events::{EventExt, listen, listen_to_dispatch};
pub(crate) use events::{listen_owned, release_owned};
pub use flash::FlashExt;
pub use focus::FocusExt;
pub use hint::HintExt;
pub use identity::{IdentityExt, IntoName, IntoNames};
pub use layout::{AsWidget, LayoutExt, LayoutTarget};
pub use live_value::{IntoLive, LiveValue};
pub(crate) use live_value::{
    LayoutField, LayoutValue, SizeField, SpaceField, apply_size_values, apply_size_variant_value,
    set_font_size, set_layout_value, set_size, set_size_variant, set_space, unfollow_space,
};
pub use menu::MenuExt;
pub(crate) use open::OpenDriver;
pub use open::{IntoOpen, Open};
pub use optional::IntoOption;
pub use place::PlaceExt;
#[doc(hidden)]
pub use placement::RectLength;
pub(crate) use placement::clear_rect;
pub use presence::PresenceExt;
pub use style::StyleExt;
pub use tone::{IntoAccent, ToneExt};
pub use tooltip::TooltipExt;

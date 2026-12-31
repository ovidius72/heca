//! **Which properties of a [`Style`] its author wrote** — CSS's specified value against the
//! initial one. A property written with the value it already had is written all the same: an
//! author who says `.width(Length::Auto)` on a component means `auto`, over whatever the
//! component's own tree said.
//!
//! Every builder records what it writes ([`StyleField`]); the record travels with the style. Two
//! things read it: a `View` placed with properties of its own, which are laid on the element its
//! `render()` returns ([`Style::lay_written_on`]), and the check that a
//! [`Display::Contents`](super::Display::Contents) widget was given no box.

use super::Style;
use crate::component::Component;

/// **The right to write a widget's authored style** — only this library's builders can make one,
/// and each records what it writes. A [`Component`] that keeps its authored style elsewhere (a
/// dialog's panel) overrides [`Component::authored_style_mut`], which takes one, and nothing
/// outside the library can call it: a property written past a builder would be a property nobody
/// knows was written. A description writes through [`author_described`].
///
/// ```compile_fail,E0423
/// use heca_grid_ui::{Component, Flex, style::Authoring};
/// let mut row = Flex::row();
/// row.authored_style_mut(Authoring(())).layout.width = 100.0.into(); // only a builder writes it
/// ```
pub struct Authoring(());

/// **The style `c`'s author writes, recording `fields` as written** — the one door every builder
/// writes through.
///
/// Two properties are recorded on the widget's own box instead, whatever style a component hands
/// its author: its [`accent`](crate::builders::ToneExt::accent), inherited by everything it paints,
/// and its grid placement ([`PlaceExt`](crate::builders::PlaceExt), on its placement base), the
/// cell it takes in its parent. Both belong to the box the parent holds, not to a part inside it.
pub(crate) fn authored_mut<'a, C: Component + ?Sized>(
    c: &'a mut C,
    fields: &[StyleField],
) -> &'a mut Style {
    c.authored_style_mut(Authoring(())).author(fields)
}

/// **The style `c`'s author writes, for a write that records itself** — a followed value written
/// again with what it follows (recorded when it was given), or a `View`'s properties laid on its
/// root ([`Style::lay_written_on`] marks each).
pub(crate) fn authored_rewritten<C: Component + ?Sized>(c: &mut C) -> &mut Style {
    c.authored_style_mut(Authoring(()))
}

/// **A description's properties, written by name** — the description's builder writes them into
/// the style and returns the name of each it took; each is recorded as written, so it is laid on a
/// `View`'s root and checked against a widget with no box like a builder's. A name that is no
/// property is ignored, and a value the builder rejected is not returned, so it is not written.
pub fn author_described<N: AsRef<str>>(
    c: &mut dyn Component,
    write: impl FnOnce(&mut Style) -> Vec<N>,
) {
    let style = c.authored_style_mut(Authoring(()));
    for name in write(style) {
        if let Some(field) = StyleField::named(name.as_ref()) {
            style.written.mark(field);
        }
    }
}

/// The one list: each property a builder writes, the half of [`Style`] it is in, and its name as a
/// description writes it. A property added to [`Layout`](super::Layout) or
/// [`Visual`](super::Visual) that an author may write is added here once.
///
/// One property is not one field, so it is written out here: the size variant (`size`), whose
/// value is [`size`](super::Layout::size) only while [`size_explicit`](super::Layout::size_explicit)
/// says it was chosen — every other node's `size` is the one it inherited at layout.
macro_rules! style_fields {
    ($($field:ident: $half:ident . $name:ident, box: $boxed:literal;)*) => {
        /// **One property an author writes** — see the [module](self).
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum StyleField {
            $($field,)*
            Size,
        }

        impl StyleField {
            const ALL: &[Self] = &[$(Self::$field,)* Self::Size];

            /// The property a description writes under `name`.
            pub(crate) fn named(name: &str) -> Option<Self> {
                match name {
                    $(stringify!($name) => Some(Self::$field),)*
                    "size" => Some(Self::Size),
                    _ => None,
                }
            }

            /// Its name, as a description writes it and as a defect names it.
            pub(crate) fn name(self) -> &'static str {
                match self {
                    $(Self::$field => stringify!($name),)*
                    Self::Size => "size",
                }
            }

            /// Whether it is about the widget's own box — what a widget with no box ignores.
            fn about_the_box(self) -> bool {
                match self {
                    $(Self::$field => $boxed,)*
                    Self::Size => false,
                }
            }

            fn differs(self, a: &Style, b: &Style) -> bool {
                match self {
                    $(Self::$field => a.$half.$name != b.$half.$name,)*
                    Self::Size => a.layout.chosen_size() != b.layout.chosen_size(),
                }
            }

            fn copy(self, from: &Style, to: &mut Style) {
                match self {
                    $(Self::$field => to.$half.$name = from.$half.$name,)*
                    Self::Size => {
                        to.layout.size = from.layout.size;
                        to.layout.size_explicit = from.layout.size_explicit;
                    }
                }
            }
        }
    };
}

style_fields! {
    Display: layout.display, box: false;
    Direction: layout.direction, box: true;
    Justify: layout.justify, box: true;
    Align: layout.align, box: true;
    AlignSelf: layout.align_self, box: true;
    JustifyItems: layout.justify_items, box: true;
    JustifySelf: layout.justify_self, box: true;
    Gap: layout.gap, box: true;
    Margin: layout.margin, box: true;
    MarginX: layout.margin_x, box: true;
    MarginY: layout.margin_y, box: true;
    MarginLeft: layout.margin_left, box: true;
    MarginRight: layout.margin_right, box: true;
    MarginTop: layout.margin_top, box: true;
    MarginBottom: layout.margin_bottom, box: true;
    Padding: layout.padding, box: true;
    PaddingX: layout.padding_x, box: true;
    PaddingY: layout.padding_y, box: true;
    PaddingLeft: layout.padding_left, box: true;
    PaddingRight: layout.padding_right, box: true;
    PaddingTop: layout.padding_top, box: true;
    PaddingBottom: layout.padding_bottom, box: true;
    Width: layout.width, box: true;
    Height: layout.height, box: true;
    MinWidth: layout.min_width, box: true;
    MinHeight: layout.min_height, box: true;
    MaxWidth: layout.max_width, box: true;
    MaxHeight: layout.max_height, box: true;
    AspectRatio: layout.aspect_ratio, box: true;
    MinWidthToHeight: layout.min_width_to_height, box: true;
    FlexGrow: layout.flex_grow, box: true;
    Flex: layout.flex, box: true;
    Order: layout.order, box: true;
    FlexShrink: layout.flex_shrink, box: true;
    FlexBasis: layout.flex_basis, box: true;
    Wrap: layout.wrap, box: true;
    GridCell: layout.grid_cell, box: true;
    Placement: layout.placement, box: true;
    Fixed: layout.fixed, box: true;
    OverflowX: layout.overflow_x, box: true;
    OverflowY: layout.overflow_y, box: true;
    Fill: visual.fill, box: true;
    FillTheme: visual.fill_theme, box: true;
    Border: visual.border, box: true;
    Glow: visual.glow, box: true;
    Accent: visual.accent, box: false;
    AccentTone: visual.accent_tone, box: false;
    Radius: visual.radius, box: false;
    FontSize: visual.font_size, box: false;
    TextSize: visual.text_size, box: false;
}

impl StyleField {
    /// **The shorthand that writes this side too** — CSS `padding` writes `padding-left`.
    fn shorthand(self) -> Option<Self> {
        match self {
            Self::PaddingX
            | Self::PaddingY
            | Self::PaddingLeft
            | Self::PaddingRight
            | Self::PaddingTop
            | Self::PaddingBottom => Some(Self::Padding),
            Self::MarginX
            | Self::MarginY
            | Self::MarginLeft
            | Self::MarginRight
            | Self::MarginTop
            | Self::MarginBottom => Some(Self::Margin),
            _ => None,
        }
    }
}

/// **The properties of one style its author wrote**, one bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Written(u64);

const _: () = assert!(StyleField::ALL.len() <= u64::BITS as usize);

/// **What was written on a widget with no box of its own and last said to do nothing** — its box
/// properties, and its grid area when a grid holds it — so each is said once, when it is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ignored {
    pub(crate) fields: Written,
    pub(crate) area: bool,
}

impl Written {
    fn bit(field: StyleField) -> u64 {
        1 << field as u8
    }

    pub(crate) fn mark(&mut self, field: StyleField) {
        self.0 |= Self::bit(field);
    }

    fn set(&mut self, field: StyleField, written: bool) {
        if written {
            self.mark(field);
        } else {
            self.0 &= !Self::bit(field);
        }
    }

    pub(crate) fn contains(self, field: StyleField) -> bool {
        self.0 & Self::bit(field) != 0
    }

    /// What is written here and not in `other`.
    pub(crate) fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    fn fields(self) -> impl Iterator<Item = StyleField> {
        StyleField::ALL
            .iter()
            .copied()
            .filter(move |&field| self.contains(field))
    }

    /// The names of the properties written, as a builder spells them — a shorthand once, not each
    /// side it writes with it.
    pub(crate) fn names(self) -> impl Iterator<Item = &'static str> {
        self.fields()
            .filter(move |field| !field.shorthand().is_some_and(|it| self.contains(it)))
            .map(StyleField::name)
    }
}

impl Style {
    /// **Its author wrote `fields`, through the style returned** — the one door every builder
    /// writes a property through, so what was written is known whatever value it was given.
    pub(crate) fn author(&mut self, fields: &[StyleField]) -> &mut Self {
        for &field in fields {
            self.written.mark(field);
        }
        self
    }

    /// **Lay what its author wrote on `target`**, property by property: each property written here
    /// replaces `target`'s, every other one keeps `target`'s value. How a `View`'s properties,
    /// written where it is placed, reach the element its `render()` returns, as CSS's inline style
    /// reaches the element it is written on.
    pub(crate) fn lay_written_on(&self, target: &mut Self) {
        for field in self.written.fields() {
            field.copy(self, target);
            target.written.mark(field);
        }
    }

    /// **Lay what its author wrote on `target`, keeping beneath it what `target` held** — as
    /// [`lay_written_on`](Self::lay_written_on), with `under` keeping `target`'s own value of each
    /// property laid there, so one laid before and not now is `target`'s own again.
    pub(crate) fn lay_written_over(&self, target: &mut Self, under: &mut Underlay) {
        for field in under.laid.without(self.written).fields() {
            field.copy(&under.own, target);
            target.written.set(field, under.own.written.contains(field));
        }
        for field in self.written.without(under.laid).fields() {
            field.copy(target, &mut under.own);
            under.own.written.set(field, target.written.contains(field));
        }
        under.laid = self.written;
        self.lay_written_on(target);
    }

    /// **Every property written on it, by its record or by value** — each one recorded, and each
    /// one whose value is not `initial`'s: a property written straight on a style, past a builder
    /// (a holder seating a surface, a host sizing what it placed), is written all the same.
    pub(crate) fn written_against(mut self, initial: &Self) -> Self {
        for &field in StyleField::ALL {
            if field.differs(&self, initial) {
                self.written.mark(field);
            }
        }
        self
    }

    /// The properties about its own box its author wrote — what a widget with no box ignores.
    pub(crate) fn written_box(&self) -> Written {
        let mut about_the_box = Written::default();
        for field in self.written.fields().filter(|field| field.about_the_box()) {
            about_the_box.mark(field);
        }
        about_the_box
    }
}

/// **What a `View`'s root holds beneath what was laid on it** — its own value of each property a
/// `View` was given where it is placed, and its own grid area. A property no longer given there is
/// the root's own again with nothing rendered: a render would lose the root's private, unkeyed
/// state, and `render()` runs only when the `View` is handed new properties.
#[derive(Clone, Debug, Default)]
pub(crate) struct Underlay {
    own: Style,
    laid: Written,
    own_area: Option<Option<String>>,
}

impl Underlay {
    /// **Lay `given` on `area`**, keeping `area`'s own beneath it; `None` gives the own one back.
    pub(crate) fn lay_area(&mut self, given: Option<&String>, area: &mut Option<String>) {
        match (given, self.own_area.take()) {
            (Some(given), own) => {
                self.own_area = Some(own.unwrap_or_else(|| area.clone()));
                if area.as_ref() != Some(given) {
                    *area = Some(given.clone());
                }
            }
            (None, Some(own)) => *area = own,
            (None, None) => {}
        }
    }
}

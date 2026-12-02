//! **A value a builder takes fixed or live** — the one shape behind `.hidden(..)`, `.visible(..)`
//! and `Icon::glyph(..)`: a value given once, or a function read again whenever a signal it read
//! changes. Written once here, so no builder follows a value its own way.

use crate::reactive::{Signal, SignalGet, SignalUpdate};
use std::rc::Rc;

/// **A `T` that may change**: fixed, or read again whenever a signal it read changes.
pub struct LiveValue<T>(Source<T>);

enum Source<T> {
    Fixed(T),
    Live(Rc<dyn Fn() -> T>),
}

impl<T: Clone> Clone for LiveValue<T> {
    fn clone(&self) -> Self {
        Self(match &self.0 {
            Source::Fixed(value) => Source::Fixed(value.clone()),
            Source::Live(read) => Source::Live(read.clone()),
        })
    }
}

impl<T: Clone + PartialEq + 'static> LiveValue<T> {
    /// This value, for good.
    pub fn fixed(value: T) -> Self {
        Self(Source::Fixed(value))
    }

    /// The value `read` gives, read again whenever a signal it reads changes.
    pub fn live(read: impl Fn() -> T + 'static) -> Self {
        Self(Source::Live(Rc::new(read)))
    }

    /// The value now — tracked, when read inside an effect.
    pub(crate) fn now(&self) -> T {
        match &self.0 {
            Source::Fixed(value) => value.clone(),
            Source::Live(read) => read(),
        }
    }

    /// The value now, read without subscribing whoever is asking.
    pub(crate) fn now_untracked(&self) -> T {
        match &self.0 {
            Source::Fixed(value) => value.clone(),
            Source::Live(read) => crate::reactive::untrack(|| read()),
        }
    }

    /// Whether it can change, so there is something to follow.
    pub(crate) fn changes(&self) -> bool {
        matches!(self.0, Source::Live(_))
    }

    /// **Show it in `target`, and draw the widget again whenever `target` changes** — for a value
    /// that changes how the widget looks, never its size (a glyph in a box of fixed size, a tone).
    /// The guarantee every live-value builder gives: whoever writes the value, the widget repaints.
    pub(crate) fn paint_in(self, target: Signal<T>, base: &mut crate::component::Base) {
        base.repaint_on(target);
        self.show_in(target);
    }

    /// **Show it in `target`, and measure and draw the widget again whenever `target` changes** —
    /// for a value its size depends on (a count of items, a text).
    pub(crate) fn layout_in(self, target: Signal<T>, base: &mut crate::component::Base) {
        base.relayout_on(target);
        self.show_in(target);
    }

    /// **Keep `target` equal to this value**: written now, and again whenever a live value
    /// changes. Writing the first value is part of building the widget and asks for nothing; a
    /// later change asks for the frame that shows it. Equal values are not written again.
    pub(crate) fn show_in(self, target: Signal<T>) {
        match self.0 {
            Source::Fixed(value) => {
                if target.get_untracked() != value {
                    target.set(value);
                }
            }
            Source::Live(read) => {
                crate::reactive::create_effect(move |built: Option<()>| {
                    let value = read();
                    if target.get_untracked() != value {
                        target.set(value);
                        if built.is_some() {
                            crate::component::request_frame();
                        }
                    }
                });
            }
        }
    }
}

/// **What `Icon::glyph(..)` takes**: a [`Glyph`](crate::widgets::Glyph), a `Signal<Glyph>`, a
/// `Memo<Glyph>` or a function returning one.
pub trait IntoGlyphValue {
    /// The glyph to show, and follow when it can change.
    fn into_glyph_value(self) -> LiveValue<crate::widgets::Glyph>;
}

impl IntoGlyphValue for crate::widgets::Glyph {
    fn into_glyph_value(self) -> LiveValue<crate::widgets::Glyph> {
        LiveValue::fixed(self)
    }
}

impl<F: Fn() -> crate::widgets::Glyph + 'static> IntoGlyphValue for F {
    fn into_glyph_value(self) -> LiveValue<crate::widgets::Glyph> {
        LiveValue::live(self)
    }
}

impl IntoGlyphValue for Signal<crate::widgets::Glyph> {
    fn into_glyph_value(self) -> LiveValue<crate::widgets::Glyph> {
        LiveValue::live(move || self.get())
    }
}

impl IntoGlyphValue for crate::reactive::Memo<crate::widgets::Glyph> {
    fn into_glyph_value(self) -> LiveValue<crate::widgets::Glyph> {
        LiveValue::live(move || self.get())
    }
}

/// **What [`DotStrip::state`](crate::widgets::DotStrip::state) takes**: a
/// [`DotStripState`](crate::widgets::DotStripState), a `Signal` or `Memo` of one, or a function
/// returning one.
pub trait IntoDotStripValue {
    /// The state to show, and follow when it can change.
    fn into_dot_strip_value(self) -> LiveValue<crate::widgets::DotStripState>;
}

impl IntoDotStripValue for crate::widgets::DotStripState {
    fn into_dot_strip_value(self) -> LiveValue<crate::widgets::DotStripState> {
        LiveValue::fixed(self)
    }
}

impl<F: Fn() -> crate::widgets::DotStripState + 'static> IntoDotStripValue for F {
    fn into_dot_strip_value(self) -> LiveValue<crate::widgets::DotStripState> {
        LiveValue::live(self)
    }
}

impl IntoDotStripValue for Signal<crate::widgets::DotStripState> {
    fn into_dot_strip_value(self) -> LiveValue<crate::widgets::DotStripState> {
        LiveValue::live(move || self.get())
    }
}

impl IntoDotStripValue for crate::reactive::Memo<crate::widgets::DotStripState> {
    fn into_dot_strip_value(self) -> LiveValue<crate::widgets::DotStripState> {
        LiveValue::live(move || self.get())
    }
}

/// **What [`Input::suggest`](crate::widgets::Input::suggest) takes as its items** — a fixed list, or one
/// that changes (a `Signal`, a `Memo`, a function reading signals), followed while the list is
/// open.
pub trait IntoSuggestions<T> {
    /// The items, read again whenever a signal they read changes.
    fn into_suggestions(self) -> std::rc::Rc<dyn Fn() -> Vec<T>>;
}

impl<T: Clone + 'static> IntoSuggestions<T> for Vec<T> {
    fn into_suggestions(self) -> std::rc::Rc<dyn Fn() -> Vec<T>> {
        std::rc::Rc::new(move || self.clone())
    }
}

impl<T: Clone + 'static> IntoSuggestions<T> for Signal<Vec<T>> {
    fn into_suggestions(self) -> std::rc::Rc<dyn Fn() -> Vec<T>> {
        std::rc::Rc::new(move || self.get())
    }
}

impl<T: Clone + PartialEq + 'static> IntoSuggestions<T> for crate::reactive::Memo<Vec<T>> {
    fn into_suggestions(self) -> std::rc::Rc<dyn Fn() -> Vec<T>> {
        std::rc::Rc::new(move || self.get())
    }
}

impl<T, F: Fn() -> Vec<T> + 'static> IntoSuggestions<T> for F {
    fn into_suggestions(self) -> std::rc::Rc<dyn Fn() -> Vec<T>> {
        std::rc::Rc::new(self)
    }
}

/// **What `Avatar::ring(..)` takes** — a tone, fixed (`Tone::Warning`, or `None` for no ring) or
/// live (a `Signal<Option<Tone>>`, a `Memo`), followed in place.
pub trait IntoToneValue {
    /// The tone to show, and follow when it can change.
    fn into_tone_value(self) -> LiveValue<Option<crate::Tone>>;
}

impl IntoToneValue for crate::Tone {
    fn into_tone_value(self) -> LiveValue<Option<crate::Tone>> {
        LiveValue::fixed(Some(self))
    }
}

impl IntoToneValue for Option<crate::Tone> {
    fn into_tone_value(self) -> LiveValue<Option<crate::Tone>> {
        LiveValue::fixed(self)
    }
}

impl IntoToneValue for Signal<Option<crate::Tone>> {
    fn into_tone_value(self) -> LiveValue<Option<crate::Tone>> {
        LiveValue::live(move || self.get())
    }
}

impl<F: Fn() -> Option<crate::Tone> + 'static> IntoToneValue for F {
    fn into_tone_value(self) -> LiveValue<Option<crate::Tone>> {
        LiveValue::live(self)
    }
}

impl IntoToneValue for crate::reactive::Memo<Option<crate::Tone>> {
    fn into_tone_value(self) -> LiveValue<Option<crate::Tone>> {
        LiveValue::live(move || self.get())
    }
}

/// **The value a "fixed or live" trait stands for** — what a description, which can only bring a
/// fixed value, brings for a builder taking one. `#[prop]` reads it, so a new trait made with
/// `live_value_of!` is authorable with nothing added to the macro.
pub trait LiveOf {
    /// The fixed value.
    type Fixed;
}

/// **Declare what a builder of `$ty` takes** — the value, or one that changes: a `Signal`, a
/// `Memo` or a function reading signals, followed in place. One trait per type, because Rust cannot
/// tell "a function returning `T`" from "a `T`" in one blanket; written once here, so every such
/// trait has the same four doors.
macro_rules! live_value_of {
    ($(#[$doc:meta])* $trait:ident, $method:ident, $ty:ty) => {
        $(#[$doc])*
        pub trait $trait {
            /// The value, and follow it when it can change.
            fn $method(self) -> LiveValue<$ty>
            where
                Self: Sized;
        }

        // What a description brings for it: the fixed value, by name (`#[prop]` reads this).
        impl LiveOf for dyn $trait {
            type Fixed = $ty;
        }

        impl $trait for $ty {
            fn $method(self) -> LiveValue<$ty> {
                LiveValue::fixed(self)
            }
        }

        impl $trait for Signal<$ty> {
            fn $method(self) -> LiveValue<$ty> {
                LiveValue::live(move || self.get())
            }
        }

        impl $trait for crate::reactive::Memo<$ty> {
            fn $method(self) -> LiveValue<$ty> {
                LiveValue::live(move || self.get())
            }
        }

        impl<F: Fn() -> $ty + 'static> $trait for F {
            fn $method(self) -> LiveValue<$ty> {
                LiveValue::live(self)
            }
        }
    };
}

live_value_of!(
    /// **What `StatusDot::status(..)` takes** — a [`DotStatus`](crate::DotStatus), fixed or live.
    IntoStatusValue,
    into_status_value,
    crate::DotStatus
);

live_value_of!(
    /// **What a number builder takes** (`ScrollBar::scroll_top(..)`) — an `f32`, fixed or live.
    IntoNumberValue,
    into_number_value,
    f32
);

impl IntoNumberValue for f64 {
    /// Rust reads a bare decimal as `f64`, so without this `.font_scale(0.8)` does not compile.
    fn into_number_value(self) -> LiveValue<f32> {
        LiveValue::fixed(self as f32)
    }
}

/// A number of the theme's by name, read again at every layout — see [`Number::theme`].
///
/// [`Number::theme`]: crate::style::Number::theme
impl IntoNumberValue for crate::style::ThemeNumber {
    fn into_number_value(self) -> LiveValue<f32> {
        LiveValue::live(move || {
            crate::layout::theme_number(self.0).unwrap_or_else(|| {
                // A misspelt name is told in a debug build and in every test.
                debug_assert!(false, "the theme has no number named {:?}", self.0);
                0.0
            })
        })
    }
}

live_value_of!(
    /// **What `Label::font_weight(..)` takes** — a [`FontWeight`](crate::style::FontWeight), fixed
    /// or live (an `Item` bolds its label while the row is active).
    IntoFontWeightValue,
    into_font_weight_value,
    crate::style::FontWeight
);

live_value_of!(
    /// **What `Badge::variant(..)` takes** — a [`BadgeVariant`](crate::widgets::BadgeVariant), fixed
    /// or live.
    IntoBadgeVariantValue,
    into_badge_variant_value,
    crate::widgets::BadgeVariant
);

/// **What `Avatar::picture(..)` takes** — an image, fixed (a file path, an `ImageSource`, or `None`
/// for none) or live (a `Signal<Option<ImageSource>>`, a `Memo`), followed in place.
pub trait IntoPictureValue {
    /// The image to show, and follow when it can change.
    fn into_picture_value(self) -> LiveValue<Option<crate::image::ImageSource>>;
}

impl IntoPictureValue for String {
    fn into_picture_value(self) -> LiveValue<Option<crate::image::ImageSource>> {
        LiveValue::fixed(Some(crate::image::ImageSource::file(self)))
    }
}

impl IntoPictureValue for &str {
    fn into_picture_value(self) -> LiveValue<Option<crate::image::ImageSource>> {
        self.to_owned().into_picture_value()
    }
}

impl IntoPictureValue for Option<crate::image::ImageSource> {
    fn into_picture_value(self) -> LiveValue<Option<crate::image::ImageSource>> {
        LiveValue::fixed(self)
    }
}

impl IntoPictureValue for Signal<Option<crate::image::ImageSource>> {
    fn into_picture_value(self) -> LiveValue<Option<crate::image::ImageSource>> {
        LiveValue::live(move || self.get())
    }
}

impl IntoPictureValue for crate::reactive::Memo<Option<crate::image::ImageSource>> {
    fn into_picture_value(self) -> LiveValue<Option<crate::image::ImageSource>> {
        LiveValue::live(move || self.get())
    }
}

/// **What `Label::marks(..)` takes** — the character indices to mark, fixed (`[0, 1, 6]`, a `Vec`)
/// or live (a `Signal<Vec<usize>>`, a function reading signals), followed in place.
pub trait IntoMarks {
    /// The indices to mark, and follow when they can change.
    fn into_marks(self) -> LiveValue<Vec<usize>>;
}

impl IntoMarks for Vec<usize> {
    fn into_marks(self) -> LiveValue<Vec<usize>> {
        LiveValue::fixed(self)
    }
}

impl<const N: usize> IntoMarks for [usize; N] {
    fn into_marks(self) -> LiveValue<Vec<usize>> {
        LiveValue::fixed(self.to_vec())
    }
}

impl IntoMarks for &[usize] {
    fn into_marks(self) -> LiveValue<Vec<usize>> {
        LiveValue::fixed(self.to_vec())
    }
}

impl IntoMarks for Signal<Vec<usize>> {
    fn into_marks(self) -> LiveValue<Vec<usize>> {
        LiveValue::live(move || self.get())
    }
}

impl<F: Fn() -> Vec<usize> + 'static> IntoMarks for F {
    fn into_marks(self) -> LiveValue<Vec<usize>> {
        LiveValue::live(self)
    }
}

/// **What a size builder takes** — `width(..)`, `height(..)`, `max_width(..)`, `max_height(..)`: a
/// fixed length in any spelling a [`Length`](crate::style::Length) has (`Length::Em(30.0)`,
/// `"50%"`, `240.0`), or one that changes — a `Signal<Length>`, a `Memo<Length>` or a function
/// reading signals — which the widget follows from the next frame, nothing rebuilt:
///
/// ```ignore
/// Flex::column().width(move || panel_width(size.get()))
/// ```
pub trait IntoLengthValue {
    /// The length, and follow it when it can change.
    fn into_length_value(self) -> LiveValue<crate::style::Length>;
}

macro_rules! fixed_lengths {
    ($($ty:ty),* $(,)?) => {$(
        impl IntoLengthValue for $ty {
            fn into_length_value(self) -> LiveValue<crate::style::Length> {
                LiveValue::fixed(self.into())
            }
        }
    )*};
}
fixed_lengths!(crate::style::Length, f32, f64, i32, u32, &str, &String);

impl IntoLengthValue for Signal<crate::style::Length> {
    fn into_length_value(self) -> LiveValue<crate::style::Length> {
        LiveValue::live(move || self.get())
    }
}

impl IntoLengthValue for crate::reactive::Memo<crate::style::Length> {
    fn into_length_value(self) -> LiveValue<crate::style::Length> {
        LiveValue::live(move || self.get())
    }
}

/// A theme measure by name, read again at every layout — see [`Length::theme`](crate::style::Length::theme).
#[allow(deprecated)]
impl IntoLengthValue for crate::style::ThemeLength {
    fn into_length_value(self) -> LiveValue<crate::style::Length> {
        // Resolved by the layout at the widget's own font, every pass — see `Length::Theme`.
        LiveValue::fixed(crate::style::Length::Theme(self.0))
    }
}

impl<F: Fn() -> crate::style::Length + 'static> IntoLengthValue for F {
    fn into_length_value(self) -> LiveValue<crate::style::Length> {
        LiveValue::live(self)
    }
}

/// Which size a followed length goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SizeField {
    Width,
    Height,
    MaxWidth,
    MaxHeight,
    MinWidth,
    MinHeight,
}

impl SizeField {
    fn write(self, layout: &mut crate::style::Layout, value: crate::style::Length) {
        match self {
            Self::Width => layout.width = value,
            Self::Height => layout.height = value,
            Self::MaxWidth => layout.max_width = Some(value),
            Self::MaxHeight => layout.max_height = Some(value),
            Self::MinWidth => layout.min_width = Some(value),
            Self::MinHeight => layout.min_height = Some(value),
        }
    }
}

/// **Set a size on `widget`** — fixed, written now; or followed, written now and again by every
/// layout pass while it changes ([`apply_size_values`]). The one way every size builder sets one.
pub(crate) fn set_size<C: crate::component::Component + ?Sized>(
    widget: &mut C,
    field: SizeField,
    value: impl IntoLengthValue,
) {
    let value = value.into_length_value();
    field.write(
        &mut widget.authored_style_mut().layout,
        value.now_untracked(),
    );
    let follows = &mut widget.base_mut().size_values;
    follows.retain(|(f, _)| *f != field);
    if value.changes() {
        // A layout property: the layout pass applies it; the value only asks for the frame that will.
        let watched = value.clone();
        crate::reactive::create_effect(move |_| {
            watched.now();
            crate::component::request_frame();
        });
        follows.push((field, value));
    }
}

/// **Bring every followed size in line with its value** — run by the layout pass on every node
/// before it lays the node out, so the frame a value changed in also lays the widget out at it.
pub(crate) fn apply_size_values(widget: &mut dyn crate::component::Component) {
    if let Some(gap) = widget.base().gap_value.clone() {
        widget.authored_style_mut().layout.gap = gap.now_untracked();
    }
    if widget.base().size_values.is_empty() {
        return;
    }
    let follows = widget.base().size_values.clone();
    for (field, value) in follows {
        field.write(
            &mut widget.authored_style_mut().layout,
            value.now_untracked(),
        );
    }
}

/// **What a count builder takes** (`List::visible_items(..)`): a `usize`, or one that changes — a
/// `Signal<usize>`, a `Memo<usize>` or a function reading signals.
pub trait IntoCountValue {
    /// The count, and follow it when it can change.
    fn into_count_value(self) -> LiveValue<usize>;
}

impl IntoCountValue for usize {
    fn into_count_value(self) -> LiveValue<usize> {
        LiveValue::fixed(self)
    }
}

impl IntoCountValue for Signal<usize> {
    fn into_count_value(self) -> LiveValue<usize> {
        LiveValue::live(move || self.get())
    }
}

impl IntoCountValue for crate::reactive::Memo<usize> {
    fn into_count_value(self) -> LiveValue<usize> {
        LiveValue::live(move || self.get())
    }
}

/// A theme count by name — see [`Count::theme`](crate::style::Count::theme). One when the theme
/// has none of that name.
impl IntoCountValue for crate::style::ThemeCount {
    fn into_count_value(self) -> LiveValue<usize> {
        LiveValue::live(move || self.get().unwrap_or(1))
    }
}

impl<F: Fn() -> usize + 'static> IntoCountValue for F {
    fn into_count_value(self) -> LiveValue<usize> {
        LiveValue::live(self)
    }
}

/// **What [`gap`](crate::builders::LayoutExt::gap) takes** — a space in any spelling a
/// [`Space`](crate::style::Space) has (`8.0`, `Spacing::S2`, `"sm"`), or one that changes — a
/// `Signal<Space>`, a `Memo<Space>` or a function reading values — which the widget follows from
/// the next layout, nothing rebuilt. CSS `gap`, which a style change re-lays out the same way.
pub trait IntoSpaceValue {
    /// The space, and follow it when it can change.
    fn into_space_value(self) -> LiveValue<crate::style::Space>;
}

macro_rules! fixed_spaces {
    ($($ty:ty),* $(,)?) => {$(
        impl IntoSpaceValue for $ty {
            fn into_space_value(self) -> LiveValue<crate::style::Space> {
                LiveValue::fixed(self.into())
            }
        }
    )*};
}
fixed_spaces!(
    crate::style::Space,
    crate::style::Spacing,
    f32,
    f64,
    i32,
    &str,
    &String
);

impl IntoSpaceValue for Signal<crate::style::Space> {
    fn into_space_value(self) -> LiveValue<crate::style::Space> {
        LiveValue::live(move || self.get())
    }
}

impl IntoSpaceValue for crate::reactive::Memo<crate::style::Space> {
    fn into_space_value(self) -> LiveValue<crate::style::Space> {
        LiveValue::live(move || self.get())
    }
}

impl<F: Fn() -> crate::style::Space + 'static> IntoSpaceValue for F {
    fn into_space_value(self) -> LiveValue<crate::style::Space> {
        LiveValue::live(self)
    }
}

/// **Set the font size on `widget`** — a text step (`TextSize::Sm`) or a theme measure, resolved at
/// layout against the base UI font; or pixels, written now. The one place every widget's
/// `font_size(..)` goes through.
pub(crate) fn set_font_size<C: crate::component::Component + ?Sized>(
    widget: &mut C,
    size: impl Into<heca_theme::TextToken>,
) {
    let visual = &mut widget.authored_style_mut().visual;
    match size.into() {
        heca_theme::Token::Px(px) => {
            visual.font_size = px;
            visual.text_size = None;
            widget.base_mut().font = px;
        }
        token => {
            visual.font_size = 0.0;
            visual.text_size = Some(token);
        }
    }
    widget.base_mut().font_scale_value = None;
}

/// **Set the font scale on `widget`** — fixed, written now; or followed, written by every layout
/// pass before the widget's font is resolved from it ([`apply_font_scale_value`]).
pub(crate) fn set_font_scale<C: crate::component::Component + ?Sized>(
    widget: &mut C,
    value: impl IntoNumberValue,
) {
    let value = value.into_number_value();
    widget.authored_style_mut().visual.font_scale = value.now_untracked();
    if value.changes() {
        let watched = value.clone();
        widget.base_mut().relayout_on(move || {
            watched.now();
        });
        widget.base_mut().font_scale_value = Some(value);
    } else {
        widget.base_mut().font_scale_value = None;
    }
}

/// **Bring a followed font scale in line with its value** — run by the layout pass on every node
/// before it resolves the node's font.
pub(crate) fn apply_font_scale_value(widget: &mut dyn crate::component::Component) {
    if let Some(scale) = widget.base().font_scale_value.clone() {
        widget.authored_style_mut().visual.font_scale = scale.now_untracked();
    }
}

/// **What [`size`](crate::builders::LayoutExt::size) takes** — a size variant
/// (`WidgetSize::Small`), or one that changes — a `Signal`, a `Memo` or a function giving a
/// `WidgetSize`, or an `Option` of one, where `None` means "the parent's" — which the widget and
/// what it holds follow from the next layout, nothing rebuilt.
pub trait IntoSizeVariantValue {
    /// The variant (`None`: the parent's), and follow it when it can change.
    fn into_size_variant_value(self) -> LiveValue<Option<crate::style::WidgetSize>>;
}

impl IntoSizeVariantValue for crate::style::WidgetSize {
    fn into_size_variant_value(self) -> LiveValue<Option<crate::style::WidgetSize>> {
        LiveValue::fixed(Some(self))
    }
}

impl<T: Into<Option<crate::style::WidgetSize>> + Clone + 'static> IntoSizeVariantValue
    for Signal<T>
{
    fn into_size_variant_value(self) -> LiveValue<Option<crate::style::WidgetSize>> {
        LiveValue::live(move || self.get().into())
    }
}

impl<T: Into<Option<crate::style::WidgetSize>> + Clone + PartialEq + 'static> IntoSizeVariantValue
    for crate::reactive::Memo<T>
{
    fn into_size_variant_value(self) -> LiveValue<Option<crate::style::WidgetSize>> {
        LiveValue::live(move || self.get().into())
    }
}

impl<R: Into<Option<crate::style::WidgetSize>>, F: Fn() -> R + 'static> IntoSizeVariantValue for F {
    fn into_size_variant_value(self) -> LiveValue<Option<crate::style::WidgetSize>> {
        LiveValue::live(move || self().into())
    }
}

/// **Set the size variant on `widget`** — fixed, written now; or followed, written now and again
/// by every layout pass while it changes ([`apply_size_variant_value`]). `None` leaves the widget
/// taking its parent's.
pub(crate) fn set_size_variant<C: crate::component::Component + ?Sized>(
    widget: &mut C,
    value: impl IntoSizeVariantValue,
) {
    let value = value.into_size_variant_value();
    // The widget's own layout, not a panel it may lay out instead: what it holds inherits it.
    write_size_variant(&mut widget.base_mut().style, value.now_untracked());
    if value.changes() {
        let watched = value.clone();
        widget.base_mut().relayout_on(move || {
            watched.now();
        });
        widget.base_mut().size_variant_value = Some(value);
    } else {
        widget.base_mut().size_variant_value = None;
    }
}

/// **Bring the size variant in line with the value it follows** — run by the layout pass on every
/// node before the variant is passed down to what it holds.
pub(crate) fn apply_size_variant_value(widget: &mut dyn crate::component::Component) {
    if let Some(value) = widget.base().size_variant_value.clone() {
        write_size_variant(&mut widget.base_mut().style, value.now_untracked());
    }
}

fn write_size_variant(style: &mut crate::style::Style, size: Option<crate::style::WidgetSize>) {
    match size {
        Some(size) => style.layout.set_size(size),
        None => style.layout.size_explicit = false,
    }
}

/// **Set the gap on `widget`** — fixed, written now; or followed, written now and again by every
/// layout pass while it changes ([`apply_size_values`]), as a size is.
pub(crate) fn set_gap<C: crate::component::Component + ?Sized>(
    widget: &mut C,
    value: impl IntoSpaceValue,
) {
    let value = value.into_space_value();
    widget.authored_style_mut().layout.gap = value.now_untracked();
    if value.changes() {
        let watched = value.clone();
        widget.base_mut().relayout_on(move || {
            watched.now();
        });
        widget.base_mut().gap_value = Some(value);
    } else {
        widget.base_mut().gap_value = None;
    }
}

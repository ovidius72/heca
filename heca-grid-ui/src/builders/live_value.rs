//! **A value a builder takes fixed or live** — the one door behind every such builder:
//! `.hidden(..)`, `Label::new(..)`, `.width(..)`, `Icon::glyph(..)`, a moving value's source. A
//! value given once, or one that changes — a `Signal`, a `Memo` or a function reading signals —
//! followed in place. Written once here, with every conversion beside it, so no builder follows a
//! value its own way and nobody declares a second trait for a new type.
//!
//! ```ignore
//! Label::new(title)                                   // a Signal<String>: followed
//! Tag::new("").label(move || format!("{}", n.get()))  // derived from other signals
//! Input::new().value(query)                           // a Signal<String>: shared both ways
//! Flex::column().width(move || panel_width(size.get()))
//! ```

use heca_reactive::{Memo, Scope, Signal, SignalGet, SignalUpdate};
use std::rc::Rc;

/// **A `T` that may change**: fixed, a signal the caller owns, or read again whenever a signal it
/// read changes.
pub struct LiveValue<T>(Source<T>);

enum Source<T> {
    Fixed(T),
    /// A signal the caller owns — a widget may share it both ways ([`LiveValue::bind`]).
    Signal(Signal<T>),
    Live(Rc<dyn Fn() -> T>),
}

impl<T: Clone> Clone for LiveValue<T> {
    fn clone(&self) -> Self {
        Self(match &self.0 {
            Source::Fixed(value) => Source::Fixed(value.clone()),
            Source::Signal(signal) => Source::Signal(*signal),
            Source::Live(read) => Source::Live(read.clone()),
        })
    }
}

/// **Equal when it is the same value**: two fixed values that are equal, the same signal, or the
/// same function — what lets a component's properties be compared, so it renders again only when
/// its holder hands it something else.
impl<T: PartialEq> PartialEq for LiveValue<T> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Source::Fixed(a), Source::Fixed(b)) => a == b,
            (Source::Signal(a), Source::Signal(b)) => a == b,
            (Source::Live(a), Source::Live(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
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
            Source::Signal(signal) => signal.get(),
            Source::Live(read) => read(),
        }
    }

    /// The value now, read without subscribing whoever is asking.
    pub(crate) fn now_untracked(&self) -> T {
        heca_reactive::untrack(|| self.now())
    }

    /// **The same value seen through `f`** — fixed stays fixed, anything else is read through `f`
    /// whenever it changes.
    pub(crate) fn map<U: Clone + PartialEq + 'static>(
        self,
        f: impl Fn(T) -> U + 'static,
    ) -> LiveValue<U>
    where
        T: 'static,
    {
        match self.0 {
            Source::Fixed(value) => LiveValue::fixed(f(value)),
            _ => LiveValue::live(move || f(self.now())),
        }
    }

    /// Whether it can change, so there is something to follow.
    pub(crate) fn changes(&self) -> bool {
        !matches!(self.0, Source::Fixed(_))
    }

    /// **Show it in `target`, and draw the widget again whenever `target` changes** — for a value
    /// that changes how the widget looks, never its size (a glyph in a box of fixed size, a tone).
    /// The guarantee every live-value builder gives: whoever writes the value, the widget repaints.
    pub fn paint_in(self, target: Signal<T>, base: &mut crate::component::Base) {
        base.repaint_on(target);
        self.show_in(target, base);
    }

    /// **Show it in `target`, and measure and draw the widget again whenever `target` changes** —
    /// for a value its size depends on (a count of items, a text).
    pub fn layout_in(self, target: Signal<T>, base: &mut crate::component::Base) {
        base.relayout_on(target);
        self.show_in(target, base);
    }

    /// **Keep `target` equal to this value**: written now, and again whenever a live value
    /// changes. Writing the first value is part of building the widget and asks for nothing; a
    /// later change asks for the frame that shows it. Equal values are not written again.
    ///
    /// It is followed for as long as `base`'s widget lives, and stops when the widget is dropped.
    ///
    /// Shown in the same `target` again, it replaces what it showed there: a builder called twice
    /// follows only its last value.
    pub fn show_in(self, target: Signal<T>, base: &crate::component::Base) {
        match self.0 {
            Source::Fixed(value) => {
                base.stop_following(&target);
                if target.get_untracked() != value {
                    target.set(value);
                }
            }
            Source::Signal(signal) => {
                base.follow_as(target, || follow_here(target, move || signal.get()))
            }
            Source::Live(read) => base.follow_as(target, || follow_here(target, move || read())),
        }
    }

    /// [`show_in`](Self::show_in), followed in `owner` — for a handle that holds its widget's
    /// scope rather than the widget.
    pub(crate) fn show_in_scope(self, target: Signal<T>, owner: Scope) {
        match self.0 {
            Source::Fixed(value) => {
                if target.get_untracked() != value {
                    target.set(value);
                }
            }
            Source::Signal(signal) => follow(target, move || signal.get(), owner),
            Source::Live(read) => follow(target, move || read(), owner),
        }
    }

    /// **Bind it to `target`, both ways where it can be** — an input field: the caller's signal
    /// and the widget's own stay equal, each written when the other changes, so what is typed
    /// reaches the caller and what the caller writes is shown. The widget keeps its own signal:
    /// whatever inside it already reads that one goes on reading it. A fixed or derived value is
    /// shown as for [`show_in`](Self::show_in).
    pub(crate) fn bind(self, target: &Signal<T>, base: &crate::component::Base) {
        match self.0 {
            Source::Signal(outer) => {
                let inner = *target;
                base.follow_as(inner, || {
                    follow_here(inner, move || outer.get());
                    follow_here(outer, move || inner.get());
                });
            }
            other => LiveValue(other).show_in(*target, base),
        }
    }
}

/// Write `read()` into `target` now and whenever a signal it reads changes, for as long as `owner`
/// lives. The first write is part of building the widget and asks for nothing; a later change asks
/// for the frame that shows it.
fn follow<T: Clone + PartialEq + 'static>(
    target: Signal<T>,
    read: impl Fn() -> T + 'static,
    owner: Scope,
) {
    heca_reactive::with_scope(owner, || follow_here(target, read));
}

/// [`follow`], in the scope that is current — a follower's own, made by [`Base::follow_as`].
///
/// [`Base::follow_as`]: crate::component::Base::follow_as
fn follow_here<T: Clone + PartialEq + 'static>(target: Signal<T>, read: impl Fn() -> T + 'static) {
    heca_reactive::create_effect(move |built: Option<()>| {
        let value = read();
        if target.get_untracked() != value {
            target.set(value);
            if built.is_some() {
                crate::component::request_frame();
            }
        }
    });
}

/// **What a builder of a `T` takes**: the value itself, a `Signal<T>`, a `Memo<T>` or a function
/// returning a `T`, plus the few spellings a type has besides (listed below, each with why).
///
/// **A function returns the property's own type, exactly**: `move || Some(size)` for an
/// `Option<WidgetSize>`, `move || name.get()` returning a `String` and never a `&str`. One door
/// for every function means Rust cannot also accept a function of a neighbouring type — it cannot
/// tell `Fn() -> A` from `Fn() -> B` apart when it checks two doors for overlap (E0119).
///
/// A new type a builder takes is added to [`own_value!`] below, and nowhere else: no type gets a
/// trait of its own.
pub trait IntoLive<T> {
    /// The value, and follow it when it can change.
    fn into_live(self) -> LiveValue<T>;
}

impl<T: Clone + PartialEq + 'static> IntoLive<T> for LiveValue<T> {
    fn into_live(self) -> LiveValue<T> {
        self
    }
}

impl<T: Clone + PartialEq + 'static> IntoLive<T> for Signal<T> {
    /// A signal the caller owns: followed, and shared both ways where a widget binds it (an input).
    fn into_live(self) -> LiveValue<T> {
        LiveValue(Source::Signal(self))
    }
}

impl<T: Clone + PartialEq + 'static> IntoLive<T> for Memo<T> {
    fn into_live(self) -> LiveValue<T> {
        LiveValue::live(move || self.get())
    }
}

impl<T: Clone + PartialEq + 'static, F: Fn() -> T + 'static> IntoLive<T> for F {
    fn into_live(self) -> LiveValue<T> {
        LiveValue::live(self)
    }
}

impl<T: Clone + PartialEq + 'static> IntoLive<Vec<T>> for Vec<T> {
    /// A list, as it is (suggestions, marked indices).
    fn into_live(self) -> LiveValue<Vec<T>> {
        LiveValue::fixed(self)
    }
}

/// **The value itself, for good** — one line per type a builder takes. Generic doors cannot say
/// it once for every `T`: a `T` that is itself a function would be both a value and a reader.
macro_rules! own_value {
    ($($ty:ty),* $(,)?) => {$(
        impl IntoLive<$ty> for $ty {
            fn into_live(self) -> LiveValue<$ty> {
                LiveValue::fixed(self)
            }
        }
    )*};
}

own_value!(
    bool,
    f32,
    f64,
    usize,
    String,
    crate::DotStatus,
    crate::style::FontWeight,
    crate::widgets::BadgeVariant,
    crate::widgets::DockFrameVariant,
    crate::widgets::Glyph,
    crate::widgets::HintPlacement,
    crate::widgets::DotStripState,
    Option<crate::Tone>,
    Option<crate::image::ImageSource>,
    crate::style::Length,
    crate::style::Space,
    Option<crate::style::WidgetSize>,
    Option<String>,
);

// ── The other spellings a type has, each with why ───────────────────────────────────────────────

impl IntoLive<f32> for f64 {
    /// Rust reads a bare decimal as `f64`, so without this a number builder given `0.8` does not
    /// compile. Narrowed to `f32` here, once — the precision every number builder keeps.
    fn into_live(self) -> LiveValue<f32> {
        LiveValue::fixed(self as f32)
    }
}

impl IntoLive<usize> for crate::style::ThemeCount {
    /// A count of the theme's ([`Count::theme`](crate::style::Count::theme)), read in the window's
    /// theme every time the value is read.
    fn into_live(self) -> LiveValue<usize> {
        LiveValue::live(move || self.get())
    }
}

/// A name, for a value that may be none — `None` takes the widget's own default.
impl IntoLive<Option<String>> for &str {
    fn into_live(self) -> LiveValue<Option<String>> {
        LiveValue::fixed(Some(self.to_owned()))
    }
}

/// A name, for a value that may be none.
impl IntoLive<Option<String>> for String {
    fn into_live(self) -> LiveValue<Option<String>> {
        LiveValue::fixed(Some(self))
    }
}

/// A name or none, as text — `None` takes the widget's own default.
impl IntoLive<Option<String>> for Option<&str> {
    fn into_live(self) -> LiveValue<Option<String>> {
        LiveValue::fixed(self.map(str::to_owned))
    }
}

impl IntoLive<String> for &str {
    /// A text written in place (`Label::new("Save")`), copied once.
    fn into_live(self) -> LiveValue<String> {
        LiveValue::fixed(self.to_owned())
    }
}

impl IntoLive<String> for &String {
    /// A text the caller keeps, copied once.
    fn into_live(self) -> LiveValue<String> {
        LiveValue::fixed(self.clone())
    }
}

impl IntoLive<Option<crate::Tone>> for crate::Tone {
    /// A tone, where `None` would mean none (`Avatar::outline(Tone::Warning)`).
    fn into_live(self) -> LiveValue<Option<crate::Tone>> {
        LiveValue::fixed(Some(self))
    }
}

impl IntoLive<Option<crate::image::ImageSource>> for crate::image::ImageSource {
    /// An image, where `None` would mean none.
    fn into_live(self) -> LiveValue<Option<crate::image::ImageSource>> {
        LiveValue::fixed(Some(self))
    }
}

impl IntoLive<Option<crate::image::ImageSource>> for String {
    /// A picture by its file path (`Avatar::src(path)`) — what a description brings.
    fn into_live(self) -> LiveValue<Option<crate::image::ImageSource>> {
        LiveValue::fixed(Some(crate::image::ImageSource::file(self)))
    }
}

impl IntoLive<Option<crate::image::ImageSource>> for &str {
    /// A picture by its file path, written in place.
    fn into_live(self) -> LiveValue<Option<crate::image::ImageSource>> {
        LiveValue::fixed(Some(crate::image::ImageSource::file(self.to_owned())))
    }
}

impl<const N: usize> IntoLive<Vec<usize>> for [usize; N] {
    /// Indices written in place (`Label::marks([0, 1, 6])`).
    fn into_live(self) -> LiveValue<Vec<usize>> {
        LiveValue::fixed(self.to_vec())
    }
}

impl IntoLive<Vec<usize>> for &[usize] {
    /// Indices the caller keeps, copied once.
    fn into_live(self) -> LiveValue<Vec<usize>> {
        LiveValue::fixed(self.to_vec())
    }
}

/// **A length or a space in every spelling its own type converts from** — `240.0`, `"50%"`,
/// `Size::Md`, `Spacing::S2` — so a size builder reads like CSS. Each goes through the type's own
/// `From`, the one parser for that spelling.
macro_rules! spelled_as {
    ($target:ty: $($ty:ty),* $(,)?) => {$(
        impl IntoLive<$target> for $ty {
            fn into_live(self) -> LiveValue<$target> {
                LiveValue::fixed(self.into())
            }
        }
    )*};
}

spelled_as!(crate::style::Length:
    crate::style::Size,
    crate::style::SizeToken,
    crate::style::Space,
    f32,
    f64,
    i32,
    u32,
    &str,
    &String,
);

spelled_as!(crate::style::Space:
    crate::style::Spacing,
    f32,
    f64,
    i32,
    &str,
    &String,
);

impl IntoLive<Option<crate::style::WidgetSize>> for crate::style::WidgetSize {
    /// A size variant; `None` would mean the parent's.
    fn into_live(self) -> LiveValue<Option<crate::style::WidgetSize>> {
        LiveValue::fixed(Some(self))
    }
}

impl IntoLive<Option<crate::style::WidgetSize>> for Signal<crate::style::WidgetSize> {
    /// A size variant that changes and is never the parent's.
    fn into_live(self) -> LiveValue<Option<crate::style::WidgetSize>> {
        LiveValue::live(move || Some(self.get()))
    }
}

impl IntoLive<Option<crate::style::WidgetSize>> for Memo<crate::style::WidgetSize> {
    /// A size variant derived from other values, never the parent's.
    fn into_live(self) -> LiveValue<Option<crate::style::WidgetSize>> {
        LiveValue::live(move || Some(self.get()))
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
    value: impl IntoLive<crate::style::Length>,
) {
    let value = value.into_live();
    field.write(
        &mut widget.authored_style_mut().layout,
        value.now_untracked(),
    );
    let base = widget.base_mut();
    base.size_values.retain(|(f, _)| *f != field);
    // Set again, the size replaces what it followed: an old value is never followed beside it.
    base.unfollow(&field);
    if value.changes() {
        // A layout property: the layout pass applies it; a change asks for that pass.
        let watched = value.clone();
        base.relayout_on_as(field, move || {
            watched.now();
        });
        base.size_values.push((field, value));
    }
}

/// **Bring every followed size in line with its value** — run by the layout pass on every node
/// before it lays the node out, so the frame a value changed in also lays the widget out at it.
pub(crate) fn apply_size_values(widget: &mut dyn crate::component::Component) {
    let spaces = widget.base().space_values.clone();
    for (field, value) in spaces {
        field.write(
            &mut widget.authored_style_mut().layout,
            value.now_untracked(),
        );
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
}

/// **Set the size variant on `widget`** — fixed, written now; or followed, written now and again
/// by every layout pass while it changes ([`apply_size_variant_value`]). `None` leaves the widget
/// taking its parent's.
pub(crate) fn set_size_variant<C: crate::component::Component + ?Sized>(
    widget: &mut C,
    value: impl IntoLive<Option<crate::style::WidgetSize>>,
) {
    let value = value.into_live();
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

/// Which space a followed [`Space`](crate::style::Space) goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpaceField {
    Gap,
    Padding,
}

impl SpaceField {
    fn write(self, layout: &mut crate::style::Layout, value: crate::style::Space) {
        match self {
            Self::Gap => layout.gap = value,
            Self::Padding => layout.padding = value,
        }
    }
}

/// **Set a space on `widget`** — fixed, written now; or followed, written now and again by every
/// layout pass while it changes ([`apply_size_values`]), as a size is. The one way the gap and the
/// padding builders set theirs.
pub(crate) fn set_space<C: crate::component::Component + ?Sized>(
    widget: &mut C,
    field: SpaceField,
    value: impl IntoLive<crate::style::Space>,
) {
    let value = value.into_live();
    field.write(
        &mut widget.authored_style_mut().layout,
        value.now_untracked(),
    );
    let base = widget.base_mut();
    base.space_values.retain(|(f, _)| *f != field);
    // Set again, the space replaces what it followed: an old value is never followed beside it.
    base.unfollow(&field);
    if value.changes() {
        let watched = value.clone();
        base.relayout_on_as(field, move || {
            watched.now();
        });
        base.space_values.push((field, value));
    }
}

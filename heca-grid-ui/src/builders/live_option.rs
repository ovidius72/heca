//! Fixed optional properties keep their builder semantics; a live source owns the property
//! until another builder replaces it, including clearing it when its value becomes `None`.

use super::{IntoLive, IntoOption, LiveValue};
use crate::component::{Component, Reaction};
use heca_reactive::{Memo, Signal, SignalGet};

impl<T: Clone + PartialEq + 'static, V: IntoOption<T>> IntoLive<Option<T>, Option<()>> for V {
    fn into_live(self) -> LiveValue<Option<T>> {
        LiveValue::fixed(self.into_option())
    }
}

impl<T, V, F> IntoLive<Option<T>, Option<fn() -> V>> for F
where
    T: Clone + PartialEq + 'static,
    V: IntoOption<T>,
    F: Fn() -> V + 'static,
{
    fn into_live(self) -> LiveValue<Option<T>> {
        LiveValue::live(move || self().into_option())
    }
}

macro_rules! observed {
    ($($source:ident),*) => {$(
        impl<T, V> IntoLive<Option<T>, Option<fn() -> V>> for $source<V>
        where T: Clone + PartialEq + 'static, V: Clone + PartialEq + IntoOption<T> + 'static {
            fn into_live(self) -> LiveValue<Option<T>> {
                LiveValue::live(move || self.get().into_option())
            }
        }
    )*};
}
observed!(Signal, Memo);

impl<T, V> IntoLive<Option<T>, Option<fn() -> V>> for LiveValue<V>
where
    T: Clone + PartialEq + 'static,
    V: Clone + PartialEq + IntoOption<T> + 'static,
{
    fn into_live(self) -> LiveValue<Option<T>> {
        self.map(IntoOption::into_option)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Property {
    Background,
    Blur,
    BorderColor,
    DragKind,
    AcceptsBeside,
    ButtonVariant,
}

pub(crate) fn bind<W: Component, T: Clone + PartialEq + 'static>(
    widget: &mut W,
    field: Property,
    source: LiveValue<Option<T>>,
    apply: fn(&mut W, Option<T>),
) {
    if source.is_fixed() && source.now_untracked().is_none() {
        return;
    }
    bind_value(widget, field, source, apply);
}

pub(crate) fn bind_value<W: Component, T: Clone + PartialEq + 'static>(
    widget: &mut W,
    field: Property,
    source: LiveValue<T>,
    apply: fn(&mut W, T),
) {
    let base = widget.base_mut();
    base.stop_following(&field);
    base.reactions.remove_property(field);
    apply(widget, source.now_untracked());
    if source.changes() {
        let base = widget.base_mut();
        let mut reaction = base.follow_as(field, || {
            Reaction::new(
                base.reactions.wake(),
                move || source.now(),
                move |w: &mut W, value| {
                    apply(w, value);
                    w.base().dirty_next_paint();
                    if field == Property::ButtonVariant
                        || field == Property::Background && w.wraps_surface()
                    {
                        // A button variant can change its edge; a wrapped panel adopts its style at measure.
                        w.base().mark_needs_layout();
                    }
                },
            )
        });
        reaction.property = Some(field);
        reaction.before_measure();
        base.reactions.push(reaction);
    }
}

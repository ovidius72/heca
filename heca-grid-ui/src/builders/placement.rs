use super::{IntoLive, LayoutField, LiveValue, set_layout_value};
use crate::{
    Component,
    style::{Length, Placement},
};
use heca_reactive::{Memo, ReadSignal, Signal, SignalGet};
use std::marker::PhantomData;

/// Inferred input to [`at_rect`](super::LayoutExt::at_rect). Keeps the original
/// `Into<Length>` contract, including extension types, without adding competing
/// implementations to the `IntoLive` conversions used by every other layout builder.
#[doc(hidden)]
pub struct RectLength<M>(pub(super) LiveValue<Length>, PhantomData<M>);

impl<V: Into<Length>> From<V> for RectLength<()> {
    fn from(value: V) -> Self {
        Self(LiveValue::fixed(value.into()), PhantomData)
    }
}

macro_rules! length_reader {
    ($($source:ident),*) => {$(
        impl From<$source<Length>> for RectLength<fn() -> Length> {
            fn from(value: $source<Length>) -> Self {
                Self(IntoLive::<Length>::into_live(value),PhantomData)
            }
        }
    )*};
}

length_reader!(LiveValue, Signal, Memo);

impl From<ReadSignal<Length>> for RectLength<fn() -> Length> {
    fn from(value: ReadSignal<Length>) -> Self {
        Self::from(move || value.get())
    }
}

impl<F: Fn() -> Length + 'static> From<F> for RectLength<fn() -> Length> {
    fn from(read: F) -> Self {
        Self(LiveValue::live(read), PhantomData)
    }
}

pub(super) fn set_rect(widget: &mut dyn Component, sides: [LiveValue<Length>; 4]) {
    let fixed = sides.iter().all(LiveValue::is_fixed);
    let [left, top, width, height] = sides;
    let read = move || Placement {
        left: left.now(),
        top: top.now(),
        width: width.now(),
        height: height.now(),
    };
    let value = if fixed {
        LiveValue::fixed(read())
    } else {
        LiveValue::live(read)
    };
    set_layout_value(widget, LayoutField::Placement, value, |layout, rect| {
        layout.placement = Some(rect);
    });
}

/// Return to normal layout and release any live rectangle that would reapply on the next pass.
pub(crate) fn clear_rect(widget: &mut dyn Component) {
    set_layout_value(
        widget,
        LayoutField::Placement,
        LiveValue::fixed(None::<Placement>),
        |layout, rect| layout.placement = rect,
    );
}

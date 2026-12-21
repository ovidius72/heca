//! **A widget whose arrival and exit are the surface it wraps** — a dialog or a palette holds an
//! overlay and shares its open flag. What [`Component`]'s defaults do for one that
//! says [`wraps_surface`](super::Component::wraps_surface): a host asking "is it still leaving?" is
//! answered by the surface that actually leaves.

use crate::animation::Presence;
use crate::builders::IntoChildren as _;
use crate::component::{Base, Component};

/// The area of the wrapped surface — the wrapper's own part, named by the wrapper that builds it,
/// so it is found by name, never by where or what it is.
const SURFACE: &str = "wrapped-surface";

/// **The wrapped surface**, once it is built.
pub(crate) fn surface(base: &Base) -> Option<&crate::WidgetModel> {
    base.child_area(SURFACE)
}

/// **Give the wrapper its surface, built now** — for a wrapper whose surface holds the parts its
/// callers fill (a dialog's body and actions), so they are there to fill from its first builder.
pub(crate) fn hold<C: Component>(base: &mut Base, mut surface: C) {
    surface.base_mut().grid_area = Some(SURFACE.into());
    surface.attach(base);
}

/// The mutable half of [`surface`]: the wrapper's way to hand its surface what it was told.
pub(crate) fn surface_mut(base: &mut Base) -> Option<&mut crate::WidgetModel> {
    base.child_in_area(SURFACE)
}

/// **Give the wrapper its surface**, built the first time it is needed (the first layout, event or
/// question about the keyboard), once every builder has run — and named, so the wrapper's
/// presence, show and close reach exactly that surface and no other child it may hold.
pub(crate) fn attach<C: Component>(base: &mut Base, make: impl Fn() -> C + 'static) {
    crate::builders::BoundChildren::new(
        || vec![()],
        move |_| {
            let mut surface = make();
            surface.base_mut().grid_area = Some(SURFACE.into());
            surface
        },
    )
    .then_on_parent(hand_over)
    .attach(base);
}

/// **The surface, once built, takes over what the wrapper's stand-in was told** — born open, a
/// flip before the first layout, an exit carried across a rebuild — so nothing that reached the
/// wrapper before its surface existed is lost.
fn hand_over(base: &mut Base) {
    let held = std::mem::take(&mut base.presence);
    if let Some(presence) = base
        .child_in_area(SURFACE)
        .and_then(|surface| surface.presence_mut())
    {
        presence.adopt(held);
    }
}

/// The wrapped surface's presence, or the wrapper's own before that surface is built.
pub(crate) fn presence(base: &Base) -> Option<&Presence> {
    match surface(base) {
        Some(surface) => surface.presence(),
        None => Some(&base.presence),
    }
}

/// The mutable half of [`presence`].
pub(crate) fn presence_mut(base: &mut Base) -> Option<&mut Presence> {
    if surface(base).is_none() {
        return Some(&mut base.presence);
    }
    base.child_in_area(SURFACE)
        .and_then(|surface| surface.presence_mut())
}

/// The wrapper opens its child before the frame walk reaches that child.
pub(super) fn prepare_focus(base: &mut Base, shown: bool) {
    if let Some(surface) = base.child_in_area(SURFACE) {
        surface.base_mut().lifetime.surface_parent_shown = shown;
    }
}

/// **Raise or lower its flag, and start the wrapped surface's arrival or exit now** — a host
/// closes a surface and asks at once whether it is still leaving; the surface must already be on
/// its way out by then, or the layer is dropped mid-exit. Its own presence follows too: before the
/// surface is built, the stand-in holds it instead. `visible` is the surface's business, never set
/// here — hiding the wrapper would cut the exit it is waiting for.
pub(crate) fn set_open(base: &mut Base, up: bool) {
    heca_reactive::SignalUpdate::set(&base.open, up);
    match base.child_in_area(SURFACE) {
        Some(surface) if up => surface.show(),
        Some(surface) => surface.close(),
        // Not built yet: the stand-in holds it, and hands it over when the surface is.
        None if up => {
            base.presence.enter();
        }
        None => {
            base.presence.leave();
        }
    }
}

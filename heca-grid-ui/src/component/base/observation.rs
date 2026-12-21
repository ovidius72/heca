//! Following live values and invalidating layout or paint.

use super::*;
use crate::builders::live_option::Property;

#[derive(PartialEq)]
struct OpenPresence;

impl Base {
    /// Create local reactive values in the widget's storage scope. They are released after
    /// its children when the widget is dropped. For work that must stop upon removal even
    /// when the detached widget is kept, use its intrinsic `on_mount` instead.
    pub fn scoped<T: 'static>(&self, make: impl FnOnce() -> T) -> T {
        heca_reactive::with_scope(self.scope, || self.followers.in_window(make))
    }

    /// Mark this widget as needing a repaint and ask the host for a frame. Call on
    /// a visual change the host wouldn't otherwise know about — an animation step,
    /// a caret move, an imperative state edit. (Reactive state changes route here
    /// too, at their mutation site.)
    pub fn mark_needs_paint(&self) {
        self.dirty_next_paint();
        request_frame();
    }

    /// Retain damage for a frame already scheduled through `next_redraw`.
    pub(crate) fn dirty_next_paint(&self) {
        self.needs_paint.set(true);
    }

    /// Whether this widget needs repainting.
    pub fn needs_paint(&self) -> bool {
        self.needs_paint_in_context(true, false)
    }

    pub(crate) fn needs_paint_in_context(&self, visible: bool, hand_tip_above: bool) -> bool {
        self.needs_paint.get()
            || crate::widgets::tooltip::bubble_changed(self, visible, hand_tip_above)
    }

    /// Clear the repaint flag — the renderer calls this once the widget is painted.
    pub fn clear_needs_paint(&self) {
        self.needs_paint.set(false);
    }

    /// **Say that this widget's tree changed and must be laid out again.**
    ///
    /// Call it when you add or remove children outside the layout pass — reconciling a host-owned
    /// list, revealing a subtree, growing a row. A repaint is not enough: the widget's siblings are
    /// still laid out around the shape the tree used to have.
    ///
    /// It also requests a frame, so a host that is otherwise idle wakes up to run the pass.
    ///
    /// **Why this exists.** A stacked notification removes its card only once the card's exit has
    /// played — several frames after the click that dismissed it. Nothing re-laid-out at that
    /// moment, so the cards below it kept their old positions until some unrelated click happened
    /// to trigger a layout, and the gap where the card had been simply sat there
    pub fn mark_needs_layout(&self) {
        self.needs_layout.set(true);
        request_frame();
    }

    /// **This widget shows what `read` reads: when any of it changes, the widget is measured and
    /// drawn again** — and the host is asked for the frame. What a widget's size depends on (a
    /// label's text) is declared once, where the value is handed over; nothing checks it every
    /// frame.
    ///
    /// The browser's shape: changing an element's text re-lays it out with nothing else written;
    /// Flutter's `markNeedsLayout` from a render object's setter; SwiftUI re-running a view's
    /// `body` when an `@Observable` value it read changes.
    ///
    /// Library-internal: a widget author never calls it — the live-value builders do
    /// ([`LiveValue::layout_in`](crate::builders::LiveValue)), so a value handed over is followed
    /// with nothing written by hand.
    pub(crate) fn relayout_on(&mut self, read: impl Watched) {
        self.watches.push(Watch {
            read: read.into_read(),
            relayout: true,
            key: None,
        });
    }

    /// [`relayout_on`](Self::relayout_on), **for `key`**: said again for the same key — a size
    /// builder called twice — it replaces what that key followed rather than adding to it.
    pub(crate) fn relayout_on_as<K: PartialEq + 'static>(&mut self, key: K, read: impl Watched) {
        self.watch_as(key, read, true);
    }

    pub(crate) fn repaint_on_as<K: PartialEq + 'static>(&mut self, key: K, read: impl Watched) {
        self.watch_as(key, read, false);
    }

    fn watch_as<K: PartialEq + 'static>(&mut self, key: K, read: impl Watched, relayout: bool) {
        self.unfollow(&key);
        self.watches.push(Watch {
            read: read.into_read(),
            relayout,
            key: Some(Box::new(key)),
        });
    }

    /// **Run `make` as what this widget follows for `key`** — its effects live until the widget is
    /// dropped or a later call for the same key replaces them. The one door a builder that may be
    /// called again sets up a follower through.
    pub(crate) fn follow_as<K: PartialEq + 'static, R: 'static>(
        &self,
        key: K,
        make: impl FnOnce() -> R,
    ) -> R {
        self.followers.replace(self.scope, Box::new(key), make)
    }

    /// **Stop what this widget follows for `key`** — what has started. See
    /// [`unfollow`](Self::unfollow) for one not started yet as well.
    pub(crate) fn stop_following<K: PartialEq + 'static>(&self, key: &K) {
        self.followers.drop_key(key);
    }

    /// **Stop what this widget follows for `key`**, started or not.
    pub(crate) fn unfollow<K: PartialEq + 'static>(&mut self, key: &K) {
        self.stop_following(key);
        self.watches
            .retain(|watch| !watch.key.as_ref().is_some_and(|held| held.same(key)));
    }

    /// **This widget shows what `read` reads: when any of it changes, the widget is drawn again**,
    /// with no new layout — for a value that changes how it looks, never its size (a glyph in a
    /// box of fixed size, a colour). See [`relayout_on`](Self::relayout_on).
    pub(crate) fn repaint_on(&mut self, read: impl Watched) {
        self.watches.push(Watch {
            read: read.into_read(),
            relayout: false,
            key: None,
        });
    }

    /// **A frame requester for background work whose result this widget shows** (an image being
    /// decoded): when the work calls it, the widget is laid out again on the next frame. Nothing
    /// checks the work every frame — the work says when it is done.
    pub(crate) fn layout_wake(&mut self) -> crate::component::FrameWake {
        let arrived = self.arrived.get_or_insert_with(Default::default).clone();
        crate::frame_waker().marking(arrived)
    }

    /// **After `read` changes, run `act` on this widget** before the next input or frame, once.
    /// A reaction that affects measurement can also settle before a standalone layout pass
    /// with [`.before_measure()`](crate::component::Reaction::before_measure).
    ///
    /// For an action — something the widget does because the value changed (bring the selected row
    /// into view, hand out letters as a picker opens). A value the widget only *shows* is followed
    /// with [`relayout_on`](Self::relayout_on) / [`repaint_on`](Self::repaint_on) instead.
    pub(crate) fn on_change<W: 'static, T: Clone + PartialEq + 'static>(
        &mut self,
        read: impl Fn() -> T + 'static,
        act: impl Fn(&mut W, T) + 'static,
    ) -> &mut crate::component::Reaction {
        let reaction = heca_reactive::with_scope(self.scope, || {
            crate::component::Reaction::new(self.reactions.wake(), read, act)
        });
        self.reactions.push(reaction)
    }

    pub(crate) fn cancel_reaction(&mut self, field: Property) {
        self.stop_following(&field);
        self.reactions.remove_property(field);
    }

    pub(crate) fn on_change_as<W: 'static, T: Clone + PartialEq + 'static>(
        &mut self,
        field: Property,
        read: impl Fn() -> T + 'static,
        act: impl Fn(&mut W, T) + 'static,
    ) -> &mut crate::component::Reaction {
        self.stop_following(&field);
        let prior = self.reactions.remove_property(field);
        let reaction = self.follow_as(field, || {
            crate::component::Reaction::for_property(field, prior, self.reactions.wake(), read, act)
        });
        self.reactions.push(reaction)
    }

    /// Bind the presentation to the new source, discarding changes pending from the old one.
    pub(crate) fn bind_open(&mut self, open: Signal<bool>) {
        if self.open == open {
            return;
        }
        let previous_open = self.on_close_wired.then(|| self.open.get_untracked());
        self.open = open;
        if self.open_due.is_some() {
            self.watch_open();
            if self.presence.is_open() != open.get_untracked() {
                request_frame();
            }
        } else {
            self.presence.assume_open(open.get_untracked());
        }
        if previous_open.is_some() {
            self.wire_on_close(previous_open);
        }
    }

    fn watch_open(&mut self) {
        let open = self.open;
        let due = std::rc::Rc::new(std::cell::Cell::new(None));
        let said = due.clone();
        self.follow_as(OpenPresence, move || {
            crate::component::keep_due(said, move || heca_reactive::SignalGet::get(&open));
        });
        self.open_due = Some(due);
    }

    pub(crate) fn attach_observer_window(&self) {
        self.followers.attach_window();
        for range in &self.bound {
            range.bind_window();
        }
    }

    /// **Start following what this widget declared it shows** — run by the layout pass the first
    /// time it measures the widget. Not earlier: the values written while a tree is being built
    /// (a button writing its label's text) are not changes, and a widget being built is measured
    /// anyway, so following them then would only ask for frames nobody needs. The sources of the
    /// values it moves are followed from the same moment, for the same reason.
    pub(crate) fn start_watching(&mut self) {
        let scope = self.scope;
        self.attach_observer_window();
        if self.open_due.is_none() {
            // **Its open flag drives its arrival and exit**, whoever writes it: the frame walk
            // shows or closes the widget when the flag and its presence disagree. The first value
            // counts too, so a flag raised before the first layout is not lost.
            self.watch_open();
        }
        for start in std::mem::take(&mut self.run_starts) {
            self.scoped(start);
        }
        for Watch {
            read,
            relayout,
            key,
        } in std::mem::take(&mut self.watches)
        {
            let (layout, paint) = (self.needs_layout.clone(), self.needs_paint.clone());
            let watch = move || {
                observe_frame(move |seen: Option<()>, window| {
                    read();
                    // The first run only learns what it reads.
                    if seen.is_some() {
                        if relayout {
                            layout.set(true);
                        }
                        paint.set(true);
                        window.request();
                    }
                })
            };
            match key {
                Some(key) => self.followers.replace(scope, key, watch),
                None => self.scoped(watch),
            }
        }
    }

    /// Whether this widget's tree changed and wants a layout pass.
    pub fn needs_layout(&self) -> bool {
        self.needs_layout.get() || self.bound.iter().any(crate::builders::Bound::is_dirty)
    }

    /// Clear the relayout flag — [`take_needs_layout`] does
    /// this as it walks.
    pub fn clear_needs_layout(&self) {
        self.needs_layout.set(false);
    }
}

/// **What a widget can say it shows** ([`Base::relayout_on`], [`Base::repaint_on`]): a signal it
/// holds, or a function reading the signals it depends on.
pub(crate) trait Watched {
    /// A function that reads it, so whoever runs it follows it.
    fn into_read(self) -> Box<dyn Fn()>;
}

impl<T: 'static> Watched for heca_reactive::Signal<T> {
    fn into_read(self) -> Box<dyn Fn()> {
        use heca_reactive::SignalWith;
        Box::new(move || self.with(|_| ()))
    }
}

impl<F: Fn() + 'static> Watched for F {
    fn into_read(self) -> Box<dyn Fn()> {
        Box::new(self)
    }
}

//! **Whether and how a widget is there**: shown, drawn, in front of the page, hit.

use super::layout::LayoutTarget;
use crate::component::Component;

/// **Whether and how a widget is there** — in the layout, drawn, standing in front of the page,
/// holding the keyboard, hit by the pointer, and the cursor over it.
///
/// A child handed over as a [`WidgetModel`](crate::WidgetModel) takes them too, as it takes the
/// arrangement builders: `child.pointer_transparent(true)`.
pub trait PresenceExt: LayoutTarget + Sized {
    /// How this widget arrives and leaves. Defaults to a cut except where a widget
    /// declares its own default. Native extensions can pass `Animation::of(custom)`;
    /// descriptions use a built-in name, such as `"fade"` or `"slide"`.
    /// For attention requested by an event, use [`FlashExt::flash`](crate::FlashExt::flash)
    /// instead. The two can coexist on the same widget.
    ///
    /// ```
    /// use heca_grid_ui::prelude::*;
    /// let caption = Label::new("Updated").animation(Animation::Fade);
    /// ```
    #[heca_grid_ui_macros::prop]
    fn animation(mut self, animation: crate::Animation) -> Self {
        self.layout_target().set_animation(animation);
        self
    }
    /// Label this row with the identity its component knows it by (`"pane:7"`, `"ws:0"`).
    ///
    /// One declaration, three readers: the keyboard cursor, the right-click target, and later the
    /// drag identity. The string is **opaque to the library** — only the component that wrote it
    /// and the host routing back to that component ever interpret it — and it must be stable across
    /// tree rebuilds, which is what lets a cursor survive one. See [`crate::nav`].
    /// **Let the pointer pass through this widget** — it draws, but it is not a target, and nor is
    /// anything inside it (CSS `pointer-events: none`).
    ///
    /// For decoration that stands in for something else: an echo of a value shown inside the
    /// control that owns it. Without it the echo hovers and clicks in its own right, and the
    /// control ends up wearing two highlights.
    fn pointer_transparent(mut self, transparent: bool) -> Self {
        self.layout_target().base_mut().pointer_transparent = transparent;
        self
    }

    /// **What the cursor looks like over this widget** (CSS `cursor`): the nearest widget that
    /// declared one, on the way up from what the pointer is over, decides — see
    /// [`cursor_at`](crate::cursor_at).
    fn cursor(mut self, cursor: crate::cursor::Cursor) -> Self {
        self.layout_target().base_mut().cursor = Some(cursor);
        self
    }

    /// **Lock what is behind this surface** — refuse actions on it while this is up.
    ///
    /// ```ignore
    /// Overlay::new().lock(true).child(my_panel)
    /// ```
    ///
    /// A dialog locks; a map of the working area does not, because picking one of the things behind
    /// it is the point. **Not about pixels** — the map covers every pixel it draws over and still
    /// passes `false` — and not [`overlay_occludes`](crate::Component::overlay_occludes), which is
    /// the geometric question the pointer asks.
    ///
    /// Widgets that know what they are set it themselves; this is for a raw
    /// [`Overlay`](crate::widgets::Overlay). See [`BaseFields::lock`](crate::component::BaseFields::lock).
    fn lock(mut self, yes: bool) -> Self {
        self.layout_target().base_mut().lock = yes;
        self
    }

    /// **Override whether this surface takes the keyboard while it is up.**
    ///
    /// ```ignore
    /// Overlay::new().child(my_panel)                      // derived: open == holds focus == takes keys
    /// my_surface.captures_keyboard(true)                  // say so explicitly
    /// ```
    ///
    /// **Optional, and you almost never want it.** Left alone, the answer is read from the tree
    /// with the same rule the event walk uses — a surface that wants keys holds focus, and every
    /// layer widget binds its open signal to it. Reach for this only when a surface takes the
    /// keyboard in a way the framework cannot see. See
    /// [`BaseFields::captures_keyboard`](crate::component::BaseFields::captures_keyboard).
    fn captures_keyboard(mut self, yes: bool) -> Self {
        self.layout_target().base_mut().captures_keyboard = Some(yes);
        self
    }

    /// **Pressing this widget gives the keyboard to its part named `area`** — HTML's
    /// `<label for>`, for any container.
    ///
    /// ```ignore
    /// Pane::new()
    ///     .keyboard_to("content")
    ///     .child(Grid::new().template_area(["header", "content"]).child([header, content]))
    /// ```
    ///
    /// A press — or a pick, which is a press — anywhere on this widget that lands on nothing that
    /// takes the keyboard itself gives it to **the first thing in that part that does**, whatever
    /// the part holds: a terminal, an editor, a plugin's tree. Nothing inside has to know.
    ///
    /// **When this widget has a pick letter, what it hands the keyboard to needs no second one**:
    /// this widget's letter already reaches it. An unlettered layout never suppresses its content's
    /// letter. Anything else in the
    /// part keeps its letter, and so does a handed-to widget that
    /// [declared a pick of its own](crate::builders::HintExt::on_hint).
    ///
    /// A part with nothing that takes the keyboard — a picture — changes nothing, as a press on
    /// it would. See [`BaseFields::keyboard_to`](crate::component::BaseFields::keyboard_to).
    ///
    /// **In a description** it is the `keyboard_to` prop, a text naming the area — the SDK's
    /// `Style::keyboard_to("body")` — which `realize` writes onto the widget for every kind.
    #[heca_grid_ui_macros::prop]
    fn keyboard_to(mut self, area: impl Into<String>) -> Self {
        self.layout_target().base_mut().keyboard_to = Some(area.into());
        self
    }

    /// Use this control, or its `keyboard_to` content, when the tree has no keyboard owner.
    /// Unlike autofocus, it never takes focus away from another widget. Default false.
    #[heca_grid_ui_macros::prop]
    fn focus_fallback(mut self, yes: bool) -> Self {
        self.layout_target().base_mut().focus_fallback = heca_reactive::signal(yes);
        self
    }

    /// **Run `f` when this widget closes** — by its dismiss key, a choice, a click outside, or its
    /// holder writing `open` false: the change from open to closed, once each time. What a host
    /// takes down with the surface (its layer) goes here, rather than in an effect watching the
    /// surface's flag.
    ///
    /// ```ignore
    /// CommandPalette::new().open(true).on_close(move || layer.remove())
    /// ```
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    fn on_close(mut self, f: impl Fn() + 'static) -> Self {
        self.layout_target().base_mut().on_close = Some(std::rc::Rc::new(f));
        self.layout_target().base_mut().on_close_wired = false;
        self
    }

    /// **Take this widget out of the layout entirely** — CSS `display: none`. Its neighbours close
    /// up, and it is neither painted nor Tab-focused.
    ///
    /// ```ignore
    /// Row::new().hidden(collapsed)
    /// ```
    ///
    /// The field was always here and every widget that folds a subtree writes it
    /// (`ItemGroup`, `DockFrame`, `ChromeRegion`) — but only from *inside itself*, because there
    /// was no builder, so a caller wanting the same thing had to reach for the
    /// [`Visibility`](crate::widgets::Visibility) wrapper. Its described twin `"hidden"` has been
    /// carried by the generic style merge all along, which left the two authoring paths unequal.
    ///
    /// **Its twin is [`visible`](PresenceExt::visible)** — that one keeps the box.
    ///
    /// **The value may change**: besides a `bool` it takes a `Signal<bool>`, a `Memo<bool>` or a
    /// function reading signals (a value derived from others), and the widget follows it — in or
    /// out of the layout from the next frame, nothing rebuilt, no wrapper:
    ///
    /// ```ignore
    /// Label::new("No rooms yet").hidden(move || !rooms.with(Vec::is_empty))
    /// ```
    #[heca_grid_ui_macros::prop]
    fn hidden(mut self, hidden: impl super::IntoLive<bool>) -> Self {
        let hidden = hidden.into_live();
        let base = self.layout_target().base_mut();
        base.declare_hidden(hidden.now_untracked());
        if hidden.changes() {
            // A layout property: the layout pass applies it (`Base::apply_hidden_value`), so a
            // change asks for that pass.
            let watched = hidden.clone();
            base.relayout_on(move || {
                watched.now();
            });
            base.hidden_value = Some(hidden);
        } else {
            base.hidden_value = None;
        }
        self
    }

    /// **Out of the layout while it holds no children** — CSS `:empty { display: none }`. A part
    /// that only has a place when something is in it (a dialog's action row, a list's header)
    /// says so once, and follows its children from then on: a child added or a list that empties
    /// brings it in or takes it out, with no flag kept beside it. A changing
    /// [`hidden`](PresenceExt::hidden) given too still takes it out while it reads `true`.
    ///
    /// ```ignore
    /// Flex::row().area(ACTIONS).hidden_while_empty(true)
    /// ```
    #[heca_grid_ui_macros::prop]
    fn hidden_while_empty(mut self, on: bool) -> Self {
        self.layout_target().base_mut().set_hidden_while_empty(on);
        self
    }

    /// **Whether this widget's ink is drawn**, keeping its box either way — CSS `visibility`.
    ///
    /// ```ignore
    /// StatusDot::error().visible(false)   // the row's layout does not move when it appears
    /// ```
    ///
    /// **The other one is [`hidden`](crate::style::Layout::hidden)** — CSS `display: none`, which
    /// takes the widget out of the layout so its neighbours close up. Reach for that when the space
    /// should collapse, and for this when it must not: a row of four status slots showing one at a
    /// time stays still only if the three quiet ones keep their boxes.
    ///
    /// `BaseFields::visible` has always been on every widget; this is the builder that was missing, so
    /// setting it meant wrapping in a [`Visibility`](crate::widgets::Visibility) — which cannot be
    /// done to a widget a typed container holds, and which a description cannot express at all.
    /// The wrapper stays for a region that is not a widget you can put a builder on.
    ///
    /// **The value may change**, as for [`hidden`](Self::hidden): a `Signal<bool>`, a `Memo<bool>`
    /// or a function reading signals is followed, and the widget's ink comes and goes with it.
    #[heca_grid_ui_macros::prop]
    fn visible(mut self, visible: impl super::IntoLive<bool>) -> Self {
        // A paint property and already a signal: the value writes it directly.
        visible.into_live().show_in(
            self.layout_target().base().visible,
            self.layout_target().base(),
        );
        self
    }
}

impl<T: Component + Sized> PresenceExt for T {}

impl PresenceExt for crate::WidgetModel {}

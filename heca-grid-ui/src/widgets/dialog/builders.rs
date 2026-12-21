//! The builder API: how a [`Dialog`] is assembled — title, body, action buttons, dismissal and
//! open policy — and the overlay and panel it holds from its first builder.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::surface::surface;
use super::*;
use crate::builders::{IntoChildren, Parent};
use crate::style::Length;
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

/// What a dialog does when it is asked to go away — shared by its builder and its overlay.
pub(super) type DismissFn = Rc<RefCell<Option<Box<dyn Fn()>>>>;

#[heca_grid_ui_macros::props]
impl Dialog {
    /// Preferred width of a content-sized panel, relative to its resolved font.
    /// Content may need more room; a narrow viewport may offer less.
    pub const BASELINE_WIDTH: Length = Length::Em(22.0);

    /// A new (closed) dialog titled `title`. Add content with [`child`](Dialog::child) and
    /// buttons with [`action`](Dialog::action), in either order.
    /// Content-sized panels start at a preferred `22em` width, grow for larger content,
    /// and give way to the viewport cap. [`panel_size`](Dialog::panel_size) overrides it.
    pub fn new(title: impl Into<String>) -> Self {
        // Root: a full-size passthrough so the overlay child fills the viewport.
        let mut base = Base::viewport_layer();
        let dismissible = Rc::new(Cell::new(true));
        let on_dismiss: DismissFn = Rc::new(RefCell::new(None));
        let danger = signal(false);
        let panel_style = Rc::new(RefCell::new(crate::style::Style::default()));
        let default_action = Rc::new(RefCell::new(None));
        let surface = surface(
            title.into(),
            base.open,
            danger,
            (&panel_style, &default_action),
            &dismissible,
            &on_dismiss,
        );
        crate::component::wrapped_surface::hold(&mut base, surface);
        Self {
            base: base
                .content_area(BODY_AREA)
                .named_content_area(Self::ACTIONS, ACTIONS_AREA)
                .single_content_area(Self::PRIMARY, PRIMARY_AREA),
            authored_style: crate::style::Style::default(),
            panel_style,
            danger,
            default_action,
            dismissible,
            on_dismiss,
        }
        .padding(DIALOG_PAD)
    }

    /// Give the dialog panel an explicit size instead of letting it hug its content.
    ///
    /// The reason you usually want it: **a [`ScrollRegion`](crate::widgets::ScrollRegion) only
    /// scrolls when its parent bounds it.** A panel that sizes to its content just grows
    /// with a long [`body`](Dialog::body), so nothing overflows and no scrollbar appears.
    /// Give the panel a height and the body scrolls inside it — while the title and the
    /// action row stay put, because only the body is inside the region:
    ///
    /// ```ignore
    /// Dialog::new("Pick a container")
    ///     .panel_size(Length::Percent(0.5), Length::Percent(0.6))   // 50% × 60% of the VIEWPORT
    ///     .body(ScrollRegion::new().child(long_list))       // only the body scrolls
    ///     .action(Button::from("Cancel"))
    /// ```
    ///
    /// `Length::Auto` on width restores content sizing with the baseline; on height it hugs
    /// content. A non-auto width overrides the baseline. A [`Percent`](Length::Percent)
    /// resolves against the **viewport** (the composed [`Overlay`](crate::widgets::Overlay) fills it).
    #[heca_grid_ui_macros::host_only(
        "takes more than one value, which a single property cannot carry"
    )]
    pub fn panel_size(self, width: Length, height: Length) -> Self {
        // syntax-ok: this public sizing builder forwards the caller's two Lengths without resolving either.
        self.width(width).height(height).basis(Length::Auto)
    }

    /// Override the theme's readable width cap. The viewport still limits narrow windows.
    #[heca_grid_ui_macros::prop]
    pub fn panel_max_width(self, width: Length) -> Self {
        self.max_width(width)
    }

    /// Compatibility spelling for [`child`](Parent::child): body content, one or many children.
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn body(self, children: impl IntoChildren) -> Self {
        Parent::child(self, children)
    }

    /// **A destructive question**: the body says its consequence in the theme's danger colour.
    ///
    /// The dialog's own rule, so no caller colours a message by hand: the body gets
    /// [`content_tone(Tone::Danger)`](crate::builders::ToneExt::content_tone), and every text
    /// inside it without a colour of its own follows. The title and the buttons keep theirs — a
    /// destructive button already says so through its own variant.
    ///
    /// Order-free with [`body`](Dialog::body).
    #[heca_grid_ui_macros::prop]
    pub fn danger(self, on: bool) -> Self {
        self.danger.set(on);
        self
    }

    /// Append an action **button** (a real [`Button`](crate::widgets::Button) the caller has
    /// already wired with its `on_click` + hint target). Buttons live in a right-aligned row along
    /// the panel bottom, in call order; the first goes in the [primary](Dialog::PRIMARY) part, the
    /// one Enter presses unless the dialog names another with
    /// [`default_action`](Dialog::default_action).
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    pub fn action(self, button: impl crate::builders::IntoComponent) -> Self {
        let slot = match self.holds_primary() {
            true => Self::ACTIONS,
            false => Self::PRIMARY,
        };
        self.child_in_slot(slot, button)
    }

    /// **Which action the keyboard starts on**, named by that button's `key`.
    ///
    /// ```ignore
    /// Dialog::new("Close pane?")
    ///     .action(Button::from("Cancel").key("cancel"))
    ///     .action(Button::destructive("Close").key("close"))
    ///     .default_action("cancel")          // Enter is the safe one
    /// ```
    ///
    /// The author's call, and only the author's: which button is safe is a fact about *this*
    /// question, not something a framework can infer. It is also the action Enter presses when
    /// nothing focused took it; unset, that is the first declared action.
    ///
    /// It is the composed [`Overlay`](crate::widgets::Overlay)'s [`default_focus`](crate::widgets::Overlay::default_focus), so a dialog and
    /// a surface **composed** from an overlay place the keyboard by the same rule.
    #[heca_grid_ui_macros::prop]
    pub fn default_action(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        if let Some(surface) = crate::component::wrapped_surface::surface_mut(&mut self.base) {
            surface.set_default_focus(&key);
        }
        *self.default_action.borrow_mut() = Some(key);
        self
    }

    /// `false` forces an explicit choice — a press outside is swallowed without dismissing (Esc
    /// still cancels). Pair with a cancel button so there's always a non-destructive way out.
    #[heca_grid_ui_macros::prop]
    pub fn dismissible(self, on: bool) -> Self {
        self.dismissible.set(on);
        self
    }

    /// Set the callback fired when Esc or a press outside requests dismissal (respecting
    /// [`dismissible`](Dialog::dismissible)). The host wires this to its overlay-close path.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_dismiss(self, f: impl Fn() + 'static) -> Self {
        *self.on_dismiss.borrow_mut() = Some(Box::new(f));
        self
    }

    /// Set the initial open state. A dialog born open puts the keyboard on its first control,
    /// without the ring — so Enter works at once, and the ring waits for keyboard navigation.
    #[heca_grid_ui_macros::prop]
    pub fn default_open(mut self, open: bool) -> Self {
        self.base.open.set(open);
        // **Its overlay adopts the state too**, not just the flag: it is up now, with no arrival.
        if let Some(presence) = crate::component::wrapped_surface::presence_mut(&mut self.base) {
            presence.assume_open(open);
        }
        self.place_keyboard_if_open();
        self
    }

    /// **What opens this dialog** — a signal of your own, or the name of an action that opens it.
    ///
    /// ```ignore
    /// let confirming = signal(false);
    /// let d = Dialog::new("Close pane?").body(..).action(..).open(confirming);
    /// confirming.set(true);   // it appears
    /// ```
    ///
    /// See [`IntoOpen`](crate::builders::IntoOpen).
    #[heca_grid_ui_macros::prop]
    pub fn open(self, by: impl crate::builders::IntoOpen) -> Self {
        let own = self.base.open;
        by.into_open().apply(own, Self::follow_open, self)
    }
}

impl Dialog {
    /// The slot its action buttons go in — [`action`](Dialog::action), or
    /// [`child_in_slot`](Parent::child_in_slot) from a description's `slot: "actions"`.
    pub const ACTIONS: &'static str = "actions";

    /// **The primary action's part**, at the head of the action row: one button, the one Enter
    /// presses when the dialog names none. Filled again, the last one wins.
    /// [`action`](Dialog::action) puts the first action here.
    pub const PRIMARY: &'static str = "primary";

    /// Whether the primary part holds its action yet.
    fn holds_primary(&self) -> bool {
        crate::component::area(self, PRIMARY_AREA)
            .is_some_and(|part| !part.base().children.is_empty())
    }

    /// Follow `open`: the dialog's flag, and its overlay's.
    fn follow_open(mut self, open: Signal<bool>) -> Self {
        self.base.bind_open(open);
        if let Some(surface) = crate::component::wrapped_surface::surface_mut(&mut self.base) {
            surface.follow_open(open);
        }
        self.place_keyboard_if_open();
        self
    }

    /// **Up already, the keyboard is placed now**, by the rule an opening follows: on the control
    /// the dialog named, or on its first one without the ring, so Enter works at once. Asked by
    /// every builder that can leave it up, so their order does not matter.
    fn place_keyboard_if_open(&mut self) {
        if !self.base.open.get_untracked() {
            return;
        }
        let named: Option<String> = self.default_action.borrow().clone();
        let Some(surface) = crate::component::wrapped_surface::surface_mut(&mut self.base) else {
            return;
        };
        match named {
            Some(key) => surface.set_default_focus(&key),
            None => surface.focus_first_quiet(),
        }
    }

    /// The caller's panel style, handed to the panel — run on every layout, before the panel lays
    /// itself out, so a size given at any point is the one it is laid out at.
    pub(super) fn share_panel_style(&self) {
        if *self.panel_style.borrow() != self.authored_style {
            *self.panel_style.borrow_mut() = self.authored_style;
        }
    }
}

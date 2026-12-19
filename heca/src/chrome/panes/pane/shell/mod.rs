//! The pane shell — the frame around whatever app is running inside, and the one thing that
//! carries the pane's identity and its pick letter.
//!
//! The pane's only jobs are its hint letter, zoom, float, split and remove. A terminal draws no
//! letters: it is a program running inside the pane, and the pane is the container for every
//! future app.
//!
//! So the shell owns **no content**. A terminal today, a browser or a Neovim GUI later, or a
//! plugin's own tree — each is a child, and none of them has anything to do with the letter.

use heca_core::layout::PaneId;
use heca_grid_ui::widgets::{HintPlacement, Pane as UiPane};
use heca_grid_ui::{
    DragExt, EventExt, HintExt, IdentityExt, LayoutExt, MenuExt, Parent, PlaceExt, PresenceExt,
    StyleExt,
};
use heca_reactive::SignalGet as _;

use super::model::{PanePresentation, PaneShellModel};

/// The app seams the shell binds, travelling as **one group** rather than one argument at a time
/// — so a test can hand it the app's edges and nothing else.
#[derive(Clone)]
pub(crate) struct PaneCallbacks {
    /// What picking this pane does: focus it. Emitted as an `InteractionIntent`, never performed
    /// here — the pane asks, the core does.
    pub(crate) pick: std::rc::Rc<dyn Fn(PaneId)>,
    /// The pane with the keyboard, followed by each frame to light itself up.
    pub(crate) active_pane: heca_reactive::ReadSignal<Option<PaneId>>,
}

/// The pane shell component. Properties are struct fields and the constructor is a struct literal, so a call site reads without counting arguments.
pub(crate) struct PaneShell<'a, C> {
    pub(crate) model: &'a PaneShellModel,
    pub(crate) cb: &'a PaneCallbacks,
    /// An arbitrary component subtree. Any header belongs inside that content.
    pub(crate) content: C,
}

/// The frame's content, independent of the layout or component it contains.
pub(crate) const PANE_CONTENT_AREA: &str = "content";

impl<C: heca_grid_ui::builders::IntoChildren> PaneShell<'_, C> {
    /// Build the retained tree for one pane.
    ///
    /// Returns the `Pane` itself: it says what picking it does, where its letter goes and what
    /// colour that letter is, the same way it says what a click does. There is no wrapper to see
    /// past — which matters twice over. A wrapper round an actionable widget is a SECOND pick
    /// target, so a surface picker offered two letters where the author wrote one; and the pane's
    /// `key` sat inside it, so anything looking for the pane by name found an anonymous wrapper
    /// instead, treated every pane as unbuilt, and rebuilt all of them every frame.
    ///
    /// **The letter is drawn by the framework**, inside `heca_grid_ui::paint_child`, from
    /// `Base::hint_label`. Anything that paints this tree with a direct `.paint(cx)` will show no
    /// letter at all — which is exactly the defect this guards against.
    #[cfg(test)]
    pub(crate) fn build(self) -> UiPane {
        let look = heca_grid_ui::builders::LiveValue::fixed(self.model.presentation());
        self.with_presentation(look)
    }

    pub(crate) fn with_presentation(
        self,
        look: impl heca_grid_ui::builders::IntoLive<PanePresentation>,
    ) -> UiPane {
        let PaneShellModel {
            pane_id,
            frame,
            active_border_color,
            border_width,
            border_radius,
            active_glow,
            ..
        } = *self.model;
        let active_pane = self.cb.active_pane;
        let look = look.into_live();
        let key = self.model.move_modifier;

        let pick = self.cb.pick.clone();
        // **Say what the pick IS, not only what it runs**. The closure emits
        // `InteractionIntent::FocusPane`, which is host-private and opaque to a policy; the intent
        // beside it is the same act as data, so `chrome::active_hint_targets` can ask
        // `route_interaction` whether focusing *this* pane is permitted before spending a letter on
        // it. With a floating pane active it is not, and the pane now gets no letter instead of one
        // that does nothing.
        //
        // It names the built-in `focus_pane` with the argument that action declares, so the letter,
        // a keybinding, a menu entry and RPC all resolve through one `build_action`.
        let picked = focus_pane(pane_id);

        UiPane::new()
            .border_style(frame.into())
            // The seat follows the layout engine's rect. The pane fills its current seat
            // without baking in a size or rebuilding its content when it changes parents.
            .width(heca_grid_ui::Length::FULL)
            .height(heca_grid_ui::Length::FULL)
            .border_color(look.clone().map(|p| p.border))
            .border_width(border_width)
            // **The pane with the keyboard lights itself up** — its own colour and glow at the
            // same width, followed in place; focusing a pane rebuilds and moves nothing.
            .active_border_color(active_border_color)
            .active_glow(active_glow.0, active_glow.1)
            .current(move || active_pane.get() == Some(pane_id))
            .radius(border_radius)
            // What it holds is cut to its round corners, wherever it is drawn — in its column, or
            // as the picture carried under the pointer.
            .overflow(heca_grid_ui::Overflow::Clip)
            // A floating pane covers what is under it, in its own paint: a fill, or a blur of what
            // lies beneath — no host step has to draw either between the panes. A tiled pane
            // wears neither.
            .background(
                look.clone()
                    .map(|p| p.float.and_then(super::model::FloatLook::fill)),
            )
            .blur(
                look.clone()
                    .map(|p| p.float.and_then(super::model::FloatLook::frost)),
            )
            // The pane's own identity, from the data — never a counter, never a position. A pane
            // id is stable across every rebuild, which is what lets a letter stay with the same
            // pane between openings of the picker. **One pane, seen in several places.** The
            // sidebar row and the exposé card show this same pane and declare the same key, so the
            // three of them wear one letter between them.
            .key(crate::chrome::pane_key(pane_id))
            // **Pressing the pane — or picking its letter — types into what runs in it**, whatever
            // that is: the pane hands its keyboard to its content part. So that content needs no
            // letter of its own, and has none; a terminal placed in a dock, handed nothing, keeps
            // its own.
            .keyboard_to(PANE_CONTENT_AREA)
            // **A tiled pane is carried by the window's key and lands beside another** — the
            // framework runs the drag and paints what follows the pointer.
            .draggable_as(
                look.clone()
                    .map(|p| p.float.is_none().then_some(crate::chrome::PANE_DRAG_KIND)),
            )
            .draggable_when(move |held| crate::modifier::held(key, held))
            .accepts_beside(
                look.map(|p| p.float.is_none().then_some([crate::chrome::PANE_DRAG_KIND])),
            )
            // **Clicking a pane focuses it, whichever button.** The action named, not a function
            // handed in — a plugin's widget writes the identical line. It does not claim the
            // click: a declared menu opens only for a right-click nobody took (guarded by
            // `a_widget_that_claims_its_own_right_click_beats_the_declaration`), so claiming it
            // here would suppress menus declared by the pane's content.
            .on_click(move |ev| ev.dispatch(focus_pane(pane_id)))
            .on_right_click(move |ev| ev.dispatch(focus_pane(pane_id)))
            // Shift-right-click opens the pane menu. Its entries come from Heca and plugins
            // that contribute to this menu path.
            .container_context_menu(|_at| {
                heca_grid_ui::widgets::ContextMenu::new("pane").child(
                    heca_grid_ui::widgets::Menu::new("Pane", "What you can do with this pane")
                        .name(crate::chrome::ContextPath::PANE),
                )
            })
            .child(
                heca_grid_ui::widgets::Flex::column()
                    .area(PANE_CONTENT_AREA)
                    .width(heca_grid_ui::Length::FULL)
                    .height(heca_grid_ui::Length::FULL)
                    .child(self.content),
            )
            // Centred over the pane, which is where the letter is today and what the maintainer
            // expects. `TopCenter` is for compact square targets; a pane is the large-target case.
            .hint_placement(HintPlacement::Center)
            // **The letter is the theme's accent, not the pane's.** A pane publishes its border
            // colour as the accent of what it holds; a letter says "press this to go here", which
            // is not a pane state, so it asks for the theme's own accent by meaning.
            .hint_tone(heca_grid_ui::Tone::Accent)
            .on_hint(heca_grid_ui::Hint::of(picked, move || pick(pane_id)))
    }
}

/// **Focus this pane** — the catalogued action, named rather than performed here.
pub(crate) fn focus_pane(pane_id: PaneId) -> heca_view::Intent {
    heca_view::Intent::new("focus_pane").arg("pane_id", heca_view::PropValue::Int(pane_id.0 as i64))
}

#[cfg(test)]
mod tests;

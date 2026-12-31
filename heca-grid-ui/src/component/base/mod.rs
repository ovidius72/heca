//! **What every widget holds**: the [`Base`] each one embeds.

use super::*;

mod appearance;
mod children;
pub(crate) use children::OneSlot;
mod geometry;
mod hit;
mod init;
mod interaction;
mod motion;
mod observation;
mod presence;
mod sizing;
#[cfg(test)]
mod tests;

/// A literal name can suppress fallback by being empty. A text leaf always reports its
/// current value, including an empty string.
pub(crate) enum AccessibleName {
    Literal(std::borrow::Cow<'static, str>),
    Text(Signal<String>),
    /// An icon-only control names the glyph it currently displays.
    Glyph,
}

/// Which carried sources a drop target takes, by their identity ([`BaseFields::accepts_from`](crate::component::BaseFields::accepts_from)).
pub type SourceRule = std::rc::Rc<dyn Fn(&str) -> bool>;

/// **How strong a widget's press flash is drawn, read from the theme** — a function of the theme,
/// not a number taken from it, so a theme reload re-weighs a widget already on screen.
pub type PressStrength = fn(&crate::theme::Theme) -> f32;

/// The controls' press flash strength — what a widget that declares none of its own shows.
pub(crate) fn control_press(theme: &crate::theme::Theme) -> f32 {
    theme.colors.widgets.control.flash
}

/// **What a widget is when its author writes no `display`** — see [`Base::is_contents`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum OwnDisplay {
    /// A box, as every container and control.
    #[default]
    Box,
    /// No box of its own until its author gives it one: a wrapper that only adds behaviour to what
    /// it holds.
    Contents,
    /// **A placed `View`**, by its name — never a box: it is its `render()`'s root, and the
    /// properties written where it is placed are laid on that root.
    View(&'static str),
}

/// State shared by every component. Concrete widgets embed this.
///
/// **One pointer wide.** Its fields live in their own allocation ([`BaseFields`]) and are read
/// and written through it as `base.style`, `base.children`…, so a widget stays small however much
/// a widget learns, and a builder chain moves a pointer, not the whole state: a page written as one
/// long expression never runs out of stack.
pub struct Base(Box<BaseFields>);

impl std::ops::Deref for Base {
    type Target = BaseFields;
    fn deref(&self) -> &BaseFields {
        &self.0
    }
}

impl std::ops::DerefMut for Base {
    fn deref_mut(&mut self) -> &mut BaseFields {
        &mut self.0
    }
}

/// **The fields of a [`Base`]**, kept behind its pointer. Read them as `base.style`,
/// `base.children`…; nothing names this type.
pub struct BaseFields {
    /// Layout + visual style.
    pub style: Style,
    /// Absent for flex. Even a grid without explicit tracks has a template.
    pub(crate) grid: Option<Box<crate::style::GridTracks>>,
    /// Optional viewport constraint, kept apart from the author's max-height.
    row_limit: Option<Box<geometry::RowLimit>>,
    /// Dimensions to use only where the author left the layout automatic.
    sizing: Option<Box<sizing::Sizing>>,
    /// An input surface that differs from this node's layout box.
    hit: Option<Box<hit::Region>>,
    /// **What it draws round its box** — the edges it may paint, read by its paint for their width
    /// and by the layout for the room they take ([`Outline`]). Default:
    /// the border its style carries.
    pub outline: crate::component::Outline,
    /// Optional semantic flash, drawn by the shared paint walk over this widget.
    pub flash: Option<crate::FlashHandle>,
    pub(crate) attention_run: std::cell::OnceCell<Box<crate::animation::pulse::Pulse>>,
    pub(crate) press_run: Option<Box<crate::animation::pulse::Pulse>>,
    /// **Its press flash** — lit by the framework when this control is the one that uses an event,
    /// timed by the flash service, and drawn by the framework over it. No widget triggers, advances
    /// or draws it; one that shows its press its own way reads [`Base::press_amount`].
    pub(crate) press: Option<crate::FlashHandle>,
    /// **How strong its press flash is drawn** — a reading of the theme, so a reload re-weighs it.
    /// The controls' own strength unless the widget declares another with
    /// `BaseFields::press_strength`; `None` draws no flash (a link).
    pub(crate) press_strength: Option<PressStrength>,
    /// **Whether it is drawn dimmed while disabled** — the form controls' look (the browser's
    /// own `:disabled` style for a control). Off unless the widget declares it with
    /// `BaseFields::dims_when_disabled`.
    pub(crate) dims_when_disabled: bool,
    /// **Whether it is ringed while the keyboard has it** — CSS `:focus-visible`'s outline. On by
    /// default, so every focusable widget shows it; `BaseFields::focus_ring``(false)` is CSS
    /// `outline: none`, for a surface that shows focus its own way (a dialog, a terminal).
    pub(crate) focus_ring: bool,
    /// **A control** — a button, a row, a switch: one keyboard stop and one click target as soon as
    /// something listens to its click, and the state layer of one. Declared by the control in its
    /// constructor (`Base::new().control(true)`); a container that listens to clicks (to focus
    /// itself) stays a container.
    pub(crate) control: bool,
    /// **Whether the control takes the press for its whole box**, so its content never sees it.
    /// `true` by default; a control holding controls of its own — a notification card with its
    /// buttons — says `false`, so those still take their own press.
    pub(crate) whole_press: bool,
    /// **Kept in view while this is true**, as well as while the keyboard has it — the cursor a
    /// list moves onto a row, the focus of the field a caret is in. Set with
    /// `Base::reveal_while`.
    pub(crate) reveal_while: Option<Signal<bool>>,
    /// **Kept in view only while this is true** — `false` while the mouse moved the cursor (what
    /// the pointer is on is in view already). Set with `FocusExt::reveal_when`.
    pub(crate) reveal_allowed: Option<Signal<bool>>,
    /// **The reveal gate in force** — its own [`reveal_allowed`](Self::reveal_allowed), else the
    /// nearest ancestor's, resolved by the layout pass (CSS-style inheritance).
    pub(crate) reveal_gate: Option<Signal<bool>>,
    /// **The tone of its focus ring** — CSS `outline-color`, set with `BaseFields::focus_ring_tone`.
    /// `None` takes the theme's ring.
    pub(crate) focus_ring_tone: Option<crate::Tone>,
    /// **The colour of the text inside this widget, by meaning** — CSS's inherited `color`, the
    /// one place it is held. Set only by [`content_tone`](crate::builders::ToneExt::content_tone),
    /// fixed or followed; `None` (or a value of `None`) keeps the surrounding content colour.
    ///
    /// Everything inside that paints text or a glyph without a colour of its own — a `Label`, an
    /// `Icon` — uses it; a control that colours its own content (a `Button`, a selected `Choice`)
    /// keeps its own. Named as a [`Tone`](crate::Tone) rather than a colour because a widget has no
    /// theme until paint. Applied to the subtree by `paint_child`, so nothing inside opts in.
    pub(crate) content_tone: Option<Signal<Option<crate::Tone>>>,
    /// The accent when its source is live; fixed accents stay in the serializable visual style.
    pub(crate) live_accent: Option<crate::builders::LiveValue<crate::Color>>,
    pub(in crate::component) content_style: Option<super::content_style::Resolve>,
    pub(crate) accessible_name: Option<AccessibleName>,
    /// What runs when this widget closes — see [`PresenceExt::on_close`](crate::builders::PresenceExt::on_close).
    /// Wired to [`open`](Self::open) on the first tick, once every builder has run.
    pub(crate) on_close: Option<std::rc::Rc<dyn Fn()>>,
    /// Whether [`on_close`](Self::on_close) is listening yet.
    pub(crate) on_close_wired: bool,
    /// This component's node in the layout tree (set during layout).
    pub node: Option<taffy::NodeId>,
    /// Which retained layout tree [`node`](Self::node) belongs to, so a component moved in from
    /// another tree is not taken for a node of this one.
    pub(crate) layout_tree: Cell<u64>,
    /// What this tree remembers of its last layout — only a root holds one.
    pub(crate) layout_cache: RefCell<Option<Box<crate::layout::RetainedLayout>>>,
    /// Absolute bounds in logical pixels, filled in after layout.
    pub bounds: Rectangle,
    pub(crate) observed_box: std::cell::OnceCell<Signal<Option<Rectangle>>>,
    pub(crate) subtree_layout_changed: bool,
    /// The region of a pin constructed before placement. A factory receives the same value directly.
    pub(crate) pinned_to: Option<Signal<Option<crate::widgets::PinnedScroll>>>,
    /// Whether this component is rendered.
    pub visible: Signal<bool>,
    /// Whether this component is disabled — dimmed, non-interactive, and skipped
    /// by focus traversal. A common, base-level property every widget inherits.
    pub disabled: Signal<bool>,
    /// Whether this component currently holds keyboard focus.
    ///
    /// Written only through the focus door ([`Base::focus`] / [`Base::blur`] and the signal a
    /// widget follows, [`Base::follow_focus`]); read it, never set it.
    pub focused: Signal<bool>,
    /// Who focused this widget last, and the host signal it follows, if any. See
    /// [`FocusDoor`](crate::focus::FocusDoor).
    pub(crate) focus_door: crate::focus::FocusDoor,
    /// Whether the focus ring should show — true for keyboard focus, false for
    /// mouse focus (focus-visible behavior).
    pub focus_visible: Signal<bool>,
    /// Whether this component **opts into keyboard focus**. Defaults to `false`;
    /// interactive widgets set it `true` — in their constructor (always-focusable
    /// controls) or when a click/activate callback is wired (conditionally
    /// interactive rows/buttons). The [`Component::focusable`] trait default
    /// combines it with [`disabled`](Self::disabled): a widget is focusable iff
    /// `focusable && !disabled`, so widgets no longer re-implement that boilerplate.
    /// A genuinely dynamic widget (e.g. an overlay focusable only while open) still
    /// overrides [`Component::focusable`] instead of setting this flag.
    pub focusable: bool,
    /// Whether this widget is the **only** focus target in its subtree: focus traversal does not
    /// descend past it, so its children can never be Tab-focused.
    ///
    /// Set by **controls that compose their content from children** — a
    /// [`Button`](crate::widgets::Button) is one click target and one Tab stop no matter what it
    /// holds. Without this, a focusable descendant (say a `Toggle` used as decoration) would take
    /// its own Tab stop while being click-dead, because the control consumes the press in its own
    /// `event` and never routes it to children. That mismatch — focusable but inert — is the bug
    /// this prevents.
    ///
    /// Honoured by [`focus`](crate::focus) traversal. Orthogonal to
    /// [`Layout::hidden`](crate::style::Layout::hidden), which removes a subtree from layout *and*
    /// focus; a barrier keeps the subtree visible and laid out, and only stops focus descent.
    pub focus_barrier: bool,
    /// **The pointer passes straight through this widget** (CSS `pointer-events: none`).
    ///
    /// For content that is *decoration standing in for something else*: a `Select`'s chosen option
    /// is echoed inside the closed trigger, and while it stands there it is not an option you can
    /// pick — the trigger is the control. Left as a target it hovered on its own, so the text lit
    /// up and the chevron beside it did not: one control wearing two highlights.
    ///
    /// It is about **input, not paint** — the widget still draws — and it applies to the whole
    /// subtree, because a decoration's children are decoration too.
    pub pointer_transparent: bool,
    /// Explicit Tab-order index (like HTML `tabindex`). Focusables with an index
    /// are visited first in ascending order; those without (`None`) follow in
    /// tree position order. Set via
    /// [`LayoutExt::tab_index`](crate::builders::LayoutExt::tab_index).
    pub tab_index: Option<i32>,
    /// Child components, laid out by this component's flex container.
    pub children: Vec<crate::WidgetModel>,
    /// This widget **can be dragged**, and what is dragged is [`key`](Self::key) — the identity it
    /// already declares about itself. Universal opt-in via
    /// [`DragExt::draggable`](crate::builders::DragExt::draggable); resolved generically
    /// by [`drag::source_at`](crate::drag::source_at).
    ///
    /// It used to carry an opaque id handed out by a host registry, and a closed list of which
    /// surfaces were allowed to drag at all. Both are gone: a row said who it was twice, and a
    /// plugin's row could say it neither time — it could not be added to a list that is an enum in
    /// our source, so it could never be dragged. A widget with no `key` is not a drag source,
    /// because there would be nothing to name what was picked up.
    pub draggable: bool,
    pub(crate) drag_without_kind: bool,
    /// **When a press may pick this widget up** — `None` is always. Set with
    /// [`DragExt::draggable_when`](crate::builders::DragExt::draggable_when). Asked when
    /// a drag would *start* only: one already in flight is never cancelled by the rule going false.
    pub drag_gate: Option<std::rc::Rc<dyn Fn(Modifiers) -> bool>>,
    /// **What this widget is, when it is dragged** — an opaque word its component chose
    /// (`"pane"`, `"column"`, `"docker.container"`). Set with
    /// [`DragExt::draggable_as`](crate::builders::DragExt::draggable_as); `None` means it
    /// says nothing about itself and every target takes it.
    ///
    /// It is deliberately a free string and not a list the library knows: a closed set is one a
    /// plugin cannot join, and the same shape a row already uses to say what its right-click menu
    /// is about.
    pub drag_kind: Option<String>,
    /// **Show the small chip under the pointer while it is carried**, instead of a picture of this
    /// widget. See [`DragExt::drag_chip`](crate::builders::DragExt::drag_chip).
    pub drag_chip: bool,
    /// **Picked up only by its handle.** A press elsewhere in it does not start a drag of it; a
    /// press on a widget marked [`drag_handle`](Self::drag_handle) inside it does. Set with
    /// [`DragExt::drag_by_handle`](crate::builders::DragExt::drag_by_handle), fixed or followed.
    pub drag_by_handle: heca_reactive::Signal<bool>,
    /// **This widget is a handle** — a press on it picks up the nearest enclosing widget that is
    /// [`drag_by_handle`](Self::drag_by_handle). Set with
    /// [`DragExt::drag_handle`](crate::builders::DragExt::drag_handle).
    pub drag_handle: bool,
    /// This widget **accepts drops**, identified the same way — by its [`key`](Self::key).
    /// Universal opt-in via
    /// [`DragExt::drop_target`](crate::builders::DragExt::drop_target); resolved
    /// generically by [`drag::resolve_at`](crate::drag::resolve_at).
    pub drop_target: bool,
    pub(crate) drop_without_beside: bool,
    /// **What this widget takes onto itself**, by the same words — with a real middle: before it,
    /// onto it, after it. With [`accepts_beside`](Self::accepts_beside) also empty it takes
    /// anything, which is what a target that says nothing gets. Set with
    /// [`DragExt::accepts`](crate::builders::DragExt::accepts).
    ///
    /// A target that refuses is not offered: the walk skips it and keeps looking outward, so
    /// nothing is drawn over something that would then do nothing. That mismatch is what this
    /// exists to end — the line said yes and the release said no, because the drawing and the rule
    /// lived in different places.
    pub accepts: Vec<String>,
    /// **What this widget takes only beside itself** — as a sibling in an ordered list, where
    /// "onto" means nothing: a column dropped on a column is a reorder and can only land before or
    /// after, so for these kinds the target reads as two halves and the insertion line flips at the
    /// midpoint.
    ///
    /// **Per kind**, beside [`accepts`](Self::accepts): a workspace row takes a pane *onto* itself
    /// and another workspace *beside* itself, and each is read its own way. Set with
    /// [`DragExt::accepts_beside`](crate::builders::DragExt::accepts_beside).
    pub accepts_beside: Vec<String>,
    /// **Which sources it takes**, by what was carried — on top of the kinds. Set with
    /// [`DragExt::accepts_when`](crate::builders::DragExt::accepts_when); `None` takes any source of
    /// a kind it accepts.
    pub accepts_from: Option<SourceRule>,
    /// When set, this widget is a **navigable row** carrying its own identity: the keyboard cursor,
    /// the right-click target and the drag are three readers of this one declaration.
    ///
    /// A string the component chose about *itself*, so it
    /// survives a tree rebuild. Universal opt-in via
    /// [`IdentityExt::key`](crate::builders::IdentityExt::key); enumerated by
    /// [`nav::collect_keys`](crate::nav::collect_keys) and hit-tested by
    /// [`nav::key_at`](crate::nav::key_at). Opaque here — nothing in this library parses it.
    pub key: Option<String>,

    /// **The grid area this node belongs in** — CSS `grid-area: title`, said by the child about
    /// itself rather than written into it by its parent.
    ///
    /// It lives here beside [`key`](Self::key) rather than in [`Style`] because a name is a
    /// `String` and `Layout` is `Copy`. Resolved during layout against the template of whichever
    /// grid turns out to hold it, so a child can be built before its parent exists — and a template
    /// change replaces no children.
    pub grid_area: Option<String>,

    /// **This node was seated as a surface** — placed above the page rather than laid out in it.
    /// A host sets it when it seats one; no author ever writes it and no widget behaves
    /// differently for having it.
    ///
    /// It buys one rule, and the rule is the browser's: a surface **passes the pointer through
    /// where it covers nothing**, exactly as `pointer-events: none` on a positioned wrapper does,
    /// while its children keep taking what lands on them. Right-click still opens the menu of
    /// whatever is under the cursor.
    ///
    /// It exists because a surface's *box* is routinely much bigger than what it draws — a
    /// notification stack spans the window so a corner can mean the screen's corner, and a
    /// decorator wrapped around one hugs it and spans the window too. Left to the box, an empty
    /// invisible surface swallows every press in the application and nothing anywhere fails
    /// Fixing the widgets one at a time does not end it: the next surface, or the next decorator
    /// over one, brings it back, and its author had no way to know they were meant to think about
    /// it.
    ///
    /// A surface that *wants* to swallow says so where it already says it —
    /// [`overlay_occludes`](Component::overlay_occludes), which `Overlay::blocking(true)` answers
    /// for the whole viewport. So the cost to an author is nothing, and the cost of forgetting is
    /// nothing.
    pub surface: bool,

    /// **How this component arrives and leaves** — every component, not only the panel-shaped ones.
    ///
    /// [`visible`](crate::component::BaseFields::visible) says whether it is on screen. This says whether it is *coming or
    /// going*, and it is the pair that makes [`show`](Component::show) /
    /// [`close`](Component::close) / [`toggle`](Component::toggle) mean something on a `Select`, a
    /// `Button`, a pane, a dock — anything — rather than only on the two widgets that happened to
    /// embed it.
    ///
    /// It lived on `Overlay` and on the toast card, which meant showing and closing was a
    /// *surface* capability: a `Dialog` had to hand-write five methods forwarding to the overlay it
    /// composed, a `ContextMenu` and a `CommandPalette` could not forward at all because they are
    /// their own panels, and anything anyone composed later had to discover the same thing and copy
    /// the same code. A rule a caller has to remember is the bug (AGENTS.md, pre-flight rule 2), so it is
    /// here, once, and nobody forwards anything.
    ///
    /// A component that declares no animation cuts — costing nothing and needing no special case.
    pub presence: crate::animation::Presence,

    /// **Is this component up?** — the flag [`show`](Component::show) and
    /// [`close`](Component::close) raise and lower, on every component.
    ///
    /// Distinct from [`visible`](crate::component::BaseFields::visible), and the two are not interchangeable: `visible` is
    /// "render me if my parent renders", while this is "this thing is up". An `Overlay` that is
    /// closed must stay **laid out** — its panel keeps its box so it can be measured, hit-tested
    /// and shown again without a reflow — so it cannot express being closed by not being visible.
    ///
    /// It was a private signal on `Overlay`, which is why showing and closing was a capability only
    /// overlay-shaped widgets had. Here, a `Select`, a `Button`, a pane and a dock are shown and
    /// closed by the same call, and a widget that composes another hands this one flag down instead
    /// of keeping a second copy in step.
    pub open: heca_reactive::Signal<bool>,

    /// **A surface seated above the page under this name** — a dialog, a menu, a palette — written
    /// only by [`seat_surface`](Base::seat_surface) and read through
    /// [`surface_seat`](Base::surface_seat). The keyboard walks read it on the node: a key, a
    /// right-click menu or an action in a surface is the surface's, and closing it hands the
    /// keyboard back to what opened it.
    pub(crate) seat: Option<String>,
    /// **Where a caller's children go** — HTML `<slot>` and `<slot name="..">`: for each slot, the
    /// area of one of this widget's own parts. `None` is the default slot, the one
    /// [`Parent::child`](crate::builders::Parent::child) fills; a name is a slot
    /// [`Parent::child_in_slot`](crate::builders::Parent::child_in_slot) fills. Empty, children
    /// are this widget's own. Set by [`content_area`](Base::content_area),
    /// [`named_content_area`](Base::named_content_area) and
    /// [`single_content_area`](Base::single_content_area).
    pub(crate) content_areas: Vec<ContentArea>,
    /// **Out of the layout while it holds no children** — CSS `:empty { display: none }`. Set by
    /// [`hidden_while_empty`](crate::builders::PresenceExt::hidden_while_empty), applied by the
    /// layout pass with the rest of `hidden`.
    pub(crate) hidden_while_empty: bool,
    /// **Is what is behind this surface still reachable?** — `true` locks it.
    ///
    /// While a surface is locked, actions on whatever it stands in front of are refused. A dialog
    /// locks: it is asking a question, so nothing behind it should be touched until you answer. A
    /// map of the working area does **not** lock — it is drawn over everything, but its whole
    /// purpose is to let you choose one of the things behind it, and locking made it refuse every
    /// act on the very thing it exists to pick.
    ///
    /// ⚠️ **It is not about pixels**, which is what the old name (`covers_content`) kept implying.
    /// The map covers every pixel it draws over and still sets this `false`.
    ///
    /// ⚠️ Nor is it [`overlay_occludes`](Component::overlay_occludes), which is the *geometric*
    /// question the pointer asks: did this widget cover that point. Locking is about what may
    /// happen, not what was drawn.
    ///
    /// A named surface sets this for itself — a `Dialog` locks because it is a dialog. Reach for
    /// the builder on a raw [`Overlay`](crate::widgets::Overlay), which is the piece a new kind of
    /// surface is built from.
    pub lock: bool,
    /// **Does this surface take the keyboard while it is up?** — the coarse half of layering.
    ///
    /// **`None` means "ask the tree", and that is the answer you want.** A surface that wants keys
    /// *holds focus*: `Overlay`, `ContextMenu` and `CommandPalette` bind their open signal to
    /// [`focused`](Self::focused), which is the whole of how an open layer takes the keyboard. So
    /// an open overlay derives `true` and an ambient one — a toast stack, which holds no focus
    /// because nothing in it is typing — derives `false`, and **neither author writes anything**.
    ///
    /// `Some(v)` overrides that, for a surface whose keyboard story the framework cannot see. It is
    /// deliberately an override and not the default: an unconditional `true` here would make every
    /// ambient surface the active context, and a toast would suppress every letter behind it — the
    /// failure this file's `lock` note also describes.
    ///
    /// ⚠️ **Do not turn this into a plain `bool`.** `routes_own_subtree`, `takes_raw_keys` and
    /// `takes_text_input` were exactly that and were deleted: a second thing to set is a second
    /// thing to get wrong, and it disagrees silently with where the keys actually go.
    pub captures_keyboard: Option<bool>,
    /// **Which enclosing region this subtree belongs to** — a panel, a dock, a tab group, whatever
    /// the host calls the thing that holds rows. Universal opt-in via
    /// [`IdentityExt::scope_key`](crate::builders::IdentityExt::scope_key); hit-tested by
    /// [`focus::page_scope`](crate::focus::page_scope). Opaque here, exactly like `key`.
    ///
    /// A *separate* field rather than a flavour of `key` because the two answer different
    /// questions about the same point: `key` says which **row**, this says which **region
    /// containing rows**, and a host commonly wants both from one press. Folding them together
    /// would also make a region turn up in `collect_keys` as a steppable row, which it is not.
    pub scope_key: Option<String>,
    /// **This region holds the keyboard for everything inside it** — a list with its own cursor,
    /// where `Enter` means "the row the cursor is on", never "the row that was last clicked".
    ///
    /// A press inside it gives the keyboard to the region, not to the control under the pointer
    /// (the control still gets its click), and taking the keyboard into it never hands it on to a
    /// control inside. Set with [`FocusScope::keeps_keyboard`](crate::widgets::FocusScope::keeps_keyboard).
    pub keeps_keyboard: bool,
    /// **Pressing this widget gives the keyboard to its part named this** — what HTML's
    /// `<label for>` does for a field. The first thing in that part that takes the keyboard gets
    /// it, whatever the part holds, and wears no pick letter of its own: this widget's letter
    /// already reaches it. Set with
    /// [`PresenceExt::keyboard_to`](crate::builders::PresenceExt::keyboard_to).
    pub keyboard_to: Option<String>,
    /// Take the keyboard only when the shown tree has no owner, using `keyboard_to` when set.
    /// Does not override a dock, an overlay, or any other focused control. A live value: a widget
    /// can hand it one that follows its own state (a pane is the fallback while it is active).
    pub focus_fallback: Signal<bool>,
    /// Resolved font size in logical px, written by the layout pass: the widget's
    /// own `style.font_size` if it set one (> 0), otherwise the theme's base font.
    /// Widgets read **this** for text + size, so a global font flows in for free.
    pub font: f32,
    /// **Resolved weight of its text**, written by the layout pass as CSS inherits `font-weight`:
    /// its own when it declares one (`weight_value`), else its parent's.
    /// Text reads **this**, so a row that publishes bold makes every text inside it bold — and is
    /// measured bold, so nothing is cut.
    pub font_weight: crate::style::FontWeight,
    /// Text-field metrics inherited from the layout theme.
    pub input_style: heca_theme::InputStyle,
    /// Dialog sizing supplied by the shared theme/layout path.
    pub dialog_style: heca_theme::DialogStyle,
    /// **The tree's own base font**, written by the layout pass — before any widget's size variant
    /// scales it.
    ///
    /// [`font`](Self::font) is what this widget draws its *content* at, and a size variant is meant
    /// to scale that. What a widget floats *beside* itself is different: a tooltip bubble is a
    /// small panel belonging to the surface, not a part of the control, so an emphasized button was
    /// getting an emphasized bubble — the header step's text instead of an identical tip's on the
    /// button next to it
    pub root_font: f32,
    /// The **viewport the tree was laid out against**, written by the layout pass.
    ///
    /// A widget that draws a floating panel has to clamp it on screen, and it used to learn the
    /// viewport from `PaintCx` — one pass *after* the layout that placed the panel. So the first
    /// frame placed it against a stale size and the next one corrected it, and a context menu
    /// visibly jumped after it appeared. The engine already knows the size it was told to compute
    /// against; this is that size, available at the moment placement happens.
    pub viewport: Size,
    /// Hover, capture, click-run and drag state, kept by the pointer router (see
    /// [`crate::pointer`]). A widget reads `pointer.hovered`; nothing else here writes it.
    ///
    /// It lives on the widget rather than in a router the host owns, so several mounted trees
    /// never share a hover or a capture, and a widget dropped mid-gesture takes its own state with
    /// it instead of stranding a press somewhere.
    pub pointer: crate::pointer::PointerState,
    /// This widget's registered event handlers, keyed by [`EventKind`] — what
    /// [`EventExt`](crate::builders::EventExt) writes and [`dispatch`](fn@crate::dispatch) runs. `None` until
    /// the first one is registered, which is the common case and costs a null pointer.
    pub handlers: Option<Box<Handlers>>,
    /// Opaque input storage owned by the mounted declaration and interpreted by its realizer.
    pub props: Option<Box<dyn std::any::Any>>,
    /// Whether this widget **only arranges its children** — see [`Base::container`]. A layout-only
    /// widget claims the pointer on its own box only where it declares or paints something.
    pub layout_only: bool,
    /// The version of what this child was built from, when a parent that keeps its children
    /// across passes built it from one — see
    /// [`reconcile_keyed`](crate::reconcile::reconcile_keyed).
    pub built_from: Option<String>,
    /// What the cursor looks like while the pointer is over this widget — see
    /// [`cursor_at`](crate::cursor_at). `None` leaves it to what holds this widget.
    pub cursor: Option<crate::cursor::Cursor>,
    /// **The context menu this widget carries**, built fresh each time it is triggered.
    ///
    /// A universal slot like [`key`](Self::key) and [`draggable`](Self::draggable), so
    /// an `Icon`, a `Label` and a plugin's own widget carry one on the same terms as a `Row`. A
    /// right-click, or the host's `open_context_menu` action, walks **outwards** to the nearest
    /// widget that has one — see [`crate::menu`] for the whole model. Written with
    /// [`MenuExt::context_menu`](crate::builders::MenuExt::context_menu).
    ///
    /// Produces the [`ContextMenu`](crate::widgets::ContextMenu) to show. A factory, so a menu
    /// whose rows depend on state the tree is not rebuilt on is current when it opens, and so a
    /// composed row's subtree can be built again on the second right-click. A plain value is
    /// wrapped in one — see
    /// [`IntoContextMenu`](crate::builders::IntoContextMenu).
    ///
    /// The **menu inside it is content**: the same [`Menu`](crate::widgets::Menu) value could be
    /// shown by a menu bar instead. What makes it a *context* menu is being here — attached to a
    /// widget, opened by a right-click or the keyboard action.
    pub context_menu: Option<Box<dyn Fn(heca_core::layout::Point) -> crate::widgets::ContextMenu>>,
    pub(crate) container_menu: bool,
    pub container_actions: Vec<crate::widgets::MenuItem>,
    /// **The item the keyboard acts on while this widget holds focus** — the identity
    /// ([`focus_id`](Base::focus_id)) of a widget elsewhere in the tree, as the DOM's
    /// `aria-activedescendant`. A palette's query field keeps
    /// the focus while the arrows move a selection in the list beside it; the keyboard's menu
    /// action opens the selected row's menu, not the field's. Written with
    /// [`active_descendant`](crate::builders::FocusExt::active_descendant).
    pub active_descendant: Option<std::rc::Rc<dyn Fn() -> Option<u64>>>,
    /// **What a leader-key pick does to this widget, when that differs from acting on it** —
    /// written with [`on_hint`](crate::builders::HintExt::on_hint), on any widget.
    ///
    /// It is the **override**, not the switch. Being pickable is not opt-in: anything actionable is
    /// offered a letter and picking it does what clicking it does. This says a
    /// pick does something *else* — heca's sidebar row activates the pane and leaves the sidebar on
    /// a click, and stays in the sidebar on a pick.
    ///
    /// There is no id to register and no registry to reach; the declaration lives on the widget and
    /// the collector reads it out of the laid-out tree.
    ///
    /// **The builder is on every widget**. It used to be on
    /// [`KeyHint`](crate::widgets::KeyHint) alone, which put the two facts about a target — who it
    /// is and what picking it does — on two different nodes, and which of them was on top depended
    /// on how the tree was built. That is why the matching code had to search both up and down, and
    /// why sidebar letters kept failing with no error. `KeyHint` stays as a decorator for a
    /// **region that is not a widget you can put a builder on**, and nothing else.
    pub hint: Option<crate::hint::Hint>,
    /// Where intents from this widget's subtree go, if this widget says
    /// ([`on_dispatch`](crate::builders::EventExt::on_dispatch)).
    pub dispatch_handler: Option<crate::intent::DispatchHandler>,
    /// The route this widget's intents take: its own, else the nearest container's above it.
    /// Filled in by the layout pass, the first moment a widget knows what holds it.
    pub dispatch_to: Option<crate::intent::DispatchHandler>,
    /// **Which pickers this target belongs to.** Empty — the default — means the ordinary one:
    /// `prefix+/`, the picker that letters everything actionable.
    ///
    /// A surface can have more than one verb over the same tree. The exposé's cards mean *go
    /// there* and their ⊠ icons mean *remove that*, and a picker that letters both at once gives
    /// you sixteen letters where you wanted eight — with the wrong half able to delete what you
    /// meant to jump to. So a target names the scopes it answers to and a picker names the one it
    /// letters, and each hands out letters for its own set.
    ///
    /// Written with [`hint_scope`](crate::builders::HintExt::hint_scope), one line on the
    /// widget beside the declaration it scopes:
    ///
    /// ```ignore
    /// IconButton::new(Glyph::X).on_hint(remove(id)).hint_scope(["close"])
    /// ```
    ///
    /// **A scoped target drops out of the ordinary picker**, which is the property that makes this
    /// usable for more than the exposé: a column in the workspaces dock is a *destination* for
    /// "move a pane to a column", not somewhere `prefix+/` should send you, and saying so is one
    /// line rather than a rule the picker has to carry about columns.
    ///
    /// A target may name several scopes and then belongs to each of those pickers.
    pub hint_scopes: Vec<String>,
    /// **The scope this node's own picker letters**, when it is one — set by
    /// [`KeyHintGroup::scope`](crate::widgets::KeyHintGroup::scope).
    ///
    /// It lives here rather than on the widget so a walk can see it without knowing what a
    /// `KeyHintGroup` is: a picker stops descending into a nested picker that letters a different
    /// scope, and that rule belongs to the walk, not to one widget's type.
    pub picker_scope: Option<String>,
    /// **What this widget says on hover.** `None` — the default — means it says nothing and costs
    /// nothing.
    ///
    /// Declared with [`tooltip`](crate::builders::TooltipExt::tooltip), on **every** widget, and
    /// the framework does the rest: the reveal is timed from the hover clock the pointer router
    /// already keeps, and the bubble is drawn in [`paint_child`] beside the hint letter and the
    /// drag feedback.
    ///
    /// It used to be a wrapper placed *around* a widget, so the rule lived in every caller's
    /// discipline — and a widget held in a typed container could not be wrapped at all without
    /// ceasing to be what the container accepts. The same move the pick declaration made when it
    /// left [`KeyHint`](crate::widgets::KeyHint) for every widget.
    pub tooltip: Option<crate::widgets::tooltip::Tip>,
    /// The last bubble belongs to this placement even when the declaration is removed.
    pub(crate) last_bubble: Cell<Option<Rectangle>>,
    /// **May this widget be offered a letter at all?** `true` for everything, until a caller says
    /// otherwise with [`hintable(false)`](crate::builders::HintExt::hintable).
    ///
    /// It exists because being pickable is **not** opt-in: anything actionable gets a letter, so
    /// the only thing left to say is "not me". Setting it `true` does nothing — a widget nobody can
    /// act on has nothing for a letter to run.
    pub hintable: bool,
    /// **Can the user act on this widget — click it, or activate it from the keyboard?**
    ///
    /// Set by whichever builder wires the action up, whatever it is called: the generic
    /// [`on_click`](crate::builders::EventExt::on_click) /
    /// [`on_double_click`](crate::builders::EventExt::on_double_click) /
    /// [`on_key_down`](crate::builders::EventExt::on_key_down) /
    /// [`on_key_up`](crate::builders::EventExt::on_key_up), and the widgets that keep their own
    /// callback instead — `Button::on_click`, `Row::on_activate`, and the six like them.
    ///
    /// **It is a field and not a question asked of the handler list**, because the answer is not in
    /// the handler list. Eight widgets store their action in a private field of their own, so
    /// `Handlers::has(Click)` is `false` for a `Button` — the single case that matters most. And
    /// the two spellings (`on_click`, `on_activate`) mean the same thing, so no set of `EventKind`s
    /// names it either. One flag, set where the action is wired, is the only thing a walk over the
    /// tree can read.
    pub activatable: bool,
    /// **What it is when its author writes no [`display`](crate::builders::LayoutExt::display)**
    /// — a box, or no box of its own (CSS `display: contents`): a wrapper that only adds behaviour
    /// to what it holds, or a `View`, which is its `render()`'s root. Read through
    /// [`is_contents`](Self::is_contents), never on its own.
    ///
    /// Declared by the widget, never inferred from how many children it holds: a node holding one
    /// child was once *assumed* to be a wrapper, which made a real container's pick letter appear
    /// and vanish with the number of things inside it.
    pub(crate) own_display: OwnDisplay,
    /// What was written on it while it had no box that was last said to do nothing — so each one
    /// written is said once, when it is written, not on every layout.
    pub(crate) said_ignored: crate::style::Ignored,
    /// What it holds beneath what a `View` laid on it, while it is that `View`'s root.
    pub(crate) view_underlay: Option<Box<crate::style::Underlay>>,
    /// A column inserted by a slot to arrange a list, without owning its members.
    pub(crate) implicit_slot_column: bool,
    /// An owner waiting for a view's next tree must not mistake the old
    /// children (or their absence) for the next set of options.
    pub(crate) view_phase: super::ViewPhase,
    /// Retained for an exit animation after the child left its live range.
    pub(crate) range_departing: bool,
    /// **The letter currently offered for [`hint`](Self::hint)** — `Some("a")` while a picker is
    /// open, `None` otherwise. Set by the host through
    /// [`offer_hint`](crate::hint::offer_hint); drawn by the widget that declared the hint.
    ///
    /// **It lives beside the declaration on purpose, and this is load-bearing.** The letter has to
    /// be drawn *by the widget*, in the widget's own paint, because that is the only way it lands
    /// in the same place on screen as the thing it labels. A host that walks the trees and paints
    /// the caps itself has to guess which scene — and which **half** of it — the declaring widget
    /// ended up in, and it will guess wrong: a `Scene` defers overlay segments to a frame-final
    /// band ordered by nesting depth, so caps painted into the base draw *under* any overlay, and
    /// caps painted at depth 1 draw under anything nested deeper. Both failures are invisible in
    /// every test and look exactly like "the picker does nothing".
    ///
    /// A plugin's surface therefore gets the picker right by construction: it declares a hint, the
    /// framework offers it a letter, and its own paint puts that letter wherever the widget is.
    /// There is nothing host-side to teach about the plugin's layering.
    pub hint_label: Signal<Option<String>>,
    /// Only the picker that still owns this assignment can take it back.
    pub(crate) hint_owner: crate::hint::LetterOwner,
    /// **How this widget's letter is drawn** — where it sits, its size, its colour.
    ///
    /// These were private fields on [`KeyHint`](crate::widgets::KeyHint), which is why a letter
    /// could only appear by wrapping a widget in one. Here, the framework draws the cap for any
    /// widget carrying a letter and each one places its own.
    pub hint_style: crate::widgets::HintStyle,
    /// **Actions this widget declares by name** — what a binding, a menu entry or a script can ask
    /// it to do.
    ///
    /// The counterpart of [`hint`](Self::hint): a hint says what a *pick* does to this region, an
    /// action says what a *named verb* does to it. Written with
    /// [`on_action`](crate::builders::EventExt::on_action).
    ///
    /// **It exists so a surface can own a verb without being a `Provider`.** A dock declares its
    /// actions through the provider trait; a *layer* — an overlay, a plugin's panel — had no such
    /// seam at all, so it could only bind verbs the app had already compiled in. That is why the
    /// exposé's picker had to borrow the built-in `hint_pick`, and why a plugin could contribute
    /// targets to heca's picker but never open one of its own.
    ///
    /// The name is the whole address: the host finds the declaring widget by walking the retained
    /// trees, exactly as it finds a hint. Nothing is registered, so nothing has to be
    /// un-registered when a tree is rebuilt.
    pub actions: Vec<DeclaredAction>,
    /// Membership and observed visibility of this instance.
    pub(crate) lifetime: super::lifecycle::Lifetime,
    pub(crate) presented_owners: Vec<std::rc::Weak<dyn super::retained_owner::Presented>>,
    /// Repaint flag for the retained renderer: set when this widget's visuals
    /// changed and cleared once it's repainted. Starts `true` (everything paints
    /// on the first frame). The renderer repaints only widgets whose flag is set,
    /// and unions their bounds into the frame's damage region.
    needs_paint: std::rc::Rc<Cell<bool>>,
    /// Bounds reported on the preceding damage pass, in window coordinates.
    pub(super) last_footprint: Cell<Option<super::tree::Footprint>>,
    /// The identity assigned by a bound collection.
    pub(crate) item_key: Option<crate::reconcile::ItemKey>,
    /// The render that created this instance, including values its handlers may still read.
    pub(crate) render_scope: Option<std::rc::Rc<super::RenderScope>>,
    /// **Relayout flag: this widget's TREE changed, not just its pixels.**
    ///
    /// A widget that adds or removes children between frames — one that reconciles a host-owned
    /// list, like [`ToastStack`](crate::widgets::ToastStack) — has changed the shape of the tree,
    /// and a repaint cannot fix that: the siblings around it are still laid out where they were.
    /// The host takes this through [`take_needs_layout`] and re-runs the layout pass.
    ///
    /// It is separate from [`needs_paint`](Base::needs_paint) because they cost different things:
    /// a repaint is per-frame and cheap, a layout pass walks and re-measures the whole tree. A
    /// widget that merely changed colour must not trigger one.
    needs_layout: std::rc::Rc<Cell<bool>>,
    /// What the widget declared it shows ([`relayout_on`](Base::relayout_on),
    /// [`repaint_on`](Base::repaint_on)), not followed yet: the layout pass starts following it
    /// the first time it measures the widget.
    watches: Vec<Watch>,
    /// What its builders follow, one per key — a builder called again replaces its follower.
    followers: crate::component::followers::Followers,
    /// Raised by background work this widget shows when it finishes ([`Base::layout_wake`]).
    arrived: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// The actions it runs after a value changes ([`Base::on_change`]).
    pub(crate) reactions: super::reaction::Reactions,
    /// **Where everything that follows a value for this widget lives** — what it shows, what it
    /// reacts to, what it moves. Freed when the widget is dropped, so nothing it followed goes on
    /// listening after it is gone.
    scope: heca_reactive::Scope,
    /// The values it moves ([`Base::animate`], [`Base::cycle`]), stepped by the frame walk.
    pub(crate) motion_theme: Option<crate::animation::run::Observer>,
    pub(crate) runs: Vec<Box<dyn crate::animation::run::Run>>,
    /// Runs materialized after the frame tick need an initial turn.
    pub(crate) runs_stepped: bool,
    /// What the runs follow, not followed yet: started with [`watches`](Self::watches), the first
    /// time the layout pass measures the widget.
    run_starts: Vec<Box<dyn FnOnce()>>,
    /// What [`open`](Self::open) said since the last frame, once it is followed (from the first
    /// layout, when every builder that may hand it a caller's signal has run). `None` before then.
    open_due: Option<std::rc::Rc<std::cell::Cell<Option<bool>>>>,
    pub(crate) open_driver: crate::builders::OpenDriver,
    /// Hovered and enabled, made when first asked for — see [`hover_lit`](Self::hover_lit).
    hover_lit: std::cell::OnceCell<heca_reactive::Memo<bool>>,
    /// Its box relative to its parent's, as the last layout left it — see
    /// [`offset_box`](Self::offset_box). Written by the layout pass before this widget's
    /// `on_layout`.
    pub(crate) offset_box: Rectangle,
    /// How far its in-flow content reaches, as the last layout left it, not floored at its own
    /// size — see [`Base::content_size`]; [`Base::scroll_size`] is this
    /// floored. Written with [`offset_box`](Self::offset_box).
    pub(crate) content_size: Size,
    /// [`offset_box`](Self::offset_box) as a value to follow — see
    /// [`offset_box_signal`](Self::offset_box_signal). Made when first asked for, so a widget
    /// nobody follows costs nothing.
    offset_box_signal: std::cell::OnceCell<heca_reactive::Signal<Rectangle>>,
    /// [`Base::scroll_size`] as a value to follow — see [`Base::scroll_size_signal`].
    scroll_size_signal: std::cell::OnceCell<heca_reactive::Signal<Size>>,
    /// [`content_size`](Self::content_size) as a value to follow — see
    /// [`content_size_signal`](Self::content_size_signal).
    content_size_signal: std::cell::OnceCell<heca_reactive::Signal<Size>>,
    /// Ranges of the children that follow a value (`.child(items.map(..))`).
    pub(crate) bound: Vec<crate::builders::Bound>,
    /// The changing value [`hidden`](crate::builders::PresenceExt::hidden) follows, if it was given
    /// one: applied by the layout pass, because `display: none` is a layout property.
    pub(crate) hidden_value: Option<crate::builders::LiveValue<bool>>,
    /// The weight its text declares — fixed or followed — if it declares one; `None` inherits.
    pub(crate) weight_value: Option<crate::builders::LiveValue<crate::style::FontWeight>>,
    /// **The layout fields that follow a value** — `width(move || …)`, `gap(move || …)`,
    /// `overflow_y(move || …)` — each with how it is written, applied by every layout pass: the one
    /// mechanism every followed layout field goes through.
    pub(crate) layout_values: Vec<crate::builders::LayoutValue>,
    /// The area whose child fills this holder's definite height.
    pub(crate) fill_height_area: Option<&'static str>,
    pub(crate) parent_fills_height: bool,
    /// An opted-in widget can follow the identity of its closest layout container.
    pub(crate) layout_parent: Option<heca_reactive::Signal<Option<u64>>>,
    /// A child with a live authored height observes that height only when its parent lets it size.
    pub(crate) height_fill: Option<heca_reactive::Signal<bool>>,
    /// The size variant, when it follows a value (`size(move || …)`), applied by every layout pass
    /// before the variant is passed down; `None` from the value means "take the parent's".
    pub(crate) size_variant_value:
        Option<crate::builders::LiveValue<Option<crate::style::WidgetSize>>>,
}

/// **What a widget said it shows**, waiting for its first layout to be followed.
pub(crate) struct Watch {
    /// Reads what it shows, so whoever runs it follows it.
    pub(crate) read: Box<dyn Fn()>,
    /// A change re-measures the widget, not only draws it again.
    pub(crate) relayout: bool,
    /// What it is followed for: said again for the same key, it replaces that follower.
    pub(crate) key: Option<Box<dyn crate::component::followers::FollowKey>>,
}

/// **One slot of a widget** — which slot (`None` the default one), the area of the part its
/// children go in, and whether a fill replaces what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContentArea {
    pub(crate) slot: Option<&'static str>,
    pub(crate) area: &'static str,
    /// It holds one thing: a fill replaces it, rather than adding beside it.
    pub(crate) single: bool,
    /// The children go **into this widget, before its own part in `area`** rather than into that
    /// part ([`Base::content_before`]).
    pub(crate) before: bool,
}

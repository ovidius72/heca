//! [`KeyHintGroup`] — **a picker you can declare**, over a subtree you choose.
//!
//! [`KeyHint`](super::KeyHint) makes one region pickable. This opens a picker over *many* of them:
//! while it is open it letters every hint declaration beneath it, takes the keyboard, and runs the
//! one whose letter you type.
//!
//! # Why this is a widget and not a host facility
//!
//! It used to be host-only, and that made the picker a shipped feature nobody outside the app could
//! have. The letters were assigned by a host pass that walked every retained tree on screen, and
//! the "next key picks" state was a host input mode. A plugin could *contribute targets* to heca's
//! picker and could not have one of its own — the exact second-class shape ⭐⭐ RULE ZERO forbids.
//!
//! Nothing about it actually needed the host. A widget can hold focus, and a focused widget gets
//! the keys: [`Overlay`](super::Overlay) and [`ContextMenu`](super::ContextMenu) are already
//! modal this way. So the whole picker is:
//!
//! 1. walk my own descendants for hint declarations,
//! 2. hand each one a letter — [`BaseFields::hint_label`](crate::component::BaseFields::hint_label), which the declaring widget **draws itself**,
//! 3. hold focus while open, and on the next typed character fire that declaration.
//!
//! The host keeps exactly one thing, because only it can answer it: **which surfaces are
//! eligible** when the picker's scope is the whole screen (is this card covered by the sidebar? is
//! there a modal layer above it?). `prefix+/` is this widget's behaviour at screen scope with that
//! filter applied; a plugin's is the same behaviour scoped to its own panel.
//!
//! ```
//! use heca_grid_ui::prelude::*;
//! use heca_grid_ui::widgets::{Flex, KeyHintGroup, Label, Row};
//!
//! # fn choose(_: u32) {}
//! let picker = KeyHintGroup::new(
//!     Flex::column()
//!         .child(Row::new().child(Label::new("one")).on_hint(|| choose(1)))
//!         .child(Row::new().child(Label::new("two")).on_hint(|| choose(2))),
//! )
//! .open("mypanel.pick");   // config binds the key: [[keys.surface]] name = "mypanel"
//! ```
//!
//! ⚠️ **A row says its own pick — do not wrap it in a [`KeyHint`](super::KeyHint).** `on_hint`,
//! `hint_placement`, `hint_tone` and `hintable` are on *every* widget
//! ([`HintExt`](crate::builders::HintExt)); the wrapper is only for a region that is not a
//! widget you can put a builder on. Wrapping a widget that could declare for itself puts **two**
//! targets where the author wrote one, and a picker letters both. This example used to teach the
//! wrapper shape, and heca's own exposé had it — two keycaps on every card.
//!
//! # …and the same picker, described
//!
//! A plugin has no signal to bind and no closure to hand over, so the declarative spelling is the
//! whole of whether it can own a picker at all:
//!
//! ```json
//! { "kind": "KeyHintGroup",
//!   "props": { "open": "mypanel.pick" },
//!   "children": [ { "kind": "Row", "events": { "hint": { "action": "docker.restart" } } } ] }
//! ```

use crate::builders::LayoutExt as _;
use crate::component::{Base, Component};
use crate::event::{Event, Handled, WidgetIntent};
use crate::style::{Direction, Length};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};

/// **The letters a picker hands out when its caller does not say otherwise**, in order.
///
/// **Home row first** — `asdfghjkl`, then the rest of the alphabet, then the same again shifted.
/// The letters are spent in the order they are listed, so the targets a picker
/// finds first get the keys your fingers are already resting on.
///
/// Lower case before capitals because they are one keystroke on every layout; the capitals extend
/// the run for a dense surface without introducing a modifier, which would be a second gesture
/// rather than a longer alphabet.
///
/// **One letter per pick, always, and 52 is the cap.** Past the end of this sequence a target
/// simply gets none. Two-key sequences were raised and refused — anything needing more than 52 at
/// once is a picker covering too much, and the answer is a smaller picker, never a longer
/// keystroke.
///
/// It is public so a host can hand the same order to its own pickers instead of keeping a second
/// copy of this decision.
pub const DEFAULT_LETTERS: &str = "asdfghjklbceimnopqrtuvwxyzASDFGHJKLBCEIMNOPQRTUVWXYZ";

/// A picker over the subtree it wraps: while open, every hint declaration beneath it wears a
/// letter, and typing one runs it.
///
/// A transparent wrapper, like [`KeyHint`](super::KeyHint) and
/// [`FocusScope`](super::FocusScope): layout, paint and pointer events pass straight through, so
/// the subtree behaves exactly as it did unwrapped while the picker is closed.
pub struct KeyHintGroup {
    base: Base,
    /// Host-owned: `true` shows the letters and takes the keyboard.
    open: Signal<bool>,
    /// The letters this picker hands out, in order — [`DEFAULT_LETTERS`] unless the caller replaced
    /// them with [`letters`](KeyHintGroup::letters).
    letters: Vec<char>,
    /// The original recipients, even if they later move, become hidden or lose eligibility.
    assigned: Vec<crate::hint::Assignment>,
}

#[heca_grid_ui_macros::props]
impl KeyHintGroup {
    /// Wrap `child`. Say what opens it with [`open`](KeyHintGroup::open).
    pub fn new(child: impl crate::builders::IntoComponent) -> Self {
        Self::wrap(child.into_component())
    }

    fn wrap(child: crate::WidgetModel) -> Self {
        let mut base = Base::container();
        // Transparent to layout (`component::wrap_transparently`), so a picker over a subtree
        // sized as a share does not turn that share into a content size.
        crate::component::wrap_transparently(&mut base, child.as_ref());
        let mut base = base.child(child);
        let open = signal(false);
        Self::letter_on_change(&mut base, open);
        Self {
            base,
            open,
            letters: DEFAULT_LETTERS.chars().collect(),
            assigned: Vec::new(),
        }
        // Hug the child and stay a column, so a stretching parent reaches the subtree unchanged —
        // the same transparency `KeyHint` and `FocusScope` need, for the same reason.
        .width(Length::Auto)
        .height(Length::Auto)
        .direction(Direction::Column)
    }

    /// **What opens this picker** — your `Signal<bool>`, or the name of the action that opens it:
    ///
    /// ```
    /// use heca_grid_ui::prelude::*;
    /// use heca_grid_ui::widgets::{Flex, KeyHintGroup};
    ///
    /// let picker = KeyHintGroup::new(Flex::column()).open("mypanel.pick");
    /// ```
    ///
    /// ```toml
    /// [[keys.surface]]
    /// name = "mypanel"
    /// pick = "s"          # -> mypanel.pick
    /// ```
    ///
    /// **The widget names the verb; config names the key** — the same division
    /// [`on_action`](crate::builders::EventExt::on_action) states. A description says
    /// `"open": "mypanel.pick"`. With a signal instead, the picker is open exactly while it is
    /// `true` and writes it `false` when it closes. See [`IntoOpen`](crate::builders::IntoOpen).
    #[heca_grid_ui_macros::prop]
    pub fn open(self, by: impl crate::builders::IntoOpen) -> Self {
        let own = self.open;
        by.into_open().apply(own, Self::follow_open, self)
    }

    /// **The letters this picker hands out, in order.** Defaults to [`DEFAULT_LETTERS`].
    ///
    /// ```
    /// use heca_grid_ui::widgets::{Flex, KeyHintGroup};
    ///
    /// // Home row first, so the nearest targets cost the least reach.
    /// let picker = KeyHintGroup::new(Flex::column()).letters("asdfghjkl".chars());
    /// ```
    ///
    /// **The library owns the mechanism; the caller owns the choice.** Which letters, in what
    /// order, and which to keep free is a decision about *an app*, and it was baked into this
    /// widget — so nobody reusing the library could ask for home-row ordering, a different keyboard
    /// layout, or a letter reserved for something else.
    ///
    /// Still exactly one keystroke per pick: a target past the end of the sequence gets no letter
    /// rather than a longer one. See [`DEFAULT_LETTERS`].
    #[heca_grid_ui_macros::host_only(
        "an app's choice of alphabet, not data a described tree carries"
    )]
    pub fn letters(mut self, letters: impl IntoIterator<Item = char>) -> Self {
        self.letters = letters.into_iter().collect();
        self
    }

    /// **Which scope this picker letters.** Unset — the default — means the ordinary set: every
    /// target that named no scope, which is how every picker that exists today behaves.
    ///
    /// Name one and this picker letters only the targets that named it with
    /// [`hint_scope`](crate::builders::HintExt::hint_scope), and **only those**: a surface
    /// with two verbs over one tree gives each its own set of letters rather than one picker
    /// handing out twice as many, half of which do the other thing.
    ///
    /// ```ignore
    /// KeyHintGroup::new(cards).open("map.jump")                    // the cards
    /// KeyHintGroup::new(cards).open("map.close").scope("close")    // their ⊠ icons
    /// ```
    ///
    /// A picker whose scope matches nothing shows **no letters**, rather than falling back to
    /// lettering everything. The fallback is the dangerous direction: a "close" picker that
    /// silently lettered every card would delete what you meant to jump to.
    #[heca_grid_ui_macros::prop]
    pub fn scope(mut self, scope: impl Into<String>) -> Self {
        self.base.picker_scope = Some(scope.into());
        self
    }

    /// Is the picker showing its letters?
    pub fn is_open(&self) -> bool {
        self.open.get_untracked()
    }

    /// Every hint declaration beneath this group, in document order — **not including itself**, so
    /// a group nested in another group is a target of the outer one only through its children.
    ///
    /// **Clipped-away descendants are not targets**, by the same rule the global picker follows: a
    /// row scrolled past a `ScrollRegion`'s fold has real bounds and simply is not drawn, so a
    /// letter there would be spent on something nobody can see and its keycap would land on
    /// whatever covers it. The rule is `hint::collect`'s, not a copy — this walk
    /// had its own inlined "skip hidden" test and would have needed a second inlined clip test
    /// beside it.
    fn targets(&self) -> Vec<Vec<usize>> {
        // **The collector's walk, with this picker's scope** — not a second one of our own.
        //
        // There used to be a copy here. The two had already disagreed once about what a target
        // *is*, which was fixed by sharing the predicate; the walk stayed duplicated, so every rule
        // the collector learned afterwards reached `prefix+/` and not a surface's own picker. The
        // wrapper rule was the next one, and the exposé drew two keycaps on every card — one for a
        // `KeyHint` wrapper and one for the widget inside it.
        crate::hint::collect_hints_scoped(self, self.base.picker_scope.as_deref())
            .into_iter()
            .map(|(path, _)| path)
            .collect()
    }

    /// Hand out the letters, or take them all back.
    fn set_letters(&mut self, open: bool) {
        self.assigned.clear();
        if open {
            for (path, ch) in self.targets().iter().zip(&self.letters) {
                if let Some(node) = crate::node_at(self, path) {
                    let assignment = crate::hint::assign_letter(node, *ch, self.base.focus_id());
                    self.assigned.push(assignment);
                }
            }
        }
    }
}
impl KeyHintGroup {
    /// The letters are handed out as `open` turns true and taken back as it turns false — on the
    /// **change**, never re-derived: a picker that reassigned them each frame would renumber its
    /// targets under the user's fingers whenever anything below it changed.
    fn letter_on_change(base: &mut Base, open: Signal<bool>) {
        base.on_change_as(
            crate::builders::live_option::Property::Open,
            move || open.get(),
            |group: &mut Self, open| {
                group.set_letters(open);
                group.base.mark_needs_paint();
            },
        );
    }

    /// Follow `open`: show the letters and hold the keyboard while it is true.
    fn follow_open(mut self, open: Signal<bool>) -> Self {
        if open != self.open {
            self.open = open;
            Self::letter_on_change(&mut self.base, open);
        }
        // **Holding focus is the whole of taking the keyboard.** Keys are delivered down the focus
        // owner's chain, so an open picker is on the path and a closed one is not. There is no
        // gate to write and nothing to decline.
        self.base.follow_focus_modal(open);
        self
    }
}

impl Component for KeyHintGroup {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// **Capture, not bubble.** The letter has to be claimed before the subtree sees it: the
    /// regions a picker covers commonly answer typed characters themselves (the exposé's cards take
    /// `x`, `r` and `d`), and while the picker is open those letters belong to it.
    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        if !self.open.get_untracked() {
            return Handled::No;
        }
        match ev {
            // Typed text, not a key: `a` and `A` are the same *key* and differ only as text, which
            // is what lets the alphabet run past twenty-six without a modifier.
            Event::TextInput(typed) => {
                let picked = self.targets().into_iter().find(|path| {
                    crate::node_at(self, path)
                        .and_then(|n| n.base().hint_label.get_untracked())
                        .is_some_and(|l| l == *typed)
                });
                // Closed before firing, and the letters come down with it: running a pick may tear
                // the tree down, and a keycap must not outlive the picker that put it up.
                self.open.set(false);
                self.set_letters(false);
                // **Through the one definition of what a pick does**, so this picker and the
                // app-wide one cannot answer the same declaration differently — including a
                // declaration that says picking is clicking.
                if let Some(path) = picked {
                    crate::hint::deliver_hint(self, &path, false);
                }
                Handled::Yes
            }
            // Dismissal is the shared vocabulary's, so the key is whatever `[keys.widgets] dismiss`
            // says — this widget carries no key of its own.
            Event::Widget(WidgetIntent::Dismiss) => {
                self.open.set(false);
                self.set_letters(false);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

impl crate::builders::StyleExt for KeyHintGroup {}
impl crate::builders::Parent for KeyHintGroup {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FrameWalk as _;
    use crate::builders::{HintExt as _, Parent as _};
    use crate::widgets::{Flex, KeyHint, Label, Row};
    use std::cell::RefCell;
    use std::rc::Rc;

    type Picks = Rc<RefCell<Vec<u32>>>;

    fn group(open: Signal<bool>) -> (KeyHintGroup, Picks) {
        let picks: Picks = Rc::new(RefCell::new(Vec::new()));
        let row = |id: u32| {
            let picks = picks.clone();
            KeyHint::new(Row::new().child(Label::new(format!("row {id}"))))
                .on_hint(move || picks.borrow_mut().push(id))
        };
        let g =
            KeyHintGroup::new(Flex::column().child(row(1)).child(row(2)).child(row(3))).open(open);
        (g, picks)
    }

    fn label_of(g: &KeyHintGroup, nth: usize) -> Option<String> {
        let paths = g.targets();
        crate::node_at(g, &paths[nth])?
            .base()
            .hint_label
            .get_untracked()
    }

    #[test]
    fn moving_a_target_transfers_the_letter_even_when_the_keys_match() {
        use crate::prelude::*;
        use crate::runtime::{WindowFrame, WindowTree};

        for letter in ['a', 'b'] {
            let from = signal(false);
            let to = signal(false);
            let picked = signal(false);
            let row = Row::new()
                .child(Label::new("one"))
                .on_hint(move || picked.set(true));
            let label = row.base().hint_label;
            // Visit the recipient before the sender withdraws the old assignment.
            let mut tree = WindowTree::new(
                Flex::column()
                    .child(
                        KeyHintGroup::new(Flex::column().key("to"))
                            .open(to)
                            .letters([letter]),
                    )
                    .child(KeyHintGroup::new(Flex::column().key("from").child(row)).open(from)),
                crate::Theme::default(),
            );
            let room = crate::Size::new(420., 240.);
            tree.frame(room, 0.);
            from.set(true);
            tree.frame(room, 0.);
            assert_eq!(label.get_untracked().as_deref(), Some("a"));
            let row = crate::node_with_key_mut(tree.tree_mut(), "from")
                .unwrap()
                .base_mut()
                .children
                .pop()
                .unwrap();
            crate::node_with_key_mut(tree.tree_mut(), "to")
                .unwrap()
                .base_mut()
                .fill_content(None, row);
            from.set(false);
            to.set(true);
            tree.frame(room, 0.);
            crate::dispatch(tree.tree_mut(), &Event::TextInput(letter.to_string()));
            assert!(picked.get_untracked());
            assert_eq!(label.get_untracked(), None);
        }
    }

    #[test]
    fn withdrawing_the_hosts_old_letter_respects_a_new_local_assignment() {
        use crate::prelude::*;
        let open = signal(false);
        let picked = signal(false);
        let row = Row::new().key("target").on_hint(move || picked.set(true));
        let mut picker = KeyHintGroup::new(row).open(open);
        assert!(crate::offer_hint_by_key(
            &picker,
            "target",
            Some("b".into())
        ));
        open.set(true);
        picker.tick(0.);
        assert!(crate::offer_hint_by_key(&picker, "target", None));
        picker.on_event_capture(&Event::TextInput("a".into()));
        assert!(picked.get_untracked());
    }

    #[test]
    fn closing_with_a_hidden_target_withdraws_its_letter() {
        use crate::builders::PresenceExt as _;
        let open = signal(false);
        let hidden = signal(false);
        let row = Row::new().on_hint(|| {}).hidden(hidden);
        let label = row.base().hint_label;
        let mut picker = KeyHintGroup::new(row).open(open);
        open.set(true);
        picker.tick(0.);
        assert!(label.get_untracked().is_some());
        hidden.set(true);
        picker.tick(0.);
        open.set(false);
        picker.tick(0.);
        hidden.set(false);
        picker.tick(0.);
        assert_eq!(label.get_untracked(), None);
    }

    /// **Opening letters its own descendants, in document order** — and nothing else on screen is
    /// involved, which is the whole difference from the host picker.
    #[test]
    fn opening_letters_the_subtree_in_order() {
        let open = signal(false);
        let (mut g, _) = group(open);
        assert_eq!(label_of(&g, 0), None, "closed, nothing wears a letter");

        open.set(true);
        g.tick(0.0);

        // The first three of `DEFAULT_LETTERS`, which is home row first.
        assert_eq!(label_of(&g, 0).as_deref(), Some("a"));
        assert_eq!(label_of(&g, 1).as_deref(), Some("s"));
        assert_eq!(label_of(&g, 2).as_deref(), Some("d"));
    }

    #[test]
    fn rebinding_open_preserves_picking_when_the_old_signal_closes() {
        let first = signal(true);
        let current = signal(false);
        let (group, picks) = group(first);
        let mut group = group.open(current);
        current.set(true);
        group.tick(0.0);

        first.set(false);
        crate::dispatch(&mut group, &Event::TextInput("s".into()));

        assert_eq!(*picks.borrow(), [2]);
    }

    #[test]
    fn rebinding_open_reconciles_letters_before_the_first_key() {
        let first = signal(false);
        let current = signal(true);
        let (group, picks) = group(first);
        let mut group = group.open(current);

        crate::dispatch(&mut group, &Event::TextInput("s".into()));

        assert_eq!(*picks.borrow(), [2]);
    }

    #[test]
    fn rebinding_open_to_a_closed_signal_removes_applied_letters() {
        let first = signal(false);
        let (mut group, _) = group(first);
        first.set(true);
        group.tick(0.0);
        let mut group = group.open(signal(false));

        group.tick(0.0);

        assert_eq!(label_of(&group, 0), None);
    }

    /// **The caller's alphabet, in the caller's order**. Which letters to hand out
    /// is a decision about an app — home row first, a different layout, a letter kept free — and it
    /// was baked into this widget, so nobody reusing the library could make it.
    #[test]
    fn the_caller_chooses_the_letters_and_their_order() {
        let open = signal(false);
        let (g, _) = group(open);
        let mut g = g.letters("jkl".chars());

        open.set(true);
        g.tick(0.0);

        assert_eq!(label_of(&g, 0).as_deref(), Some("j"));
        assert_eq!(label_of(&g, 1).as_deref(), Some("k"));
        assert_eq!(label_of(&g, 2).as_deref(), Some("l"));
    }

    /// **One keystroke per pick, and a target past the end simply gets none** — never a second
    /// letter to type.
    #[test]
    fn running_out_of_letters_gives_none_rather_than_a_longer_one() {
        let open = signal(false);
        let (g, _) = group(open);
        let mut g = g.letters("x".chars()); // one letter, three targets

        open.set(true);
        g.tick(0.0);

        assert_eq!(label_of(&g, 0).as_deref(), Some("x"));
        assert_eq!(
            label_of(&g, 1),
            None,
            "no letter rather than a two-key sequence"
        );
        assert_eq!(label_of(&g, 2), None);
    }

    /// The default is 52 single keystrokes — the cap, stated once so a change to it is deliberate.
    /// **Home row first**, and every letter used exactly once.
    #[test]
    fn the_default_alphabet_is_fifty_two_single_keystrokes_home_row_first() {
        assert_eq!(DEFAULT_LETTERS.chars().count(), 52);
        assert!(DEFAULT_LETTERS.chars().all(|c| c.is_ascii_alphabetic()));

        assert!(
            DEFAULT_LETTERS.starts_with("asdfghjkl"),
            "the keys your fingers rest on are spent first"
        );

        // No letter handed out twice, and none missing — a duplicate would give two targets the
        // same key, and an omission would waste one of the 52.
        let mut seen: Vec<char> = DEFAULT_LETTERS.chars().collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 52, "every letter appears exactly once");
    }

    /// Typing a letter runs **that** declaration and closes the picker.
    #[test]
    fn typing_a_letter_runs_that_declaration() {
        let open = signal(false);
        let (mut g, picks) = group(open);
        open.set(true);
        g.tick(0.0);

        // `s` is the second letter of `DEFAULT_LETTERS` — home row first.
        let handled = g.on_event_capture(&Event::TextInput("s".to_string()));

        assert_eq!(handled, Handled::Yes, "the picker claims the letter");
        assert_eq!(
            *picks.borrow(),
            vec![2],
            "the second row's own declaration ran"
        );
        assert!(!g.is_open(), "and the picker closed behind it");
        assert_eq!(label_of(&g, 0), None, "with every letter taken back");
    }

    /// **The letters are claimed in capture**, before the subtree sees them. The regions a picker
    /// covers commonly answer typed characters themselves — the exposé's cards take `x`, `r`, `d` —
    /// and while it is open those letters are the picker's.
    #[test]
    fn a_letter_never_reaches_the_subtree_while_the_picker_is_open() {
        let open = signal(false);
        let (mut g, picks) = group(open);
        open.set(true);
        g.tick(0.0);

        assert_eq!(
            g.on_event_capture(&Event::TextInput("a".to_string())),
            Handled::Yes,
        );
        assert_eq!(*picks.borrow(), vec![1]);
    }

    /// A key nobody was given still closes it — the picker is modal while open, so a stray letter
    /// does not leave the letters up and the keyboard captured.
    #[test]
    fn an_unassigned_letter_closes_without_picking() {
        let open = signal(false);
        let (mut g, picks) = group(open);
        open.set(true);
        g.tick(0.0);

        g.on_event_capture(&Event::TextInput("z".to_string()));

        assert!(picks.borrow().is_empty(), "nothing ran");
        assert!(!g.is_open(), "and it is closed");
    }

    /// Dismissal comes from the shared `[keys.widgets]` vocabulary, so this widget names no key.
    #[test]
    fn dismiss_puts_the_letters_away() {
        let open = signal(false);
        let (mut g, picks) = group(open);
        open.set(true);
        g.tick(0.0);

        g.on_event_capture(&Event::Widget(WidgetIntent::Dismiss));

        assert!(picks.borrow().is_empty());
        assert!(!g.is_open());
        assert_eq!(label_of(&g, 0), None);
    }

    /// **The verb opens it, and the widget owns both halves**.
    ///
    /// This is the whole of what a picker costs its author: one string. The parts it replaces — a
    /// signal, `open`, and an `on_action` closure that flips it — are three things a
    /// description cannot carry and a plugin cannot write, which is why heca could have a picker
    /// and nobody else could.
    #[test]
    fn the_declared_verb_opens_the_picker() {
        let picks: Picks = Rc::new(RefCell::new(Vec::new()));
        let row = |id: u32| {
            let picks = picks.clone();
            KeyHint::new(Row::new().child(Label::new(format!("row {id}"))))
                .on_hint(move || picks.borrow_mut().push(id))
        };
        let mut g =
            KeyHintGroup::new(Flex::column().child(row(1)).child(row(2))).open("mypanel.pick");

        assert!(!g.is_open(), "closed until its verb is run");
        assert!(
            !crate::fire_action(&g, "mypanel.other"),
            "and it answers to its own name only"
        );

        assert!(
            crate::fire_action(&g, "mypanel.pick"),
            "the tree declares the verb"
        );
        g.tick(0.0);
        assert!(g.is_open());
        assert_eq!(
            label_of(&g, 0).as_deref(),
            Some("a"),
            "and the letters are up"
        );

        g.on_event_capture(&Event::TextInput("a".to_string()));
        assert_eq!(*picks.borrow(), vec![1]);
        assert!(!g.is_open());
    }

    /// **An open picker holds the keyboard**, and that rule lives in the widget rather than at the
    /// call site — `open("name")` is the state and its action together, so it cannot be assembled
    /// half-right.
    #[test]
    fn the_declared_verb_also_takes_the_keyboard() {
        let g = KeyHintGroup::new(Flex::column()).open("mypanel.pick");
        assert!(!crate::holds_keyboard(&g), "closed, focus is elsewhere");
        assert!(crate::fire_action(&g, "mypanel.pick"));
        assert!(
            crate::holds_keyboard(&g),
            "an open picker is the focus owner, or the letters it drew would go to the subtree",
        );
    }

    /// **A picker does not letter what its own subtree has scrolled away**.
    ///
    /// The same rule the global picker follows, and the same code — this walk used to carry its own
    /// inlined copy of "skip hidden", which is precisely how it would have ended up with a second
    /// inlined copy of the clip test beside it.
    #[test]
    fn a_picker_skips_what_its_subtree_has_scrolled_out_of_view() {
        use crate::LayoutEngine;
        use crate::builders::LayoutExt as _;
        use crate::widgets::ScrollRegion;
        use heca_core::layout::Size as CoreSize;

        let picks: Picks = Rc::new(RefCell::new(Vec::new()));
        let rows = (0..6).fold(Flex::column(), |c, i| {
            let picks = picks.clone();
            c.child(
                KeyHint::new(Row::new().height(40.0).child(Label::new("row")))
                    .on_hint(move || picks.borrow_mut().push(i)),
            )
        });
        let region = ScrollRegion::new().width(200.0).height(100.0).child(rows);

        let open = signal(false);
        let mut g = KeyHintGroup::new(region).open(open);
        LayoutEngine::new().compute(&mut g, CoreSize::new(200.0, 100.0));

        let all = g.targets().len();
        assert!(
            all < 6,
            "six rows, a 100px viewport: {all} of them cannot all be visible"
        );
        assert!(all > 0, "the rows still in view are still targets");
    }

    /// **Closed, it is not there.** A picker that only lets its letters through while open is the
    /// difference between a wrapper and a mode: the subtree must behave exactly as it did unwrapped
    /// the rest of the time.
    #[test]
    fn a_closed_picker_claims_nothing() {
        let open = signal(false);
        let (mut g, _) = group(open);
        assert_eq!(
            g.on_event_capture(&Event::TextInput("a".to_string())),
            Handled::No,
        );
    }
}

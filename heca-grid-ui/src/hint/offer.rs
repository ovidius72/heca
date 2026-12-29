//! **Handing out the letters** — and taking them back. The host's half of a picker is this and
//! nothing more: assign the letters and hand each one to the widget that declared the pick, which
//! draws it in its own paint.

use super::collect::{is_addressable, narrowed, shown_at, skip, unseen};
use crate::component::Component;
use heca_core::layout::Rectangle;
use heca_reactive::{Signal, SignalUpdate, SignalWith};
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

/// Remember who actually received a named offer. The nearest eligible child can
/// change while the picker is open, so a second search cannot undo that offer.
#[derive(PartialEq)]
enum Issuer {
    Picker(u64),
    Named(String),
}

type Ownership = Rc<RefCell<Option<Issuer>>>;

#[derive(Default)]
pub(crate) struct LetterOwner(OnceCell<Ownership>);

impl LetterOwner {
    fn assign(&self, issuer: Issuer) -> &Ownership {
        let current = self.0.get_or_init(Ownership::default);
        current.replace(Some(issuer));
        current
    }

    fn release(&self) {
        if let Some(current) = self.0.get() {
            current.take();
        }
    }
}

pub(crate) struct Assignment {
    current: Ownership,
    picker: u64,
    label: Signal<Option<String>>,
}

impl Drop for Assignment {
    fn drop(&mut self) {
        if *self.current.borrow() == Some(Issuer::Picker(self.picker)) {
            self.current.take();
            self.label.try_update(|slot| *slot = None);
        }
    }
}

/// A local picker has already filtered its targets through the scoped collector.
pub(crate) fn assign_letter(node: &dyn Component, letter: char, picker: u64) -> Assignment {
    let target = node.base();
    let current = target.hint_owner.assign(Issuer::Picker(picker)).clone();
    target.hint_label.set(Some(letter.to_string()));
    Assignment {
        current,
        picker,
        label: target.hint_label,
    }
}

pub(super) fn has_letter(node: &dyn Component) -> bool {
    node.base().hint_label.with_untracked(Option::is_some)
}

fn clear_letter(node: &dyn Component) {
    node.base().hint_owner.release();
    node.base().hint_label.set(None);
}

/// Path offers name their recipient directly. A named offer may have landed on an
/// anonymous child or an enclosing declaration. A later local picker owns its own cap.
fn withdraw(node: &dyn Component, key: Option<&str>) -> bool {
    if !has_letter(node) {
        return false;
    }
    let base = node.base();
    let current = base.hint_owner.0.get().map(|slot| slot.borrow());
    let matches_key = || key.is_none_or(|name| base.answers_to(name));
    match current.as_deref().and_then(Option::as_ref) {
        Some(Issuer::Picker(_)) => return matches_key(),
        Some(Issuer::Named(owner)) if key.is_some_and(|key| key != owner) => return false,
        None if !matches_key() => return false,
        _ => {}
    }
    drop(current);
    clear_letter(node);
    true
}

/// Only a visible, usable recipient may receive a new offer.
fn give(node: &dyn Component, label: &str, clip: Option<Rectangle>, key: Option<&str>) -> bool {
    if !is_addressable(node) || unseen(node, clip) {
        return false;
    }
    let owner = &node.base().hint_owner;
    if let Some(key) = key {
        let unchanged = owner.0.get().is_some_and(
            |slot| matches!(slot.borrow().as_ref(), Some(Issuer::Named(name)) if name == key),
        );
        if !unchanged {
            owner.assign(Issuer::Named(key.to_owned()));
        }
    } else {
        owner.release();
    }
    node.base().hint_label.set(Some(label.to_owned()));
    true
}

/// What a visit to a node decides about the walk below it.
enum Step<C> {
    /// This node answered for its whole subtree — do not go below it.
    Stop(bool),
    /// Carry on into the children, handing them `ctx`; `hit` is whether this node took the write.
    Into { ctx: C, hit: bool },
}

#[derive(Clone, Copy)]
enum Reach {
    Shown,
    Retained,
}

impl Reach {
    fn excludes(self, node: &dyn Component) -> bool {
        matches!(self, Self::Shown) && skip(node)
    }
}

/// **The one walk down a tree to the nodes a key names** — what [`offer_hint_by_key`],
/// [`set_text_by_key`] and [`set_selected_by_key`] all are, each with its own idea of what to do at
/// a node.
///
/// It owns the two rules every such walk must follow, so they are written once: a subtree that is
/// hidden is visited only for withdrawal, and **every** match is visited, not
/// the first — one thing may be shown in more than one place, and `||` or `.any()` would stop at
/// the first and leave the other dark (the sidebar pane listed on both sides). Whatever
/// a caller needs carried down from its ancestors (the nearest declaration, the clip) travels as
/// `ctx`.
fn walk<'a, C: Clone>(
    node: &'a dyn Component,
    ctx: C,
    reach: Reach,
    visit: &mut dyn FnMut(&'a dyn Component, &C) -> Step<C>,
) -> bool {
    if reach.excludes(node) {
        return false;
    }
    match visit(node, &ctx) {
        Step::Stop(hit) => hit,
        Step::Into { ctx, hit } => {
            let mut found = hit;
            for child in &node.base().children {
                found |= walk(child.as_ref(), ctx.clone(), reach, visit);
            }
            found
        }
    }
}

/// **Offer the letter `label` to the hint target at `path`.** `None` withdraws it.
///
/// The host's half of the picker is *this* and nothing more: assign the letters and hand each one
/// to the widget that declared the pick. The widget draws it, in its own paint — which is the only
/// way the letter lands in the same place on screen as the region it names.
///
/// **Do not paint keycaps host-side.** A host walking the trees has to guess which scene, and which
/// half of it, the declaring widget painted into: a [`Scene`](crate::Scene) defers overlay segments
/// to a frame-final band ordered by nesting depth, so a cap written into the base draws *under*
/// every overlay, and one written at depth 1 draws under anything nested deeper. Both look exactly
/// like "the picker does nothing", and no test can see either. That is what made the exposé's
/// letters invisible while every other part of the picker was correct.
///
/// Returns `false` when the path no longer leads to a widget that declared a hint — a tree rebuilt
/// under the letters, which is not an error.
pub fn offer_hint(root: &dyn Component, path: &[usize], label: Option<String>) -> bool {
    match label {
        Some(text) => {
            shown_at(root, path).is_some_and(|(node, clip)| give(node, &text, clip, None))
        }
        None => crate::node_at(root, path).is_some_and(|node| withdraw(node, None)),
    }
}

/// **Offer the letter `label` to the hint target declaring `key`.** `None` withdraws it.
///
/// The id-addressed twin of [`offer_hint`], for a host mode that knows *what* it is lettering (this
/// pane, that workspace) but not where the widget drawing it sits. It reuses the identity the
/// widget already declares — the one the cursor, the right-click and the drag all read — rather
/// than inventing a second addressing scheme for the same rows.
///
/// **Whichever identity the target declares.** A row names itself with
/// [`BaseFields::key`](crate::component::BaseFields::key) and a mounted container with
/// [`BaseFields::scope_key`](crate::component::BaseFields::scope_key) — they answer different questions (which
/// row is the cursor on; which container did this press land in) and a target has one or the other.
/// Matching both is what keeps this a single door for the caller, who only knows the name.
///
/// # The name and the pick are rarely on the same widget, and they sit on either side
///
/// Being pickable is something you *wrap* a region in, so the two declarations end up on different
/// nodes — and which one is on top depends on what was wrapped:
///
/// - a **row** carries `key` and the [`KeyHint`](crate::widgets::KeyHint) around it carries the
///   hint — the pick is on the **parent**;
/// - a **mounted dock** names itself on the outer wrapper and declares the pick within — the pick
///   is on a **child**.
///
/// So the search is: the named node's own hint, else the nearest one **beneath** it, else the
/// nearest one **enclosing** it. Searching one direction only is why every sidebar row stayed dark
/// under `prefix+q` while the docks lit correctly.
pub fn offer_hint_by_key(root: &dyn Component, key: &str, label: Option<String>) -> bool {
    /// What a walk carries down: the nearest target above, the nearest declaration above, and the
    /// clip the ancestors impose.
    #[derive(Clone, Copy)]
    struct Above<'a> {
        enclosing: Option<&'a dyn Component>,
        declaring: Option<&'a dyn Component>,
        clip: Option<Rectangle>,
    }

    let Some(label) = label else {
        return walk(root, (), Reach::Retained, &mut |node, ()| Step::Into {
            ctx: (),
            hit: withdraw(node, Some(key)),
        });
    };
    walk(
        root,
        Above {
            enclosing: None,
            declaring: None,
            clip: None,
        },
        Reach::Shown,
        &mut |node, above| {
            // The nearest hint *above* the target, remembered on the way down so it is there if the
            // named node turns out to be inside a wrapper that declared one.
            let enclosing = if is_addressable(node) {
                Some(node)
            } else {
                above.enclosing
            };
            // …and separately, the nearest **declaring** ancestor. `enclosing` takes anything that
            // counts as a target, which includes the named node itself once it is merely
            // actionable — so by the time we arrive at a keyed row it has overwritten the wrapper we
            // were looking for. Two questions, two variables.
            let declaring = if node.base().hint.is_some() {
                Some(node)
            } else {
                above.declaring
            };
            if !node.base().answers_to(key) {
                return Step::Into {
                    ctx: Above {
                        enclosing,
                        declaring,
                        clip: narrowed(above.clip, node),
                    },
                    hit: false,
                };
            }
            let clip = above.clip;
            // **Nothing here can show it.** Asked before the search below, not inside it: the four
            // steps exist to find *which widget draws this row's letter*, and one of them is the
            // nearest target ENCLOSING the row — so a row past the sidebar's fold would otherwise
            // hand its letter up to the workspace header, which is a wrong letter rather than no
            // letter. The named thing is not visible in this tree, so this tree is not one of the
            // places that can show it.
            if !node.base().usable() || unseen(node, clip) {
                return Step::Stop(false);
            }
            // A declaration inside wins first (a dock names itself on the outside and declares the
            // pick within), then a declaration *enclosing* it, and only then anything merely
            // actionable inside. Same precedence in both directions: whoever DECLARED what a pick
            // does owns the letter — and the placement it drew with.
            if label_nearest_matching(
                node,
                &label,
                clip,
                &|c: &dyn Component| c.base().hint.is_some(),
                Some(key),
            ) {
                return Step::Stop(true);
            }
            if let Some(outer) = declaring
                && give(outer, &label, clip, Some(key))
            {
                return Step::Stop(true);
            }
            if label_nearest_matching(node, &label, clip, &|_: &dyn Component| true, Some(key)) {
                return Step::Stop(true);
            }
            if let Some(outer) = enclosing
                && give(outer, &label, clip, Some(key))
            {
                return Step::Stop(true);
            }
            // Named, but nothing anywhere around it says what a pick would do — so there is nothing
            // a letter could run, and lettering it would put up a keycap that does nothing.
            Step::Stop(false)
        },
    )
}

/// Whether this subtree **is somebody else** — it holds an identity that is not `owner`'s.
///
/// Asked of a subtree rather than of a node, because the declaration and the name are on different
/// widgets and usually the wrong way round: a row names itself on the inside and the `KeyHint`
/// carrying its declaration wraps it. Asking only whether *this* node names something else would
/// therefore never fire — the wrapper names nothing, and the letter lands on it.
///
/// A subtree that names nothing is part of whatever encloses it, which is what keeps a `KeyHint`, a
/// `Flex` or a `Surface` transparent here.
fn governs_foreign_identity(node: &dyn Component, owner: Option<&str>) -> bool {
    if skip(node) {
        return false;
    }
    let base = node.base();
    if let Some(declared) = base.key.as_deref().or(base.scope_key.as_deref())
        && Some(declared) != owner
    {
        return true;
    }
    base.children
        .iter()
        .any(|c| governs_foreign_identity(c.as_ref(), owner))
}

/// The nearest target in this subtree that `pick` accepts, labelled — **without crossing into
/// something that is somebody else.**
///
/// Split in two passes so a **declaration wins over mere actionability**, which is the precedence
/// rule: a declared hint shadows something merely actionable beneath it, but never another
/// declaration. One pass could not express it — the first target found won, whatever it was.
///
/// The case that forced it: heca's sidebar pane row carries the identity and is *actionable*
/// (`on_activate`), while the `KeyHint` around it carries the *declaration* and the placement that
/// goes with it (`CenterRight`, so the letter clears the row's label). A single inner-first pass
/// labelled the row, so the same pane wore a right-aligned keycap under one picker and a
/// top-centred one under the other — same letter, two widgets, two looks.
///
/// # A nested identity owns its own letter
///
/// `key` is what stops the descent. Searching inside the named thing is right — a container names
/// itself on the outside and may declare its pick within — but a child that **names something
/// else** is a different thing, and its declaration says what a pick does to *it*. Handing it a
/// letter that belongs to its parent draws the parent's keycap on the child, in the child's place
/// and the child's colour.
///
/// That is what happened: a workspace dock declares its pick on the wrapper *outside* itself, so
/// the search went in and found the first pane row's — and the workspace's letter appeared over a
/// pane, blue and right-aligned, instead of orange on the workspace's own header. Everything the
/// caller sees is the same; the letter simply lands on the wrong widget.
fn label_nearest_matching(
    node: &dyn Component,
    label: &str,
    clip: Option<Rectangle>,
    pick: &dyn Fn(&dyn Component) -> bool,
    owner: Option<&str>,
) -> bool {
    if skip(node) {
        return false;
    }
    if pick(node) && give(node, label, clip, owner) {
        return true;
    }
    let clip = narrowed(clip, node);
    // **Do not go into somebody else.** Checked per child, never of the node the search started
    // from: that one *is* `owner`. A child subtree holding a different identity is a different
    // thing, and its declaration says what a pick does to it.
    node.base().children.iter().any(|c| {
        !governs_foreign_identity(c.as_ref(), owner)
            && label_nearest_matching(c.as_ref(), label, clip, pick, owner)
    })
}

/// Withdraw every letter in this tree — what a host calls when the picker closes.
///
/// Walks the whole tree rather than the paths it offered, so a target that moved between opening
/// the picker and closing it still has its letter taken away. A stale keycap left over a card is
/// the failure this prevents.
pub fn clear_hints(root: &dyn Component) {
    if has_letter(root) {
        clear_letter(root);
    }
    for child in &root.base().children {
        clear_hints(child.as_ref());
    }
}

/// **Change what a named node says, without rebuilding anything**.
///
/// The text is a signal, so this is a write to reactive state: the tree keeps its identity, its
/// layout and every widget inside it. That matters because a rebuild is not free and not invisible
/// — a freshly built widget has no layout node until the walk reaches it, and **nothing is painted
/// before it has a box**, so the frame after a rebuild draws nothing where the old tree was.
///
/// Kept for callers that already address text by key. For native content, hand a changing value
/// to the label instead, as pane-header chips do: the label keeps its identity without a lookup.
///
/// Addressed by the node's own declared key, exactly as [`offer_hint_by_key`] is, so there is
/// nothing to register and nothing to release when the tree does change for a real reason.
/// Answers `true` if anything took it. Every matching node is written, because one thing may be
/// shown in more than one place.
pub fn set_text_by_key(root: &dyn Component, key: &str, text: &str) -> bool {
    walk(root, (), Reach::Shown, &mut |node, ()| {
        if node.base().range_departing {
            return Step::Stop(false);
        }
        let mut wrote = false;
        if node.base().key.as_deref() == Some(key) {
            wrote |= node.set_text(text.to_string());
            // A named wrapper is allowed to hold the words rather than be them — the same shape
            // `offer_hint_by_key` handles, where the named node's own answer may live just beneath
            // it. Only the nearest one, so a panel with a name does not rewrite every label in it.
            if !wrote {
                for child in node.base().children.iter() {
                    if !child.base().range_departing && child.set_text(text.to_string()) {
                        return Step::Stop(true);
                    }
                }
            }
        }
        Step::Into {
            ctx: (),
            hit: wrote,
        }
    })
}

/// **Light the row under a region's cursor, and darken every other row in it** — by key.
///
/// The region is found by its [`scope_key`](crate::builders::IdentityExt::scope_key) (a dock's
/// mount id); inside it, the node whose `key` is `lit` is selected and every other keyed node is
/// cleared, so exactly one row shows the cursor. A row only has to declare its `.key(..)`: the host
/// calls this with the cursor it keeps for that region, and nothing is pushed or registered by the
/// row. `None` darkens every row. Rows inside a hidden subtree are skipped and lit once shown.
///
/// Returns whether any node took the write.
pub fn select_key_in_scope(root: &dyn Component, scope: &str, lit: Option<&str>) -> bool {
    walk(root, false, Reach::Shown, &mut |node, inside| {
        let base = node.base();
        let inside = *inside || base.scope_key.as_deref() == Some(scope);
        let hit = match base.key.as_deref() {
            Some(key) if inside => node.set_selected(Some(key) == lit),
            _ => false,
        };
        Step::Into { ctx: inside, hit }
    })
}

/// **Light the named node, and darken every other one it knows about**.
///
/// A container that moves a cursor over its children says which one it is on by that child's own
/// key — the same addressing [`offer_hint_by_key`] and [`set_text_by_key`] use, and for the same
/// reason: nothing is registered, so nothing has to be released when the tree is rebuilt.
///
/// It replaces the caller wiring the two together. A grid used to be handed each card's own state
/// signal (`GridCell::new(key, card.nav_state())`), which works but means every caller has to know
/// the connection exists and make it — and a *described* card cannot make it at all, because a
/// description has no way to name another node's signal. Addressing by key is something both
/// authoring paths can do.
///
/// `keys` is every key the container owns, so exactly one ends lit and the rest are cleared in the
/// same walk — a cursor is single-valued, and clearing separately is how two claims survive at once.
pub fn set_selected_by_key(root: &dyn Component, keys: &[String], lit: Option<&str>) -> bool {
    walk(root, (), Reach::Shown, &mut |node, ()| {
        let mut hit = false;
        if let Some(k) = node.base().key.as_deref()
            && keys.iter().any(|owned| owned == k)
        {
            hit = node.set_selected(Some(k) == lit);
        }
        Step::Into { ctx: (), hit }
    })
}

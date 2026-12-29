//! **Keep the children that are still there; build the ones that are new.**
//!
//! A host whose children come from state rebuilds that list every frame: panes in a column,
//! cards in a stack, rows in a list. Rebuilding the widgets with it throws away everything the
//! widgets were holding — a hint letter written a keystroke ago, an animation mid-play, a
//! scroll offset, focus — and a tree rebuilt every frame is also the app pinned at 100% CPU.
//!
//! So the list is data and the children are matched against it **by the name each one answers to**
//! inside this parent — [`nav::child_name`](crate::nav::child_name): what it declared about itself,
//! or, when it declared nothing, a name derived from what it holds. Nothing new to learn and
//! nothing new to write: a widget that already has a name here keeps it.
//!
//! ⚠️ **The name is the child's own, not its full path.** `identity_of` prefixes the scope its
//! ancestors declared (`col:3/pane:7`), because a letter has to be unique across the screen. A
//! parent matching up its own children knows only the names it asked for, so comparing against the
//! path name matched nothing and rebuilt every child on every frame.
//!
//! ⚠️ **Never gate on `key`.** It is optional by design, and matching on it alone would destroy and
//! rebuild every widget that did not happen to declare one — which is the defect this exists to
//! prevent, arriving through the door it came in by.
//!
//! Written here rather than in each host because it was already written once by hand in
//! `ToastStack`, and wanted again the moment a column had to hold its panes.

use crate::component::{Base, Component};
use crate::nav::child_name;

/// Reconcile `parent`'s children against `wanted`, in `wanted`'s order.
///
/// A child whose identity is still in `wanted` is **kept as it is** — the same widget, still
/// holding its signals, its letter and whatever it was animating. An identity with no child yet is
/// built with `build`. A child nobody asked for is dropped. Afterwards the children are in
/// `wanted`'s order.
///
/// The name is [`nav::child_name`](crate::nav::child_name) — whatever that child answers to inside
/// this parent: a declared `key` or `scope_key`, read through any wrapper around it, and otherwise
/// derived from its content. A caller does not have to key anything for this to work.
///
/// Returns `true` when anything was added, removed or moved, so a caller can ask for the layout
/// pass those need and skip it when the frame changed nothing.
pub fn reconcile_children<C: crate::builders::IntoComponent>(
    parent: &mut dyn Component,
    wanted: &[String],
    mut build: impl FnMut(&str) -> C,
) -> bool {
    // **Ask who each child is before moving any of them.** A derived identity is counted among the
    // siblings that share its name, so it is only meaningful while the tree still stands as it was.
    let names: Vec<Option<String>> = (0..parent.base().children.len())
        .map(|i| child_name(parent, i))
        .collect();
    let wanted: Vec<(String, Option<String>)> =
        wanted.iter().map(|name| (name.clone(), None)).collect();
    reconcile_named(parent.base_mut(), names, &wanted, |name| {
        build(name).into_component()
    })
}

/// Like [`reconcile_children`], with a [`Base`] and a version for each child.
/// A version change requests a fresh child even when its name stays the same.
///
/// Each wanted child is a `(name, version)`: a child that answers to the name and was built from
/// the same version is kept as it is; one built from another version is dropped and built afresh.
/// So a widget whose children come from a summary (a column from its model's key) keeps no table of
/// what each was built from — the child carries it. Children are matched by the `key` they
/// declared, so every one must declare it: it is what a widget that decides its own children writes
/// anyway, and one that did not is rebuilt on every pass.
pub fn reconcile_keyed<C: crate::builders::IntoComponent>(
    base: &mut Base,
    wanted: &[(String, String)],
    mut build: impl FnMut(&str) -> C,
) -> bool {
    let names = base
        .children
        .iter()
        .map(|c| c.base().identity().map(str::to_string))
        .collect();
    let wanted: Vec<(String, Option<String>)> = wanted
        .iter()
        .map(|(name, version)| (name.clone(), Some(version.clone())))
        .collect();
    reconcile_named(base, names, &wanted, |name| {
        let mut child = build(name).into_component();
        child.base_mut().built_from = wanted
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, version)| version.clone());
        child
    })
}

/// The matching itself, given the name each current child answers to. A wanted entry that carries a
/// version only matches a child built from that version.
fn reconcile_named(
    parent: &mut Base,
    names: Vec<Option<String>>,
    wanted: &[(String, Option<String>)],
    mut build: impl FnMut(&str) -> crate::WidgetModel,
) -> bool {
    let versions: Vec<Option<String>> = parent
        .children
        .iter()
        .map(|c| c.base().built_from.clone())
        .collect();
    let same = |i: usize, (name, version): &(String, Option<String>)| {
        names[i].as_deref() == Some(name.as_str())
            && version
                .as_ref()
                .is_none_or(|v| versions[i].as_ref() == Some(v))
    };
    reconcile_matching(&mut parent.children, wanted, same, |(name, _)| build(name)).0
}

/// **The one matcher every reconcile here goes through**: `children` are put back in
/// `wanted`'s order, each wanted entry taking the first child not yet taken that `same(child index,
/// entry)` accepts — kept as it is, still holding its signals, its letter, its focus — and an entry
/// no child answers is built with `build`. Children nobody asked for are dropped, after the wanted
/// ones are back, so a child that merely moved is never destroyed on the way.
///
/// Returns whether anything was added, removed or moved, and for each wanted entry the index the
/// kept child had before (`None` for one built now), so a caller can hand a kept child what changed
/// about it.
pub(crate) fn reconcile_matching<W>(
    children: &mut Vec<crate::WidgetModel>,
    wanted: &[W],
    mut same: impl FnMut(usize, &W) -> bool,
    mut build: impl FnMut(&W) -> crate::WidgetModel,
) -> (bool, Vec<Option<usize>>) {
    // Take the children out so each can be put back at most once — `Option` makes that true by
    // construction rather than by care.
    let mut held: Vec<Option<crate::WidgetModel>> = children.drain(..).map(Some).collect();
    let mut changed = held.len() != wanted.len();
    let mut from = Vec::with_capacity(wanted.len());

    for (at, entry) in wanted.iter().enumerate() {
        let found = (0..held.len()).find(|&i| held[i].is_some() && same(i, entry));
        match found.and_then(|i| held[i].take().map(|child| (i, child))) {
            Some((i, child)) => {
                changed |= i != at;
                children.push(child);
                from.push(Some(i));
            }
            None => {
                children.push(build(entry));
                changed = true;
                from.push(None);
            }
        }
    }
    // Whatever is left was not asked for.
    changed |= held.iter().any(Option::is_some);
    (changed, from)
}

/// **Keep what a re-rendered tree's old self held under its keys** — the step that makes a
/// [`View`](crate::component::View) rendered again from new properties keep its children's values,
/// focus, scroll and animation.
///
/// A unique key can move between parents (D24). Repeated names belong to their
/// respective collections. Never resolve an ambiguous move by traversal order.
pub fn carry_keyed(mut old: crate::WidgetModel, new: &mut crate::WidgetModel) -> bool {
    let moved = carry_moves(&mut old, new, false);
    carry_places(
        places(std::slice::from_mut(&mut old), &[], false),
        places(std::slice::from_mut(new), &[], true),
    ) || moved
}

// A keyed parent normally reconciles its own children. Match unique moves out of
// that collection first, while both source and destination still exist.
struct Location {
    parent: Option<Key>,
    path: Vec<usize>,
}
type Locations = std::collections::HashMap<Key, Option<Location>>;

fn at<'a>(
    root: &'a mut crate::WidgetModel,
    location: &Location,
    key: &Key,
) -> Option<&'a mut crate::WidgetModel> {
    let node = location.path.iter().try_fold(root, |node, &index| {
        node.base_mut().child_on_path_mut(index)
    })?;
    (explicit_key(node.base()).as_ref() == Some(key)).then_some(node)
}
fn locations(
    root: &mut crate::WidgetModel,
    previous: Option<(&mut crate::WidgetModel, &Locations)>,
    within_version: bool,
) -> Locations {
    fn visit(
        node: &mut crate::WidgetModel,
        mut previous: Option<(&mut crate::WidgetModel, &Locations)>,
        parent: Option<&Key>,
        path: &mut Vec<usize>,
        found: &mut Locations,
        within_version: bool,
    ) {
        if node.base().range_departing {
            return;
        }
        let own = explicit_key(node.base());
        if node.base().view_phase.needs_render()
            && let Some((old, locations)) = &mut previous
        {
            let retained = own.as_ref().and_then(|key| {
                let location = locations.get(key)?.as_ref()?;
                Some(at(old, location, key)?.as_mut())
            });
            node.as_mut().prepare_projection(retained);
        }
        if let Some(key) = &own {
            found
                .entry(key.clone())
                .and_modify(|slot| *slot = None)
                .or_insert_with(|| {
                    Some(Location {
                        parent: parent.cloned(),
                        path: path.clone(),
                    })
                });
        }
        let base = node.base_mut();
        // The boundary itself can move. Descendant keys remain local to its version.
        if base.built_from.is_some() && !(within_version && path.is_empty()) {
            return;
        }
        if previous.is_some() {
            crate::builders::apply_bound(base);
        }
        for (index, child) in base.children.iter_mut().enumerate() {
            path.push(index);
            visit(
                child,
                previous.as_mut().map(|(root, index)| (&mut **root, *index)),
                own.as_ref().or(parent),
                path,
                found,
                within_version,
            );
            path.pop();
        }
    }
    let mut found = Locations::new();
    visit(
        root,
        previous,
        None,
        &mut Vec::new(),
        &mut found,
        within_version,
    );
    found
}

fn carry_moves(
    old: &mut crate::WidgetModel,
    new: &mut crate::WidgetModel,
    within_version: bool,
) -> bool {
    let mut previous = locations(old, None, within_version);
    let mut moves = locations(new, Some((old, &previous)), within_version)
        .into_iter()
        .filter_map(|(key, next)| {
            let before = previous.remove(&key)??;
            let after = next?;
            (before.parent != after.parent).then_some((key, before, after))
        })
        .collect::<Vec<_>>();
    // Descendants leaving a container must leave before the container moves.
    moves.sort_by_key(|(_, before, _)| std::cmp::Reverse(before.path.len()));
    let mut moved = false;
    for (key, before, after) in moves {
        if let Some(source) = at(old, &before, &key)
            && let Some(target) = at(new, &after, &key)
        {
            moved |= transfer(source, target);
        }
    }
    moved
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Parent {
    Named(String),
    Structural(std::any::TypeId, usize),
    List(usize),
}

/// Retain the typed identity of a list row across two independent list bindings.
/// A hash selects the bucket only. Equality still compares the original keys.
#[derive(Clone)]
pub(crate) struct ItemKey {
    value: std::rc::Rc<dyn std::any::Any>,
    hash: u64,
    equal: fn(&dyn std::any::Any, &dyn std::any::Any) -> bool,
}

impl ItemKey {
    pub(crate) fn new<K: Eq + std::hash::Hash + 'static>(key: K) -> Self {
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut h);
        Self {
            hash: h.finish(),
            value: std::rc::Rc::new(key),
            equal: |a, b| a.downcast_ref::<K>() == b.downcast_ref::<K>(),
        }
    }
}

impl PartialEq for ItemKey {
    fn eq(&self, other: &Self) -> bool {
        (self.equal)(self.value.as_ref(), other.value.as_ref())
    }
}
impl Eq for ItemKey {}
impl std::hash::Hash for ItemKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Widget(String),
    Row(ItemKey),
    Versioned {
        name: Option<String>,
        version: String,
    },
}

fn explicit_key(base: &Base) -> Option<Key> {
    let name = base.key.clone()?;
    Some(match &base.built_from {
        Some(version) => Key::Versioned {
            name: Some(name),
            version: version.clone(),
        },
        None => Key::Widget(name),
    })
}

fn local_key(base: &Base) -> Option<Key> {
    explicit_key(base)
        .or_else(|| {
            base.built_from.as_ref().map(|version| Key::Versioned {
                name: None,
                version: version.clone(),
            })
        })
        .or_else(|| base.item_key.clone().map(Key::Row))
}

/// Whether reconciliation can retain this node and leave it in charge of its children.
pub(crate) fn has_local_key(base: &Base) -> bool {
    local_key(base).is_some()
}

type Places<'a> = std::collections::HashMap<Key, Vec<(Vec<Parent>, &'a mut crate::WidgetModel)>>;

fn places<'a>(
    nodes: &'a mut [crate::WidgetModel],
    ranges: &[crate::builders::Bound],
    fresh: bool,
) -> Places<'a> {
    let mut found = Places::new();
    collect(nodes, ranges, fresh, &mut Vec::new(), &mut found);
    found
}

/// Stop at a key. Its children are matched only after the parent type matches,
/// and a mounted view owns reconciliation of the tree it renders.
fn collect<'a>(
    nodes: &'a mut [crate::WidgetModel],
    ranges: &[crate::builders::Bound],
    fresh: bool,
    path: &mut Vec<Parent>,
    found: &mut Places<'a>,
) {
    let mut ordinal = 0;
    for (index, node) in nodes.iter_mut().enumerate() {
        if node.base().range_departing {
            continue;
        }
        let depth = path.len();
        if let Some(list) = crate::builders::Bound::collection(ranges, index) {
            path.push(Parent::List(list));
        }
        if let Some(key) = local_key(node.base()) {
            found.entry(key).or_default().push((path.clone(), node));
        } else {
            let parent = match node.base().scope_key.clone() {
                Some(name) => Parent::Named(name),
                None => Parent::Structural(node.as_mut().as_any_mut().type_id(), ordinal),
            };
            ordinal += 1;
            path.push(parent);
            let base = node.base_mut();
            if fresh {
                crate::builders::apply_bound(base);
            }
            let fields = &mut **base;
            collect(&mut fields.children, &fields.bound, fresh, path, found);
        }
        path.truncate(depth);
    }
}

fn carry_places(mut previous: Places<'_>, next: Places<'_>) -> bool {
    let mut carried = false;
    for (key, mut new) in next {
        let Some(mut old) = previous.remove(&key) else {
            continue;
        };
        if matches!(key, Key::Widget(_))
            && let ([(_, before)], [(_, after)]) = (old.as_mut_slice(), new.as_mut_slice())
        {
            carried |= transfer(before, after);
            continue;
        }
        let mut local = std::collections::HashMap::new();
        for (path, node) in old {
            local
                .entry(path)
                .or_insert_with(std::collections::VecDeque::new)
                .push_back(node);
        }
        for (path, node) in new {
            if let Some(before) = local
                .get_mut(&path)
                .and_then(std::collections::VecDeque::pop_front)
            {
                carried |= transfer(before, node);
            }
        }
    }
    carried
}

fn transfer(old: &mut crate::WidgetModel, new: &mut crate::WidgetModel) -> bool {
    if old.as_mut().as_any_mut().type_id() != new.as_mut().as_any_mut().type_id() {
        return false;
    }
    if old.base().built_from.is_some() && old.base().built_from == new.base().built_from {
        carry_moves(old, new, true);
    }
    new.hand_to(old.as_mut());
    std::mem::swap(old, new);
    true
}

pub(crate) fn carry_children(old: &mut Base, new: &mut Base) {
    if old.children.is_empty() {
        return;
    }
    crate::builders::apply_bound(new);
    let old = &mut **old;
    let new = &mut **new;
    carry_places(
        places(&mut old.children, &old.bound, false),
        places(&mut new.children, &new.bound, true),
    );
}

/// The newly authored bindings and handlers travel together. Move only runtime state
/// across the boundary, leaving old signal handles with the scope that created them.
pub(crate) fn refresh_native(fresh: &mut (impl Component + ?Sized), kept: &mut dyn Component) {
    let lifetime = &kept.base().lifetime;
    if lifetime.mounted && !lifetime.follows_declaration() && kept.intrinsic_hooks().declared() {
        // A mount guard can close over receiver fields. Keep that receiver and
        // the scope that created its fields, refreshing only its declaration.
        let old = kept.base_mut();
        let new = fresh.base_mut();
        carry_children(old, new);
        inherit_runtime(old, new);
        std::mem::swap(old, new);
        return;
    }
    carry_children(kept.base_mut(), fresh.base_mut());
    inherit_runtime(kept.base_mut(), fresh.base_mut());
    fresh.exchange(kept.as_any_mut());
    crate::component::reaction::rebind(kept);
}

/// Keep the identity of a mounted instance without retaining its old declaration.
pub(crate) fn inherit_runtime(old: &mut Base, new: &mut Base) {
    use heca_reactive::{SignalGet, SignalUpdate};
    new.inherit_focus(old);
    std::mem::swap(&mut new.pointer, &mut old.pointer);
    std::mem::swap(&mut new.pointer.hovered, &mut old.pointer.hovered);
    new.pointer.hovered.set(old.pointer.hovered.get_untracked());
    std::mem::swap(&mut new.lifetime, &mut old.lifetime);
    new.lifetime.children_changed = true;
    new.presence.inherit_gesture(&mut old.presence);
    if new.presence.dismissed() {
        new.visible.set(false);
    }
}

/// Commit followed child lists before a host needs to address the new seats (for example
/// to transfer keyboard focus in the same transaction). A layout or input pass also does this.
pub fn settle_children(base: &mut crate::Base) {
    crate::builders::settle_children(base);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builders::{IdentityExt, Parent};
    use crate::widgets::Flex;

    fn build(key: &str) -> crate::WidgetModel {
        crate::WidgetModel::new(Flex::column().key(key))
    }

    fn keys(parent: &dyn Component) -> Vec<String> {
        parent
            .base()
            .children
            .iter()
            .map(|c| c.base().key.clone().unwrap_or_default())
            .collect()
    }

    fn with(wanted: &[&str]) -> Flex {
        let mut parent = Flex::column();
        let w: Vec<String> = wanted.iter().map(|s| s.to_string()).collect();
        reconcile_children(&mut parent, &w, build);
        parent
    }

    /// **A widget with only its base reconciles its own keyed children**, keeping the ones still
    /// wanted exactly as they are.
    #[test]
    fn a_widget_reconciles_its_own_keyed_children_from_its_base_alone() {
        let wanted = |names: &[&str]| -> Vec<(String, String)> {
            names
                .iter()
                .map(|s| (s.to_string(), "v1".to_string()))
                .collect()
        };
        let mut parent = Flex::column();
        reconcile_keyed(parent.base_mut(), &wanted(&["a", "b"]), build);
        parent.base_mut().children[0].base_mut().set_hidden(true);
        let changed = reconcile_keyed(parent.base_mut(), &wanted(&["a", "c"]), build);
        assert!(changed);
        assert_eq!(keys(&parent), ["a", "c"]);
        assert!(
            parent.base().children[0].base().style.layout.hidden,
            "a was kept, not rebuilt"
        );
    }

    /// **A child built from another version is rebuilt; one built from the same version is kept** —
    /// the child carries what it was built from, so its parent keeps no table of it.
    #[test]
    fn a_keyed_child_is_rebuilt_only_when_its_version_changed() {
        let want = |a: &str, b: &str| -> Vec<(String, String)> {
            vec![("a".into(), a.into()), ("b".into(), b.into())]
        };
        let mut parent = Flex::column();
        reconcile_keyed(parent.base_mut(), &want("1", "1"), build);
        // Marks only these instances carry.
        for child in parent.base_mut().children.iter_mut() {
            child.base_mut().set_hidden(true);
        }

        let changed = reconcile_keyed(parent.base_mut(), &want("1", "2"), build);
        assert!(changed);
        let hidden = |i: usize| parent.base().children[i].base().style.layout.hidden;
        assert!(hidden(0), "a, same version, is the same widget");
        assert!(!hidden(1), "b, new version, was built afresh");
        assert_eq!(
            parent.base().children[1].base().built_from.as_deref(),
            Some("2")
        );

        assert!(
            !reconcile_keyed(parent.base_mut(), &want("1", "2"), build),
            "nothing changed"
        );
    }

    /// An empty parent builds everything asked for, in order.
    #[test]
    fn the_first_pass_builds_the_whole_list() {
        let parent = with(&["a", "b", "c"]);
        assert_eq!(keys(&parent), ["a", "b", "c"]);
    }

    /// **The point of the whole thing: an unchanged child is the SAME widget.**
    ///
    /// Not merely a widget with the same key — the same one, still holding whatever it was
    /// holding. A pane that is rebuilt loses the letter the picker wrote into it a keystroke ago,
    /// and a tree rebuilt every frame is the app at 100% CPU.
    #[test]
    fn a_child_that_is_still_wanted_is_not_rebuilt() {
        let mut parent = with(&["a", "b"]);
        // Mark the one we expect to survive, in a way only that instance carries.
        parent.base_mut().children[1].base_mut().set_hidden(true);

        let w: Vec<String> = ["b", "a", "c"].iter().map(|s| s.to_string()).collect();
        reconcile_children(&mut parent, &w, build);

        assert_eq!(keys(&parent), ["b", "a", "c"]);
        assert!(
            parent.base().children[0].base().style.layout.hidden,
            "the surviving child was rebuilt: it lost what it was holding",
        );
    }

    /// **A child that declared nothing is still matched**, because identity is derived from what
    /// it holds. `key` is optional in this framework, and matching on it alone would destroy and
    /// rebuild every unkeyed widget on every pass — which is the defect this function exists to
    /// prevent.
    #[test]
    fn a_child_with_no_key_is_matched_by_what_it_holds() {
        use crate::widgets::Label;
        let mut parent = Flex::column()
            .child(Flex::column().child(Label::new("alpha")))
            .child(Flex::column().child(Label::new("beta")));
        // Mark "beta" so a rebuild is detectable.
        parent.base_mut().children[1].base_mut().set_hidden(true);

        let names: Vec<String> = (0..2)
            .map(|i| child_name(&parent, i).expect("a widget always has a name"))
            .collect();
        assert_eq!(
            names,
            ["alpha", "beta"],
            "derived from content, not from a key"
        );

        // Ask for them in the other order, supplying no key anywhere.
        let wanted = vec![names[1].clone(), names[0].clone()];
        reconcile_children(&mut parent, &wanted, |_| Flex::column());

        assert!(
            parent.base().children[0].base().style.layout.hidden,
            "the unkeyed child was rebuilt instead of moved",
        );
    }

    /// **Two children holding the SAME thing are still two children.**
    ///
    /// A derived name would collide, so identity counts the ones that share it: the first wears
    /// the bare name and the rest are numbered. Without that, a list of identical rows would
    /// reconcile every one of them onto the first and throw the others away.
    #[test]
    fn two_children_with_the_same_content_are_told_apart() {
        use crate::widgets::Label;
        let row = || Flex::column().child(Label::new("same"));
        let mut parent = Flex::column().child(row()).child(row()).child(row());

        let names: Vec<String> = (0..3)
            .map(|i| child_name(&parent, i).expect("a widget always has a name"))
            .collect();
        assert_eq!(
            names,
            ["same", "same[1]", "same[2]"],
            "identical content must not collapse to one name",
        );

        // Mark the last one, then ask for them reversed.
        parent.base_mut().children[2].base_mut().set_hidden(true);
        let wanted: Vec<String> = names.iter().rev().cloned().collect();
        reconcile_children(&mut parent, &wanted, |_| Flex::column());

        assert_eq!(
            parent.base().children.len(),
            3,
            "none of the three was lost"
        );
        assert!(
            parent.base().children[0].base().style.layout.hidden,
            "the third row was rebuilt instead of moved: identical rows were confused",
        );
    }

    /// **A parent with a key of its own still matches its children.**
    ///
    /// `identity_of` puts the scope in front of a name — a pane inside a column is `col:3/pane:7`,
    /// not `pane:7` — because a letter has to be unique across the screen. Matching against that
    /// compares a name the caller never asked for, so nothing matched and every child was rebuilt
    /// on every frame: the panes lost their letters and the app sat at 100% CPU.
    #[test]
    fn a_keyed_parent_does_not_rebuild_its_children_every_pass() {
        let mut parent = Flex::column()
            .key("col:3")
            .child(Flex::column().key("pane:7"))
            .child(Flex::column().key("pane:8"));
        parent.base_mut().children[0].base_mut().set_hidden(true);

        let wanted = vec!["pane:7".to_string(), "pane:8".to_string()];
        let changed = reconcile_children(&mut parent, &wanted, build);

        assert!(!changed, "nothing changed, so nothing should be reported");
        assert!(
            parent.base().children[0].base().style.layout.hidden,
            "the child was rebuilt: the parent's own key was counted against it",
        );
    }

    /// A key that has gone takes its child with it.
    #[test]
    fn a_child_nobody_wants_is_dropped() {
        let mut parent = with(&["a", "b", "c"]);
        let w = vec!["a".to_string(), "c".to_string()];
        reconcile_children(&mut parent, &w, build);
        assert_eq!(keys(&parent), ["a", "c"]);
    }

    /// Reordering alone keeps every widget — it is a move, never a rebuild.
    #[test]
    fn reordering_moves_children_rather_than_remaking_them() {
        let mut parent = with(&["a", "b", "c"]);
        for (i, child) in parent.base_mut().children.iter_mut().enumerate() {
            child.base_mut().set_hidden(i == 2);
        }
        let w: Vec<String> = ["c", "b", "a"].iter().map(|s| s.to_string()).collect();
        reconcile_children(&mut parent, &w, build);

        assert_eq!(keys(&parent), ["c", "b", "a"]);
        assert!(
            parent.base().children[0].base().style.layout.hidden,
            "'c' was rebuilt on the way",
        );
    }

    /// Nothing changed means nothing to report, so a caller can skip the work a change needs.
    #[test]
    fn an_unchanged_list_reports_no_change() {
        let mut parent = with(&["a", "b"]);
        let w: Vec<String> = ["a", "b"].iter().map(|s| s.to_string()).collect();
        assert!(!reconcile_children(&mut parent, &w, build));
    }

    /// …and every kind of change does report one.
    #[test]
    fn adding_removing_and_moving_all_report_a_change() {
        let mut parent = with(&["a", "b"]);
        let added: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        assert!(reconcile_children(&mut parent, &added, build), "added");

        let moved: Vec<String> = ["c", "a", "b"].iter().map(|s| s.to_string()).collect();
        assert!(reconcile_children(&mut parent, &moved, build), "moved");

        let removed: Vec<String> = ["c", "a"].iter().map(|s| s.to_string()).collect();
        assert!(reconcile_children(&mut parent, &removed, build), "removed");
    }
}

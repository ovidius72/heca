//! The children retained for their exit and the ones playing an arrival.

/// **The children a keyed range is playing out** — a child whose key left, closing where it stood
/// (React's `TransitionGroup`, Flutter's `AnimatedList`, SwiftUI's `.transition`): it keeps its
/// place in the range, among the children still shown, until its exit has played, and only then
/// goes. A child with no animation of its own goes at once, as it always did.
pub(super) struct Leaving<S> {
    /// Each by its identity, the place in the range it left from, and the key it was shown by —
    /// kept, with the values the child reads, until the child goes: a widget never outlives what
    /// it reads.
    children: Vec<(u64, usize, S)>,
    /// The children themselves while the range is being put in step.
    held: Vec<(usize, crate::WidgetModel)>,
    /// The keys whose child has just gone: freed by this pass, and in no order meanwhile.
    finished: Vec<S>,
}

impl<S> Default for Leaving<S> {
    fn default() -> Self {
        Self {
            children: Vec::new(),
            held: Vec::new(),
            finished: Vec::new(),
        }
    }
}

impl<S: Clone + PartialEq> Leaving<S> {
    /// The keys of the children still leaving.
    pub(super) fn keys(&self) -> Vec<S> {
        self.children
            .iter()
            .map(|(_, _, key)| key.clone())
            .collect()
    }

    /// The keys that are not in the range's order — still leaving, or just gone.
    pub(super) fn apart(&self) -> Vec<S> {
        let mut keys = self.keys();
        keys.extend(self.finished.iter().cloned());
        keys
    }

    pub(super) fn is_empty(&self) -> bool {
        self.children.is_empty()
    }

    /// **Take the leaving children out of the range**, keeping the ones still playing their exit;
    /// what is left is the shown children, one per shown key.
    pub(super) fn take_out(
        &mut self,
        range: &mut Vec<crate::WidgetModel>,
    ) -> Vec<crate::WidgetModel> {
        let mut live = Vec::with_capacity(range.len());
        let mut playing = Vec::new();
        let mut still = Vec::new();
        self.finished.clear();
        for child in range.drain(..) {
            let id = child.base().focus_id();
            match self.children.iter().find(|(held, _, _)| *held == id) {
                Some((_, at, key)) if still_leaving(child.as_ref()) => {
                    still.push((id, *at, key.clone()));
                    playing.push((*at, child));
                }
                // Its exit has played: it goes now, and its key with it.
                Some((_, _, key)) => self.finished.push(key.clone()),
                None => live.push(child),
            }
        }
        self.children = still;
        self.held = playing;
        live
    }

    /// Reopen a returning child before its key is submitted to the live list again.
    /// Both vectors are populated together in range order by take_out and hold.
    pub(super) fn reclaim(&mut self, key: &S) -> Option<crate::WidgetModel> {
        let index = self.children.iter().position(|(_, _, old)| old == key)?;
        let (id, _, _) = self.children.swap_remove(index);
        let (_, mut child) = self.held.swap_remove(index);
        debug_assert_eq!(id, child.base().focus_id());
        child.base_mut().range_departing = false;
        child.show();
        Some(child)
    }

    pub(super) fn finished(&self) -> &[S] {
        &self.finished
    }

    /// **A shown child whose key left**: it plays its exit and is held where it was; one with no
    /// exit to play goes now.
    pub(super) fn hold(&mut self, at: usize, mut child: crate::WidgetModel, key: S) {
        if child
            .presence()
            .is_some_and(|p| p.is_animated() && p.is_open())
        {
            child.close();
            child.base_mut().range_departing = true;
            self.children.push((child.base().focus_id(), at, key));
            self.held.push((at, child));
        }
    }

    /// **Put the range back together** — the shown children in their order, each leaving child
    /// at the place it left from. Returns whether any is still leaving, which keeps the range
    /// being put in step each frame until the last exit has played.
    pub(super) fn put_back(
        &mut self,
        live: Vec<crate::WidgetModel>,
        range: &mut Vec<crate::WidgetModel>,
    ) -> bool {
        *range = live;
        let mut held = std::mem::take(&mut self.held);
        held.sort_by_key(|(at, _)| *at);
        for (at, child) in held {
            let at = at.min(range.len());
            range.insert(at, child);
        }
        !self.children.is_empty()
    }
}

/// **A new child plays its arrival** — one with an animation of its own that is made open starts
/// closed and opens, so it comes in as it would go out; one with none simply is there, and one
/// made closed (a layer that opens on its own value) is left as it said.
pub(super) fn arriving(mut child: crate::WidgetModel) -> crate::WidgetModel {
    if child
        .presence()
        .is_some_and(|p| p.is_animated() && p.is_open())
    {
        child.base_mut().presence.assume_open(false);
        child.show();
    }
    child
}

/// Whether a child is still on screen on its way out.
fn still_leaving(child: &dyn crate::component::Component) -> bool {
    child
        .presence()
        .is_some_and(crate::animation::Presence::is_leaving)
}

//! **The options a value chooses from** — what [`Tabs`](super::Tabs) and
//! [`Select`](super::Select) hold. Their options are their [`Choice`] children, found by type at
//! each layout (inside a wrapper transparent to layout too), so they are given as any children are:
//! `.child(..)`, also a list that changes. The value is the chosen option's `value` — a `String`,
//! not a position — controlled or uncontrolled as every value the user changes
//! ([`Controlled`]).
//!
//! Written once here, so the two cannot answer "which option is chosen" apart.

use crate::Component as _;
use crate::builders::Controlled;
use crate::widgets::Choice;
use heca_reactive::{Memo, ReadSignal, Signal, SignalGet, SignalUpdate, SignalWith};
use std::{cell::Cell, collections::HashSet, rc::Rc};

/// **How an option sits in what holds it** — the option follows it; nothing writes its style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum OptionLook {
    /// On its own, or a segment of a strip: the option's own padding.
    #[default]
    Own,
    /// A row of a dropdown list: its box spans the list, its content starts on the trigger's inset
    /// and stops short of the chevron and the scrollbar lane.
    ListRow,
}

/// A question asked of an option by its value (is it chosen? is the cursor on it?).
pub(crate) type ByValue = Rc<dyn Fn(&str) -> bool>;

/// What an option follows from its current parent.
pub(crate) struct OptionGroup {
    pub(crate) owner: OptionOwner,
    /// Whether this option shows chosen, by its value — read where the option follows it.
    pub(crate) chosen: ByValue,
    /// Only one occurrence can hold the cursor, even when values repeat.
    pub(crate) cursor: Option<Rc<dyn Fn(u64) -> bool>>,
    /// What its own click does, with its mounted identity.
    pub(crate) pick: Option<Rc<dyn Fn(u64)>>,
    /// How it sits in the set.
    pub(crate) look: OptionLook,
}

impl OptionGroup {
    pub(crate) fn contains(&self, node: u64) -> bool {
        self.owner
            .active
            .try_with(|choices| choices.is_some_and(|choices| choices.contains(&node)))
    }
}

pub(crate) struct OptionOwner {
    active: Memo<HashSet<u64>>,
}

/// A mounted occurrence distinguishes equal values. Its value survives a remount.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct OptionId {
    node: u64,
    value: String,
    disabled: ReadSignal<bool>,
    // Refresh membership when eligibility changes. A shared memo must never
    // subscribe to a child signal whose disposal detaches its observers.
    disabled_at_refresh: bool,
}

impl OptionId {
    fn enabled(&self) -> bool {
        self.disabled.try_get_untracked() == Some(false)
    }
}

/// **The value and the options it is one of.**
#[derive(Clone)]
pub(crate) struct Options {
    value: Controlled<String>,
    /// The options' values, in order, as last gathered during layout or before input.
    values: Signal<Vec<OptionId>>,
    active: Memo<HashSet<u64>>,
    /// A shown View still needs to render before this option set is complete.
    pending: Rc<Cell<bool>>,
    #[cfg(test)]
    pub(super) cursor_resolutions: Rc<Cell<usize>>,
}

impl Options {
    pub(crate) fn owner(&self) -> OptionOwner {
        OptionOwner {
            active: self.active,
        }
    }

    pub(crate) fn inherit(&self, old: &Self) {
        self.value.inherit(&old.value);
    }

    /// No option yet, nothing chosen.
    pub(crate) fn new(base: &crate::Base) -> Self {
        let values = heca_reactive::signal(Vec::<OptionId>::new());
        let active = base.scoped(|| {
            heca_reactive::create_memo(move |_| {
                values.with(|rows| rows.iter().map(|row| row.node).collect())
            })
        });
        Self {
            value: Controlled::new(String::new()),
            values,
            active,
            pending: Rc::default(),
            #[cfg(test)]
            cursor_resolutions: Rc::default(),
        }
    }

    /// The caller's value (React's `value`).
    pub(crate) fn control(
        &self,
        value: impl crate::builders::IntoLive<String>,
        base: &crate::component::Base,
    ) {
        self.value.control(value, base);
    }

    /// Where it starts, then its own (React's `defaultValue`).
    pub(crate) fn start_at(&self, value: String, base: &crate::component::Base) {
        self.value.start_at(value, base);
    }

    /// What to do when the user picks an option, with its value.
    pub(crate) fn on_change(&self, f: impl Fn(String) + 'static) {
        self.value.on_change(f);
    }

    /// **The option shown chosen**: the value, when it names an option; the first option
    /// otherwise — a strip or a select always shows one. Read where it is followed.
    pub(crate) fn shown(&self) -> Option<String> {
        self.shown_option().map(|option| option.value)
    }

    /// The cursor follows the selection until the user points to another row.
    pub(crate) fn cursor(
        &self,
        base: &crate::Base,
        highlight: Signal<Option<OptionId>>,
    ) -> Memo<Option<(usize, u64)>> {
        let options = self.clone();
        base.scoped(move || heca_reactive::create_memo(move |_| options.resolve_cursor(highlight)))
    }

    fn resolve_cursor(&self, highlight: Signal<Option<OptionId>>) -> Option<(usize, u64)> {
        let value = self.value.signal().get();
        #[cfg(test)]
        self.cursor_resolutions
            .set(self.cursor_resolutions.get() + 1);
        let highlight = highlight.get();
        self.values.with(|values| {
            let at = highlight
                .as_ref()
                .and_then(|row| highlighted_index(values, row))
                .or_else(|| {
                    let mut enabled = values.iter().enumerate().filter(|(_, row)| row.enabled());
                    enabled
                        .clone()
                        .find(|(_, row)| row.value == value)
                        .or_else(|| enabled.next())
                        .map(|(at, _)| at)
                })?;
            Some((at, values[at].node))
        })
    }

    fn shown_option(&self) -> Option<OptionId> {
        let value = self.value.signal().get();
        self.values.with(|values| {
            values
                .iter()
                .find(|row| row.value == value)
                .or_else(|| values.first())
                .cloned()
        })
    }

    /// Where the option shown chosen is among the options, now.
    pub(crate) fn shown_index(&self) -> Option<usize> {
        let value = self.value.current();
        self.values.with_untracked(|values| {
            values
                .iter()
                .position(|row| row.value == value)
                .or((!values.is_empty()).then_some(0))
        })
    }

    /// How many options there are — read where it is followed.
    pub(crate) fn count(&self) -> usize {
        self.values.with(Vec::len)
    }

    /// Follow the same mounted row, then the same value if its view was replaced.
    pub(crate) fn index_of(&self, option: &OptionId) -> Option<usize> {
        self.values
            .with_untracked(|values| highlighted_index(values, option))
    }

    pub(crate) fn option_at(&self, at: usize) -> Option<OptionId> {
        self.values.with_untracked(|values| values.get(at).cloned())
    }

    pub(crate) fn enabled_at(&self, at: usize) -> bool {
        self.values
            .with_untracked(|values| values.get(at).is_some_and(OptionId::enabled))
    }

    pub(crate) fn enabled_node_at(&self, at: usize, node: u64) -> bool {
        self.values.with_untracked(|values| {
            values
                .get(at)
                .is_some_and(|row| row.node == node && row.enabled())
        })
    }

    /// How many options there are, now.
    pub(crate) fn len(&self) -> usize {
        self.values.with_untracked(Vec::len)
    }

    /// The option at `at`, now.
    pub(crate) fn value_at(&self, at: usize) -> Option<String> {
        self.option_at(at).map(|row| row.value)
    }

    /// Pick this mounted occurrence, even if another tab carries the same value.
    pub(crate) fn pick_node(&self, node: u64) {
        let value = self.values.with_untracked(|values| {
            values
                .iter()
                .find(|row| row.node == node && row.enabled())
                .map(|row| row.value.clone())
        });
        if let Some(value) = value {
            self.value.user_changed(value);
        }
    }

    /// **The user picked the enabled option at `at`**, if any.
    pub(crate) fn pick_at(&self, at: usize) {
        if let Some(row) = self.option_at(at).filter(OptionId::enabled) {
            self.value.user_changed(row.value);
        }
    }

    /// Move to the next distinct enabled option in this direction.
    pub(crate) fn step(&self, by: isize) {
        let Some(now) = self.shown_index() else {
            return;
        };
        let next = self.values.with_untracked(|values| {
            let eligible = |row: &&OptionId| row.enabled() && row.value != values[now].value;
            let row = if by < 0 {
                values[..now].iter().rev().find(eligible)
            } else {
                values[now + 1..].iter().find(eligible)
            };
            row.map(|row| row.value.clone())
        });
        if let Some(value) = next {
            self.value.user_changed(value);
        }
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.pending.get()
    }

    /// Snapshot the choices after the runtime puts the live ranges in step, even if their
    /// physical order was unchanged (a returning item can reverse its exit in place).
    pub(crate) fn refresh(
        &self,
        parent: &mut crate::Base,
        group: &Rc<OptionGroup>,
        each: &mut dyn FnMut(&Choice, &[usize]),
    ) {
        let container = parent.focus_id();
        let mut values = Vec::new();
        let pending = walk(
            &mut parent.children,
            &mut Vec::new(),
            true,
            &mut |choice, path, active| {
                choice.join(group, container);
                let node = choice.base().focus_id();
                if active {
                    values.push(OptionId {
                        node,
                        value: choice.value().to_string(),
                        disabled: choice.base().disabled.read_only(),
                        disabled_at_refresh: choice.base().disabled.get_untracked(),
                    });
                    each(choice, path);
                }
            },
        );
        self.pending.set(pending);
        if self.values.with_untracked(|now| *now != values) {
            self.values.set(values);
        }
    }

    /// Find and mark the choices after gathering them for layout.
    pub(crate) fn gather(
        &self,
        parent: &mut crate::Base,
        group: &Rc<OptionGroup>,
        each: &mut dyn FnMut(&Choice, bool),
    ) {
        self.refresh(parent, group, &mut |_, _| {});
        let shown = self.shown_index().and_then(|at| self.value_at(at));
        walk(
            &mut parent.children,
            &mut Vec::new(),
            true,
            &mut |choice, _, active| {
                if active {
                    each(choice, shown.as_deref() == Some(choice.value()));
                }
            },
        );
    }
}

fn highlighted_index(values: &[OptionId], previous: &OptionId) -> Option<usize> {
    if let Some((at, row)) = values
        .iter()
        .enumerate()
        .find(|(_, row)| row.node == previous.node)
    {
        return row.enabled().then_some(at);
    }
    // A replacement may carry the same value. A disabled occurrence that's still present
    // releases the cursor instead of silently shifting it to an equal neighbor.
    values
        .iter()
        .position(|row| row.value == previous.value && row.enabled())
}

/// Every [`Choice`] among `children`, in order, looking inside a wrapper transparent to layout —
/// to the layout it *is* the widget it wraps.
fn walk(
    children: &mut [crate::WidgetModel],
    path: &mut Vec<usize>,
    active: bool,
    f: &mut dyn FnMut(&mut Choice, &[usize], bool),
) -> bool {
    let mut pending = false;
    for (index, child) in children.iter_mut().enumerate() {
        // An exiting item still occupies its layout slot, but left the source.
        let active = active
            && child.is_shown()
            && !child
                .presence()
                .is_some_and(crate::animation::Presence::is_leaving);
        path.push(index);
        if let Some(choice) = child.as_mut().as_any_mut().downcast_mut::<Choice>() {
            f(choice, path, active);
        } else if child.base().transparent {
            pending |= active && child.base().view_phase != crate::component::ViewPhase::Ready;
            pending |= walk(&mut child.base_mut().children, path, active, f);
        }
        path.pop();
    }
    pending
}

#[cfg(test)]
#[test]
fn dropping_the_control_disposes_its_active_membership() {
    let base = crate::Base::new();
    let options = Options::new(&base);
    assert!(options.active.try_with_untracked(|active| active.is_some()));
    drop(base);
    assert!(options.active.try_with_untracked(|active| active.is_none()));
}

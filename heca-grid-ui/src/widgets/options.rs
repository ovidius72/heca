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
use heca_reactive::{Signal, SignalGet, SignalUpdate, SignalWith};
use std::rc::Rc;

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

/// What is done with an option's value (it was picked).
pub(crate) type WithValue = Rc<dyn Fn(&str)>;

/// **What an option is told when it joins a set** — once, the first layout that finds it.
#[derive(Clone)]
pub(crate) struct OptionGroup {
    /// Whether this option shows chosen, by its value — read where the option follows it.
    pub(crate) chosen: ByValue,
    /// Only one occurrence can hold the cursor, even when values repeat.
    pub(crate) cursor: Option<Rc<dyn Fn(u64) -> bool>>,
    /// What its own click does, with its value — `None` when the set hears its clicks itself.
    pub(crate) pick: Option<WithValue>,
    /// How it sits in the set.
    pub(crate) look: OptionLook,
}

/// A mounted occurrence distinguishes equal values. Its value survives a remount.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OptionId {
    node: u64,
    value: String,
}

/// **The value and the options it is one of.**
#[derive(Clone)]
pub(crate) struct Options {
    value: Controlled<String>,
    /// The options' values, in order, as the last layout found them.
    values: Signal<Vec<OptionId>>,
}

impl Options {
    pub(crate) fn inherit(&self, old: &Self) {
        self.value.inherit(&old.value);
    }

    /// No option yet, nothing chosen.
    pub(crate) fn new() -> Self {
        Self {
            value: Controlled::new(String::new()),
            values: heca_reactive::signal(Vec::new()),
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
    pub(crate) fn cursor_node(&self, highlight: Signal<Option<OptionId>>) -> Option<u64> {
        highlight
            .get()
            .or_else(|| self.shown_option())
            .map(|row| row.node)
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
        self.values.with_untracked(|values| {
            values
                .iter()
                .position(|row| row == option)
                .or_else(|| values.iter().position(|row| row.value == option.value))
        })
    }

    pub(crate) fn option_at(&self, at: usize) -> Option<OptionId> {
        self.values.with_untracked(|values| values.get(at).cloned())
    }

    /// How many options there are, now.
    pub(crate) fn len(&self) -> usize {
        self.values.with_untracked(Vec::len)
    }

    /// The option at `at`, now.
    pub(crate) fn value_at(&self, at: usize) -> Option<String> {
        self.option_at(at).map(|row| row.value)
    }

    /// **The user picked `value`.**
    pub(crate) fn pick(&self, value: &str) {
        self.value.user_changed(value.to_string());
    }

    /// **The user picked the option at `at`** — nothing when there is none there.
    pub(crate) fn pick_at(&self, at: usize) {
        if let Some(value) = self.value_at(at) {
            self.pick(&value);
        }
    }

    /// **The user moved the choice by `by` options** — stopping at the first and the last.
    pub(crate) fn step(&self, by: isize) {
        let Some(now) = self.shown_index() else {
            return;
        };
        let last = self.len().saturating_sub(1);
        let current = self.value_at(now);
        let mut next = now.saturating_add_signed(by).min(last);
        while next != now && self.value_at(next) == current {
            let further = next.saturating_add_signed(by.signum()).min(last);
            if further == next {
                return;
            }
            next = further;
        }
        self.pick_at(next);
    }

    /// Only layout has rendered every option. Dispatch can refresh paths before
    /// that, when a newly mounted view has not yet supplied its Choice.
    pub(crate) fn settle(&self) {
        let current = self.value.current();
        let fallback = self.values.with_untracked(|values| {
            if values.iter().any(|row| row.value == current) {
                None
            } else {
                values.first().map(|row| row.value.clone())
            }
        });
        if let Some(first) = fallback {
            self.value.settle(first);
        }
    }

    /// **Find the options among `children`**, in order — the `Choice` children, and those inside
    /// a wrapper transparent to layout — and tell each new one how it belongs (`group`, once).
    /// `each` sees every option, with the one shown chosen marked, after it has joined.
    pub(crate) fn gather(
        &self,
        children: &mut [crate::WidgetModel],
        group: &OptionGroup,
        each: &mut dyn FnMut(&Choice, bool, &[usize]),
    ) {
        let mut values = Vec::new();
        let mut path = Vec::new();
        walk(children, &mut path, &mut |choice, _| {
            choice.join(group);
            values.push(OptionId {
                node: choice.base().focus_id(),
                value: choice.value().to_string(),
            });
        });
        if self.values.with_untracked(|now| *now != values) {
            self.values.set(values);
        }
        let shown = self.shown_index().and_then(|at| self.value_at(at));
        walk(children, &mut path, &mut |choice, path| {
            each(choice, shown.as_deref() == Some(choice.value()), path);
        });
    }
}

/// Every [`Choice`] among `children`, in order, looking inside a wrapper transparent to layout —
/// to the layout it *is* the widget it wraps.
fn walk(
    children: &mut [crate::WidgetModel],
    path: &mut Vec<usize>,
    f: &mut dyn FnMut(&mut Choice, &[usize]),
) {
    for (index, child) in children.iter_mut().enumerate() {
        // An exiting item still occupies its layout slot, but left the source.
        if child
            .presence()
            .is_some_and(crate::animation::Presence::is_leaving)
        {
            continue;
        }
        path.push(index);
        if let Some(choice) = child.as_mut().as_any_mut().downcast_mut::<Choice>() {
            f(choice, path);
        } else if child.base().transparent {
            walk(&mut child.base_mut().children, path, f);
        }
        path.pop();
    }
}

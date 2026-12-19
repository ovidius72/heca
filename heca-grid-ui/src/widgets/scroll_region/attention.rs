//! Offscreen attention belongs to the viewport, not to the widget showing its counts.

use super::{ScrollRegion, geometry::is_content};
use crate::component::{Component, observed_box};
use crate::widgets::{RevealEdge, ScrollFacts};
use crate::{FlashHandle, Rectangle, Tone};
use heca_reactive::{
    Memo, ReadSignal, Signal, SignalGet, SignalUpdate, SignalWith, create_memo, signal,
};
use std::time::{Duration, Instant};

#[cfg(test)]
thread_local! {
    pub(super) static INDEX_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(super) static CLASSIFICATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The typed property a region supplies once to its pinned widget. Read [`facts`](Self::facts)
/// inside a live builder; use [`reveal`](Self::reveal) from a click or pick. No polling, key or
/// reference to the region is required. Plain decorations need not take this property.
#[derive(Clone, Copy, PartialEq)]
pub struct PinnedScroll {
    facts: Memo<ScrollFacts>,
    requests: Signal<Vec<RevealEdge>>,
}

impl PinnedScroll {
    /// Counts and nearest tones, initially empty. A tracked read follows changes in place.
    pub fn facts(self) -> ScrollFacts {
        self.facts.get()
    }

    /// Request the nearest row on this side of *this region*, using its normal pick behaviour.
    /// The region consumes requests in order, before its next input or frame.
    pub fn reveal(self, edge: RevealEdge) {
        self.requests.update(|requests| requests.push(edge));
    }
}

#[derive(Clone, PartialEq)]
struct Row {
    flash: FlashHandle,
    path: Vec<usize>,
    id: u64,
    bounds: ReadSignal<Option<Rectangle>>,
    ancestors: Vec<ReadSignal<Option<Rectangle>>>,
}

#[derive(Default)]
struct Edge<'a> {
    count: usize,
    nearest: Option<Target<'a>>,
}

struct Target<'a> {
    row: &'a Row,
    order: f64,
    tone: Tone,
}

impl<'a> Edge<'a> {
    fn add(&mut self, row: &'a Row, order: f64, tone: Tone) {
        self.count += 1;
        if self
            .nearest
            .as_ref()
            .is_none_or(|before| order < before.order)
        {
            self.nearest = Some(Target { row, order, tone });
        }
    }
}

#[derive(Default)]
struct Sides<'a> {
    above: Edge<'a>,
    below: Edge<'a>,
}

impl Sides<'_> {
    fn facts(&self) -> ScrollFacts {
        ScrollFacts {
            attention_above: self.above.count,
            attention_below: self.below.count,
            tone_above: self.above.nearest.as_ref().map(|t| t.tone),
            tone_below: self.below.nearest.as_ref().map(|t| t.tone),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Attention {
    rows: Signal<Vec<Row>>,
    pub(super) pin: PinnedScroll,
}

impl Attention {
    pub(super) fn install(region: &mut ScrollRegion) -> Self {
        let viewport = observed_box::observe(region);
        let (rows, requests) = region
            .base
            .scoped(|| (signal(Vec::new()), signal(Vec::new())));
        let expiry = region.base.timer(move || rows.with(|rows| deadlines(rows)));
        let facts = region.base.scoped(|| {
            create_memo(move |_| {
                expiry.get();
                viewport
                    .get()
                    .map_or_else(ScrollFacts::default, |viewport| {
                        rows.with(|rows| classify(rows, viewport).facts())
                    })
            })
        });
        region.base.on_change(
            move || requests.with(Vec::len),
            move |region: &mut ScrollRegion, count| {
                if count != 0 {
                    for edge in requests
                        .try_update(std::mem::take)
                        .expect("live region owns its requests")
                    {
                        region.reveal_attention(edge);
                    }
                }
            },
        );
        Self {
            rows,
            pin: PinnedScroll { facts, requests },
        }
    }

    /// The index holds only flash-bearing nodes and live boxes. A pulse, scroll or deadline
    /// changes its projection; none of them rediscovers the tree.
    pub(super) fn reindex(self, region: &mut ScrollRegion) {
        #[cfg(test)]
        INDEX_BUILDS.update(|n| n + 1);
        fn visit(node: &mut dyn Component, path: &mut Vec<usize>, rows: &mut Vec<Row>) {
            if let Some(flash) = node.base().flash {
                rows.push(Row {
                    flash,
                    path: path.clone(),
                    id: node.base().focus_id(),
                    bounds: observed_box::observe(node),
                    ancestors: Vec::new(),
                });
            }
            let first_child = rows.len();
            let scrollport = node.as_any_mut().is::<ScrollRegion>();
            for (index, child) in node.base_mut().children.iter_mut().enumerate() {
                if scrollport && !is_content(child.as_ref()) {
                    continue;
                }
                path.push(index);
                visit(child.as_mut(), path, rows);
                path.pop();
            }
            if first_child < rows.len() {
                let parent = observed_box::observe(node);
                for row in &mut rows[first_child..] {
                    row.ancestors.push(parent);
                }
            }
        }
        let mut rows = Vec::new();
        for (index, child) in region.base.children.iter_mut().enumerate() {
            if is_content(child.as_ref()) {
                visit(child.as_mut(), &mut vec![index], &mut rows);
            }
        }
        self.rows.set(rows);
    }
}

fn classify(rows: &[Row], viewport: Rectangle) -> Sides<'_> {
    #[cfg(test)]
    CLASSIFICATIONS.update(|n| n + 1);
    let mut sides = Sides::default();
    let now = crate::clock::now();
    let mut covered: Option<&[usize]> = None;
    for row in rows {
        if covered.is_some_and(|path| row.path.starts_with(path)) {
            continue;
        }

        let Some((tone, until)) = row.flash.repeating() else {
            continue;
        };
        if until.is_some_and(|until| now >= until) {
            continue;
        }
        let Some(rect) = row.bounds.try_get().flatten() else {
            continue;
        };
        if row
            .ancestors
            .iter()
            .any(|parent| parent.try_get().flatten().is_none())
        {
            continue;
        }
        // A flashing row represents its subtree; do not also count its flashing decorations.
        covered = Some(&row.path);
        if rect.loc.y + rect.size.h <= viewport.loc.y {
            sides.above.add(row, -rect.loc.y, tone);
        } else if rect.loc.y >= viewport.loc.y + viewport.size.h {
            sides.below.add(row, rect.loc.y, tone);
        }
    }
    sides
}

fn deadlines(rows: &[Row]) -> (Option<Instant>, Option<Duration>) {
    let now = crate::clock::now();
    let mut elapsed = None;
    let mut next = None;
    for at in rows.iter().filter_map(|row| row.flash.repeating()?.1) {
        if at <= now {
            elapsed = Some(elapsed.map_or(at, |old: Instant| old.max(at)));
        } else {
            next = Some(next.map_or(at, |old: Instant| old.min(at)));
        }
    }
    (elapsed, next.map(|at| at - now))
}

impl ScrollRegion {
    fn reveal_attention(&mut self, edge: RevealEdge) {
        let Some(attention) = self.attention else {
            return;
        };
        // A click can arrive exactly at expiry, before the next timer frame.
        let target = attention.rows.with_untracked(|rows| {
            let sides = classify(rows, self.base.bounds);
            let target = match edge {
                RevealEdge::Above => sides.above.nearest,
                RevealEdge::Below => sides.below.nearest,
            }?;
            Some((target.row.path.clone(), target.row.id))
        });
        if let Some((path, id)) = target
            && let Some(node) = crate::node_at(self, &path)
            && node.base().focus_id() == id
        {
            self.ensure_visible(node.base().bounds);
            crate::hint::fire_hint(self, &path);
        }
    }
}

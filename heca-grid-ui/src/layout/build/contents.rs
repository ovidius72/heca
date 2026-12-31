//! **A widget with no box of its own** — CSS `display: contents`. What it holds is laid out in its
//! parent, as if written there; its own size, edges and place are not used. Its rect is the area
//! its children cover, which is what its hint, tooltip and pointer use.
//!
//! A placed `View` is one too, always: it is its `render()`'s root, and the properties written
//! where it was placed are laid on that root ([`ViewPatch`]).

use super::{Component, FromParent, Laid, LayoutEngine};
use crate::style::{GridCell, Style, WidgetSize};

/// **The grid a parent places its boxes in** — owned, so it reaches the boxes of a child with no
/// box of its own, which are the grid's items as much as any child is.
#[derive(Clone, Debug, Default)]
pub(in crate::layout) struct GridPlacement {
    counts: (u16, u16),
    areas: std::rc::Rc<[String]>,
}

impl GridPlacement {
    pub(super) fn of(template: &crate::style::GridTemplate<'_>) -> Self {
        Self {
            counts: template.counts(),
            areas: template.areas.iter().cloned().collect(),
        }
    }

    /// **Where `c` sits in the grid** — a named area outright; otherwise whatever it said about its
    /// own column and row, with `ALL` spans given the real track counts. Settled here, against the
    /// grid that holds it: a child says `1 / -1` or `grid-area: title` about itself, as in CSS, and
    /// neither means anything until the template is known.
    pub(super) fn cell(&self, c: &dyn Component) -> Option<GridCell> {
        let base = c.base();
        let (columns, rows) = self.counts;
        base.grid_area
            .as_deref()
            .and_then(|name| crate::style::named_area(&self.areas, name))
            .or_else(|| {
                base.style
                    .layout
                    .grid_cell
                    .map(|cell| cell.resolved(columns, rows))
            })
    }
}

/// **What a `View` was given where it was placed** — the properties its author wrote there and its
/// grid area — laid on the element its `render()` returned, property by property: each one written
/// here replaces the root's, every other keeps the root's value (CSS inline style).
#[derive(Clone)]
pub(in crate::layout) struct ViewPatch {
    view: &'static str,
    style: Style,
    area: Option<String>,
}

impl ViewPatch {
    fn of(view: &dyn Component, name: &'static str) -> Self {
        // A `View`'s own style starts as the default and is only ever written by whoever placed it.
        Self {
            view: name,
            style: view.authored_style().written_against(&Style::default()),
            area: view.base().grid_area.clone(),
        }
    }

    /// **This `View`'s, placed as the root of the outer one** — what the outer one was given wins.
    fn under(mut self, outer: &Self) -> Self {
        outer.style.lay_written_on(&mut self.style);
        if outer.area.is_some() {
            self.area.clone_from(&outer.area);
        }
        self
    }

    /// Lay it on the `View`'s root, keeping beneath it what the root held itself — so a property
    /// no longer given is the root's own again with nothing rendered.
    pub(super) fn lay_on(&self, root: &mut dyn Component) {
        let mut under = root.base_mut().view_underlay.take().unwrap_or_default();
        under.lay_area(self.area.as_ref(), &mut root.base_mut().grid_area);
        self.style
            .lay_written_over(crate::style::authored_rewritten(root), &mut under);
        root.base_mut().view_underlay = Some(under);
    }
}

impl LayoutEngine {
    /// **Lay out what `c` holds in `c`'s parent**, `c` having no box of its own: the boxes its
    /// children put there are its own answer to its parent. `patch` is what a `View` laid on `c`,
    /// when `c` is its root.
    pub(super) fn build_contents(
        &mut self,
        c: &mut dyn Component,
        parent: FromParent,
        size: WidgetSize,
        patch: Option<&ViewPatch>,
        laid: &mut Vec<Laid>,
    ) -> Result<(), taffy::TaffyError> {
        apply_contents_visibility(c);
        let in_a_grid = parent.grid.is_some();
        let base = c.base();
        // What CSS inherits passes through it as through any element; its place does not.
        let from_here = FromParent {
            font: Some(base.font),
            font_weight: Some(base.font_weight),
            reveal_allowed: base.reveal_gate,
            layout_parent: base.layout_parent_for_children(parent.layout_parent),
            hidden: parent.hidden || base.hidden_in_layout(),
            ..parent
        };
        let given = c.base().view_name().map(|name| {
            let own = ViewPatch::of(&*c, name);
            match patch {
                Some(outer) => own.under(outer),
                None => own,
            }
        });
        for i in 0..c.base().children.len() {
            self.from_parent = from_here.clone();
            self.view_patch = given.clone();
            let child = &mut c.base_mut().children[i];
            self.build_subtree(child.as_mut(), size, laid)?;
        }
        self.view_patch = None;
        self.hold_its_place(c, patch, in_a_grid)
    }

    /// **A node that says `c` was laid out**, in no parent: what a widget with no box keeps, so it
    /// is placed, painted and mounted as every widget the pass reached is.
    fn hold_its_place(
        &mut self,
        c: &mut dyn Component,
        patch: Option<&ViewPatch>,
        in_a_grid: bool,
    ) -> Result<(), taffy::TaffyError> {
        let nothing = taffy::Style {
            display: taffy::Display::None,
            ..taffy::Style::DEFAULT
        };
        let held = self.reusable(c).filter(|&node| {
            self.tree
                .hoisted_children(node)
                .is_ok_and(|kept| kept.is_empty())
        });
        let node = match held {
            Some(node) => {
                c.base_mut().lifetime.children_changed |= self.refresh(node, nothing, None, &[])?;
                node
            }
            None => {
                self.updated += 1;
                c.base_mut().lifetime.children_changed = true;
                self.tree.new_leaf(nothing)?
            }
        };
        say_what_it_ignores(c, patch, in_a_grid);
        self.seen.insert(node);
        c.base().layout_tree.set(self.tree_id);
        c.base_mut().node = Some(node);
        Ok(())
    }

    /// **The window's box, holding `laid`** — for a root with no box of its own that holds more
    /// than one: a column as big as the window, its boxes in their `order`, sharing it by their
    /// `flex` parts.
    pub(super) fn window_box(
        &mut self,
        laid: &mut [Laid],
    ) -> Result<taffy::NodeId, taffy::TaffyError> {
        crate::order::sort_in_order(laid, |item| item.order);
        self.scale_flex_parts(laid)?;
        let style = taffy::Style {
            flex_direction: taffy::FlexDirection::Column,
            size: taffy::Size {
                width: taffy::Dimension::percent(1.0),
                height: taffy::Dimension::percent(1.0),
            },
            ..taffy::Style::DEFAULT
        };
        let children: Vec<_> = laid.iter().map(|item| item.node).collect();
        let node = match self.window_box.filter(|node| self.live.contains(node)) {
            Some(node) => {
                self.refresh(node, style, None, &children)?;
                node
            }
            None => {
                self.updated += 1;
                let node = self.tree.new_leaf(style)?;
                self.tree.set_children(node, &children)?;
                node
            }
        };
        self.window_box = Some(node);
        self.seen.insert(node);
        Ok(node)
    }
}

/// **Whether a widget with no box of its own is out of the layout** is decided before its
/// children's own turn in the pass: it is when everything it holds is.
fn apply_contents_visibility(c: &mut dyn Component) {
    if c.base().is_contents() {
        for child in &mut c.base_mut().children {
            child.base_mut().apply_hidden_value();
            if !child.base().is_hidden() {
                apply_contents_visibility(child.as_mut());
            }
        }
    }
}

/// **Said loudly when a widget with no box was given properties of a box** — they do nothing, as in
/// CSS, and the fix is one word. Its grid area too, when a grid holds it: only a box takes a cell.
/// Each is said once, when it is written: on its first layout, or on the layout after a write to
/// a widget already on screen.
fn say_what_it_ignores(c: &mut dyn Component, patch: Option<&ViewPatch>, in_a_grid: bool) {
    if c.base().view_name().is_some() {
        return;
    }
    let now = crate::style::Ignored {
        fields: c.base().style.written_box(),
        area: in_a_grid && c.base().grid_area.is_some(),
    };
    let before = std::mem::replace(&mut c.base_mut().said_ignored, now);
    let mut ignored: Vec<_> = now.fields.without(before.fields).names().collect();
    if now.area && !before.area {
        ignored.push("area");
    }
    if ignored.is_empty() {
        return;
    }
    let who = match (patch, &c.base().key) {
        (Some(patch), _) => format!("the root of `{}`", patch.view),
        (None, Some(key)) => format!("`{key}`"),
        (None, None) => "a widget".to_owned(),
    };
    crate::defect(format_args!(
        "{who} has no box of its own (`display: contents`), so `{}` written on it does nothing; \
         give it one with `.display(Display::Flex)`",
        ignored.join("`, `"),
    ));
}

/// **The area what `c` holds covers on screen** — for a widget with no box of its own, its rect:
/// the bounds of its children once they are placed, the hidden ones left out, and a child with no
/// box of its own counted by what it covers, nothing when it covers nothing. `None` when none is
/// laid out.
pub(in crate::layout) fn covered_box(c: &dyn Component) -> Option<crate::Rectangle> {
    c.base()
        .children
        .iter()
        .filter(|child| !child.base().hidden_in_layout())
        .filter_map(|child| {
            if child.base().is_contents() {
                covered_box(child.as_ref())
            } else {
                Some(child.base().bounds)
            }
        })
        .reduce(|a, b| a.union(b))
}

/// **How far the boxes `c` holds in the flow reach** from the top-left of the box they are laid
/// out in — through every child with no box of its own, to the boxes it holds there.
pub(in crate::layout) fn reach(
    c: &dyn Component,
    local_box: &impl Fn(taffy::NodeId) -> Option<crate::Rectangle>,
) -> crate::Size {
    c.base()
        .laid_out_boxes()
        .into_iter()
        .map(|(_, laid)| {
            laid.base()
                .node
                .and_then(local_box)
                .map(|b| crate::Size::new(b.loc.x + b.size.w, b.loc.y + b.size.h))
                .unwrap_or_default()
        })
        .fold(crate::Size::default(), |a, b| {
            crate::Size::new(a.w.max(b.w), a.h.max(b.h))
        })
}

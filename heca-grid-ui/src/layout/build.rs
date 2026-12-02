//! Turning a component tree into taffy nodes: the style each widget asks for, and the rules the
//! engine applies on its parents' behalf.

use super::{LayoutEngine, Measure};
use crate::component::Component;
use crate::style::WidgetSize;

impl LayoutEngine {
    /// Recursively create taffy nodes for `c` and its children.
    ///
    /// `inherited_size` is the size variant flowing down from the parent (see
    /// [`Layout::size_explicit`](crate::style::Layout::size_explicit)). The root starts at the
    /// default.
    pub(super) fn build(
        &mut self,
        c: &mut dyn Component,
        inherited_size: WidgetSize,
    ) -> Result<taffy::NodeId, taffy::TaffyError> {
        // Resolve the size variant *before* the font: a widget that didn't choose one adopts its
        // parent's, so a control's composed content (`Icon`/`Label`, at any depth) scales with the
        // control instead of staying at the default. Written back into the style so the widget's
        // own `remeasure` / `Base::size_scale` see the effective variant without extra plumbing.
        crate::builders::apply_size_variant_value(c);
        let size = {
            let s = &c.base().style.layout;
            if s.size_explicit {
                s.size
            } else {
                inherited_size
            }
        };
        c.base_mut().style.layout.size = size;
        c.base_mut().input_style = self.input_style;
        c.base_mut().dialog_style = self.dialog_style;

        // Resolve the inherited font (own `style.font_size` if set, else the base)
        // and let the widget re-measure from it before we read its taffy style.
        crate::builders::apply_font_scale_value(c);
        let resolved = {
            let s = &c.base().style;
            if s.visual.font_size > 0.0 {
                s.visual.font_size
            } else if let Some(text) = s.visual.text_size {
                // A text step is a share of the base UI font: the size variant does not shrink it.
                text.resolve_in(self.base_font, &crate::layout::laid_out().1)
            } else {
                // The size variant scales the inherited font too, so text adapts for
                // every widget without per-widget wiring (controls scale their own
                // padding in `remeasure`).
                self.base_font * s.visual.font_scale * size.font_scale()
            }
        };
        c.base_mut().font = resolved;
        // The tree's own base, unscaled by any size variant — what a widget floats *beside* itself
        // is a small panel belonging to the surface, not a part of the control.
        c.base_mut().root_font = self.base_font;
        // A step of the theme's rhythm becomes pixels in `Space::resolve`, against the font just
        // written above — the one place that conversion happens, reached from `taffy_style` below
        // and from any widget measuring its own padding. It used to be copied back into the px
        // fields here, which destroyed the authored step after the first pass: a font change then
        // had nothing left to re-resolve.
        // This pass measures it now, so a change it was asked to be measured for is answered here;
        // one asked for from `on_layout`, after this, still repeats the pass.
        c.base().clear_needs_layout();
        c.base_mut().start_watching();
        crate::builders::apply_bound(c.base_mut());
        c.base_mut().apply_hidden_value();
        crate::builders::apply_size_values(c);
        c.remeasure();
        let mut style = c.taffy_style();
        // **A wrapper lays its child out as the child's parent would.** A transparent wrapper
        // (`wrap_transparently`) is a box of its own to taffy, and as a flex row it put its one child
        // on the row's main axis: a child of automatic width hugged its content where, without the
        // wrapper, a column parent would have stretched it — a list item under a `Visibility` shrank
        // to its word. As one grid cell that fills the wrapper both ways (and may shrink to nothing,
        // like any flex item here), the child stretches on whichever axis its real parent stretches
        // the wrapper and keeps its natural size on the other. Here, once, so no wrapper and no
        // caller has to know.
        if c.base().transparent && style.display == taffy::Display::Flex {
            use taffy::style_helpers::{fr, length, minmax};
            style.display = taffy::Display::Grid;
            style.grid_auto_columns = vec![minmax(length(0.0_f32), fr(1.0_f32))];
            style.grid_auto_rows = vec![minmax(length(0.0_f32), fr(1.0_f32))];
        }
        // Replaced content is measured from the final constrained width, so max-width does
        // not leave the height computed from a wider, pre-clamp box in taffy 0.7.
        if c.intrinsic_size().is_some() {
            style.aspect_ratio = None;
        }
        // **A viewport's content does not give way — that is what a viewport is for.**
        //
        // Shrinking is the default (flexbox's), so an item too big for its line is squeezed to fit.
        // Inside a **clipping** container that is precisely wrong: a 600px column in a 100px scroll
        // region would be squashed to 100 and there would be nothing left to scroll. `clips_children`
        // is the framework's existing name for "my content may exceed me", and it is the one place
        // that knows it — asked here so any viewport widget, including one nobody has written yet,
        // gets the rule without declaring it.
        let content_may_overflow = c.clips_children();
        // A percentage needs something to be a percentage **of**. Against a parent that hugs its
        // content there is no basis, and capping there is meaningless — worse, it resolves to
        // nothing and takes the child with it, which is what emptied the showcase's command
        // palette: that widget positions its own rows in a pass with no definite width.
        let caps_children = !matches!(c.base().style.layout.width, crate::style::Length::Auto);
        // **A child's grid placement is settled here, against the parent that holds it.**
        //
        // A child says `1 / -1` or `grid-area: title` about itself, as in CSS — and neither means
        // anything until you know the template. Resolving it in the layout pass is what lets a
        // child be built before its parent, and lets a template change re-place children without
        // rebuilding any of them. A child of something that is not a grid is left alone.
        // **`flex: <n>` means "take n parts of the room this parent has to give", and the parent
        // decides how.**
        //
        // In a grid the track already sized the cell and the item stretches into it, so `flex` is
        // nothing — as in CSS. In anything else it is CSS `flex: <n> 1 0` — grow alone distributes
        // only free space, so a column of grown children collapses to its content instead of
        // dividing itself.
        //
        // **The minimum HEIGHT is left to the content, as CSS's `min-height: auto`**: a child never
        // gets less than its content, so text is never squeezed under the line below it (a name
        // grid with `.flex(1.0)` above a report line drew the report over the name). A child whose
        // content scrolls has a minimum of zero of its own (a scroll region says so), so docks still
        // divide a column by their parts however long their lists are; an author who wants a share
        // to shrink below its content says `min_height(0)`. The minimum width is different: every
        // child of a non-viewport container gets `min_width: 0` (the two rules in `style.rs`), so a
        // row of parts splits evenly and text truncates —
        // `flex_parts_split_a_row_whatever_each_child_holds` holds it.
        //
        // Resolved here, against the parent, because a caller cannot know which kind of parent will
        // end up holding them — and writing the flex spelling by hand put a *definite zero height*
        // in a grid cell, which drew a whole container as its title row and nothing else.
        let in_a_grid = c.grid_template().is_some();
        let child_count = c.base().children.len();
        // **Parts are a ratio between the children, not a fraction of the room.** CSS gives out only
        // that fraction of the free space when the grow factors add up to less than one, so a lone
        // dock left at share 0.6 (its neighbour folded) filled 60% of the sidebar and left the rest
        // empty. Parts that add up to less than one are scaled to add up to one, so what they share
        // is always all of it, in the proportions they said.
        let total_parts: f32 = c
            .base()
            .children
            .iter()
            .filter_map(|k| k.base().style.layout.flex)
            .filter(|parts| *parts > 0.0)
            .sum();
        let scale = if total_parts > 0.0 && total_parts < 1.0 {
            1.0 / total_parts
        } else {
            1.0
        };
        for i in 0..child_count {
            let s = &mut c.base_mut().children[i].base_mut().style.layout;
            let Some(parts) = s.flex else { continue };
            if in_a_grid {
                continue;
            }
            s.flex_grow = parts * scale;
            if parts > 0.0 {
                s.flex_basis = Some(crate::style::Length::Px(0.0));
                s.flex_shrink = s.flex_shrink.or(Some(1.0));
            }
        }

        let placement = c.grid_template().map(|t| {
            (
                t.counts(),
                c.base()
                    .children
                    .iter()
                    .map(|k| k.base().grid_area.as_ref().and_then(|n| t.area(n)))
                    .collect::<Vec<_>>(),
            )
        });
        let child_count = c.base().children.len();
        let mut child_nodes = Vec::with_capacity(child_count);
        for i in 0..child_count {
            {
                let named = placement.as_ref().and_then(|(_, areas)| areas[i]);
                let counts = placement.as_ref().map(|(counts, _)| *counts);
                let child = &mut c.base_mut().children[i];
                let s = &mut child.base_mut().style.layout;
                // A named area places the child outright; otherwise whatever it said about its own
                // column and row stands, with `ALL` spans given the real track counts.
                if let Some(cell) = named {
                    s.grid_cell = Some(cell);
                } else if let (Some(cell), Some((cols, rows))) = (s.grid_cell, counts) {
                    s.grid_cell = Some(cell.resolved(cols, rows));
                }
                if content_may_overflow {
                    s.flex_shrink = s.flex_shrink.or(Some(0.0));
                } else {
                    // **Giving way is not optional when the row has run out of room.**
                    //
                    // Shrinking is already the default, but flexbox hands every item a floor it
                    // never asked for — `min-width: auto`, its own content width — so a row whose
                    // children *are* willing to shrink still cannot fit them, and lays the overflow
                    // out past its own edge instead. That is one defect wearing four faces: a
                    // disclosure caret, a drag handle, a severity icon and a leading slot, each
                    // placed at its full size before the text, each leaving the text a start
                    // position outside the box. `DockFrame` at 60px began its title AT the right
                    // edge; the whole title was outside the frame.
                    //
                    // The floor is what has to go, and it goes here rather than in the four
                    // widgets, because none of them is doing anything wrong: they compose a row and
                    // let the engine place it. A widget that must keep a size still says so —
                    // `min_width` set explicitly, or `flex_shrink(0.0)` — and this leaves it alone.
                    //
                    // Not inside a viewport: there, exceeding the box is the point, and the floor
                    // is what keeps a 600px column 600px wide in a 100px scroll region.
                    s.min_width = s.min_width.or(Some(crate::style::Length::Px(0.0)));
                    if caps_children {
                        // **Nothing is wider than what holds it** — CSS's `max-width: 100%`,
                        // applied where the invariant lives rather than inside each widget that
                        // happens to carry a design width. `Alert` is 360px, `Toast` 320, `Input`
                        // 240: in a narrower panel they painted straight through its border and out
                        // the other side, at *every* window size, because an intrinsic width never
                        // consults the box it was given.
                        s.max_width = s.max_width.or(Some(crate::style::Length::Percent(1.0)));
                    }
                }
            }
            // Children inherit this node's effective variant unless they chose their own.
            let child = &mut c.base_mut().children[i];
            child_nodes.push(self.build(child.as_mut(), size)?);
        }
        // **`order` moves where a child is laid out, not where it is in the tree** (CSS). Only the
        // list handed to the engine is sorted — stable, so ties and children that said nothing keep
        // the order they were added in. Paint, Tab and the picker keep walking the tree as it is.
        if c.base()
            .children
            .iter()
            .any(|k| k.base().style.layout.order.is_some())
        {
            let keys: Vec<crate::order::Order> = c
                .base()
                .children
                .iter()
                .map(|k| k.base().style.layout.order.unwrap_or_default())
                .collect();
            let mut by_order: Vec<(crate::order::Order, taffy::NodeId)> =
                keys.into_iter().zip(child_nodes.iter().copied()).collect();
            by_order.sort_by_key(|(order, _)| *order);
            child_nodes = by_order.into_iter().map(|(_, n)| n).collect();
        }
        // **A wrapper is as big as what it wraps, measured now.** Its child has just measured
        // itself with the font it really has — its size variant is only resolved in this pass —
        // so the wrapper takes that size here. Copied when the wrapper was built, it kept the
        // child's first, default-font measure: a caption label under a `Visibility` stood in a
        // box a whole normal line tall, and the line under it moved down by the difference.
        if c.base().transparent {
            for child in c.base().children.iter() {
                style.size = child.taffy_style().size;
            }
        }
        // A leaf that measures itself from the width it is offered gets taffy's node context; a
        // widget with children is laid out by its children and never measures its own text.
        let context = if child_nodes.is_empty() {
            c.measure_text().map(super::Measure::Text).or_else(|| {
                c.intrinsic_size().map(|size| super::Measure::Intrinsic {
                    size,
                    ratio: c
                        .base()
                        .style
                        .layout
                        .aspect_ratio
                        .filter(|r| r.is_finite() && *r > 0.0)
                        .unwrap_or((size.w / size.h) as f32),
                })
            })
        } else {
            None
        };
        let node = match self.reusable(c) {
            Some(node) => {
                self.refresh(node, style, context, &child_nodes);
                node
            }
            None => {
                self.updated += 1;
                match context {
                    Some(ctx) => self.tree.new_leaf_with_context(style, ctx)?,
                    None => {
                        // Children go in through `set_children`, as for an existing node: it takes
                        // each one out of the parent it had, where `new_with_children` leaves
                        // that parent listing a child it no longer has.
                        let node = self.tree.new_leaf(style)?;
                        self.tree.set_children(node, &child_nodes)?;
                        node
                    }
                }
            }
        };
        self.seen.insert(node);
        c.base().layout_tree.set(self.tree_id);
        c.base_mut().node = Some(node);
        Ok(node)
    }

    /// The node this component already has **in this tree**, if it still exists — a component that
    /// was laid out here before, and not one that came from another tree or was dropped from this.
    fn reusable(&self, c: &dyn Component) -> Option<taffy::NodeId> {
        let node = c.base().node?;
        (c.base().layout_tree.get() == self.tree_id && self.live.contains(&node)).then_some(node)
    }

    /// **Tell a node what changed, and only that.** Each setter dirties the path from this node to
    /// the root; a node whose style, measure and children are what it already holds is left clean,
    /// which is what lets taffy's own cache answer for it.
    fn refresh(
        &mut self,
        node: taffy::NodeId,
        style: taffy::Style,
        context: Option<Measure>,
        children: &[taffy::NodeId],
    ) {
        if self.tree.style(node).ok() != Some(&style) {
            let _ = self.tree.set_style(node, style);
            self.updated += 1;
        }
        if self.tree.get_node_context(node) != context.as_ref() {
            let _ = self.tree.set_node_context(node, context);
            self.updated += 1;
        }
        if self.tree.children(node).ok().as_deref() != Some(children) {
            let _ = self.tree.set_children(node, children);
            self.updated += 1;
        }
    }
}

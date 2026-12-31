//! Turning a component tree into taffy nodes: the style each widget asks for, and the rules the
//! engine applies on its parents' behalf.

use super::{LayoutEngine, Measure};
use crate::component::Component;
use crate::style::WidgetSize;
use heca_reactive::SignalUpdate as _;

mod contents;
mod parts;

use contents::GridPlacement;
pub(in crate::layout) use contents::ViewPatch;
pub(super) use contents::{covered_box, reach};
use parts::ParentSizing;

/// **A box a widget puts in its parent's layout** — its own, or, for a widget with no box of its
/// own, one of what it holds — with what the parent needs to lay it out among its siblings.
pub(super) struct Laid {
    node: taffy::NodeId,
    sizing: ParentSizing,
    order: Option<crate::order::Order>,
}

impl LayoutEngine {
    /// Recursively create taffy nodes for `c` and its children; the node the tree is laid out from.
    ///
    /// `inherited_size` is the size variant flowing down from the parent (see
    /// [`Layout::size_explicit`](crate::style::Layout::size_explicit)). The root starts at the
    /// default.
    pub(super) fn build(
        &mut self,
        c: &mut dyn Component,
        inherited_size: WidgetSize,
    ) -> Result<taffy::NodeId, taffy::TaffyError> {
        let mut laid = Vec::with_capacity(1);
        self.build_subtree(c, inherited_size, &mut laid)?;
        match laid[..] {
            [Laid { node, .. }] => Ok(node),
            // A root with no box of its own holding several: they need a box to be laid out in,
            // the window's.
            _ => self.window_box(&laid),
        }
    }

    /// **Build `c`'s subtree and add the boxes it lays out in its parent to `laid`** — its own, or,
    /// with no box of its own, those of what it holds.
    pub(super) fn build_subtree(
        &mut self,
        c: &mut dyn Component,
        inherited_size: WidgetSize,
        laid: &mut Vec<Laid>,
    ) -> Result<(), taffy::TaffyError> {
        let before = self.updated;
        let mut subtree_changed = c.base().needs_layout();
        // **A `View` is its root**: the properties written where it was placed are laid on the
        // element its `render()` returned, before anything here reads them.
        // A `View` placed as that root passes it on to its own root instead, under its own.
        let patch = self.view_patch.take();
        let lay_patch = |c: &mut dyn Component| {
            if let Some(patch) = &patch
                && c.base().view_name().is_none()
            {
                patch.lay_on(c);
            }
        };
        lay_patch(c);
        // Resolve the size variant *before* the font: a widget that didn't choose one adopts its
        // parent's, so a control's composed content (`Icon`/`Label`, at any depth) scales with the
        // control instead of staying at the default. Written back into the style so the widget's
        // own `remeasure` / `Base::sized` see the effective variant without extra plumbing.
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

        // **The font, as CSS inherits it**: the widget's own font size when it sets one; else the
        // font of the size variant it chose itself (its own declaration); else its parent's — so a
        // label inside a badge, a button or a caption row takes their font with nobody copying it.
        // The root, with no parent, takes its variant's. Then the widget re-measures from it before
        // its taffy style is read.
        let resolved = {
            let s = &c.base().style;
            if s.visual.font_size > 0.0 {
                s.visual.font_size
            } else if let Some(text) = s.visual.text_size {
                // A text step is a share of the base UI font: the size variant does not shrink it.
                text.resolve_in(crate::layout::base_font(), &crate::layout::laid_out().1)
            } else {
                match self.from_parent.font {
                    Some(parent) if !s.layout.size_explicit => parent,
                    // The size variant picks the control's text step, so text adapts for every
                    // widget without per-widget wiring (controls pick their own padding step).
                    _ => size.font(&crate::layout::laid_out().1),
                }
            }
        };
        c.base_mut().font = resolved;
        // **The weight, as CSS inherits it**: its own when it declares one, else its parent's.
        let weight = c
            .base()
            .weight_value
            .as_ref()
            .map(crate::builders::LiveValue::now_untracked)
            .or(self.from_parent.font_weight)
            .unwrap_or_default();
        c.base_mut().font_weight = weight;
        // **The reveal gate, inherited**: a widget's own `reveal_when`, else its parent's — so a
        // grid that says it once covers every card inside it.
        let gate = c.base().reveal_allowed.or(self.from_parent.reveal_allowed);
        c.base_mut().reveal_gate = gate;
        // The tree's own base, unscaled by any size variant — what a widget floats *beside* itself
        // is a small panel belonging to the surface, not a part of the control.
        c.base_mut().root_font = crate::layout::base_font();
        // A step of the theme's rhythm becomes pixels in `Space::resolve`, against the font just
        // written above — the one place that conversion happens, reached from `taffy_style` below
        // and from any widget measuring its own padding. It used to be copied back into the px
        // fields here, which destroyed the authored step after the first pass: a font change then
        // had nothing left to re-resolve. This pass measures it now, so a change it was asked to be
        // measured for is answered here; one asked for from `on_layout`, after this, still repeats
        // the pass.
        let fills_height = self.from_parent.fills_height(c);
        c.base_mut().parent_fills_height = fills_height;
        if let Some(parent) = c.base().layout_parent {
            parent.set(self.from_parent.layout_parent);
        }
        if let Some(fill) = c.base().height_fill {
            fill.set(fills_height);
        }
        c.base().clear_needs_layout();
        if let Some(theme) = &c.base().motion_theme {
            theme.replace(crate::layout::metrics());
        }
        c.base_mut().start_watching();
        crate::builders::apply_bound(c.base_mut());
        c.base_mut().apply_hidden_value();
        crate::builders::apply_size_values(c);
        // The root's own followed values were written again just now; where the `View` said the
        // same property, the `View`'s wins.
        lay_patch(c);
        crate::component::run_before_measure(c);
        let parent = std::mem::take(&mut self.from_parent);
        c.remeasure();
        if c.base().is_contents() {
            self.build_contents(c, parent, size, patch.as_ref(), laid)?;
            c.base_mut().subtree_layout_changed = subtree_changed || self.updated != before;
            return Ok(());
        }
        let mut style = c.taffy_style();
        lay_out_as_it_displays(c, &mut style);
        lay_out_inside_its_border(c, &mut style);
        if parent.hidden || c.base().hidden_in_layout() {
            style.display = taffy::Display::None;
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
        // region would be squashed to 100 and there would be nothing left to scroll. A scroll
        // container (`Overflow::Hidden` or `Scroll`) is the style's name for "my content may exceed
        // me" — asked here so any viewport widget, including one nobody has written yet, gets the
        // rule by declaring it. A widget that only cuts (`Overflow::Clip`) lets its children shrink
        // as usual. Out of the layout, itself or by what holds it: nothing under it is laid out
        // this pass.
        let unlaid = parent.unlaid || style.display == taffy::Display::None;
        let content_may_overflow = c.base().style.layout.keeps_content_size();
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
        // content scrolls has a minimum of zero of its own (a scroll region says so), so docks
        // still divide a column by their parts however long their lists are; an author who wants a
        // share to shrink below its content says `min_height(0)`. The minimum width is different:
        // every child of a non-viewport container gets `min_width: 0` (the two rules in
        // `style.rs`), so a row of parts splits evenly and text truncates —
        // `flex_parts_split_a_row_whatever_each_child_holds` holds it.
        //
        // Resolved here, against the parent, because a caller cannot know which kind of parent will
        // end up holding them — and writing the flex spelling by hand put a *definite zero height*
        // in a grid cell, which drew a whole container as its title row and nothing else.
        let in_a_grid = lays_out_as_a_grid(c);
        // **Parts are a ratio between the children, not a fraction of the room.** CSS gives out
        // only that fraction of the free space when the grow factors add up to less than one, so a
        // lone dock left at share 0.6 (its neighbour folded) filled 60% of the sidebar and left the
        // rest empty. Parts that add up to less than one are scaled to add up to one, so what they
        // share is always all of it, in the proportions they said.
        // A child's part is known only after its tree has been built.
        let mut parts = Vec::new();
        let mut total_parts = 0.0;

        let grid = in_a_grid.then(|| {
            c.grid_template()
                .map(|template| GridPlacement::of(&template))
                .unwrap_or_default()
        });
        let child_count = c.base().children.len();
        let from_here = FromParent {
            axis: c.base().style.layout.direction,
            flex_child: !in_a_grid,
            in_viewport: content_may_overflow,
            caps: caps_children,
            grid,
            unlaid,
            // What its children inherit when they declare no font.
            font: Some(c.base().font),
            font_weight: Some(c.base().font_weight),
            reveal_allowed: c.base().reveal_gate,
            fill_height_area: c.base().fill_height_area,
            hidden: false,
            layout_parent: c.base().layout_parent_for_children(parent.layout_parent),
        };
        let mut held = Vec::with_capacity(child_count);
        for i in 0..child_count {
            // Children inherit this node's effective variant unless they chose their own.
            let child = &mut c.base_mut().children[i];
            self.from_parent = from_here.clone();
            let first = held.len();
            self.build_subtree(child.as_mut(), size, &mut held)?;
            if !in_a_grid {
                for item in &held[first..] {
                    if let Some(part) = item.sizing.part {
                        total_parts += part.max(0.0);
                        parts.push((item.node, part));
                    }
                }
            }
            subtree_changed |= child.base().subtree_layout_changed;
        }
        self.scale_flex_parts(parts, total_parts)?;
        let mut sizing = ParentSizing::resolve(c);
        lay_out_as_its_parent_says(c, &parent, &sizing, &mut style);
        // **`order` moves where a box is laid out, not where it is in the tree** (CSS). Only the
        // list handed to the engine is sorted. Paint, Tab and the picker keep walking the tree as
        // it is.
        if held.iter().any(|item| item.order.is_some()) {
            crate::order::sort_in_order(&mut held, |item| item.order);
        }
        let child_nodes: Vec<_> = held.iter().map(|item| item.node).collect();
        if c.base()
            .constrain_rows(&mut style, parent.flex_child && !parent.axis.is_row())
        {
            sizing.part = None;
        }
        // **Never narrower than tall.** The box's height is its tallest child's definite height
        // plus its own vertical padding and border, known here; that is its least width.
        if c.base().style.layout.min_width_to_height {
            let tallest = child_nodes
                .iter()
                .filter_map(|&node| self.tree.style(node).ok())
                .filter_map(|child| length_px(child.size.height.into_raw()))
                .fold(0.0_f32, f32::max);
            let edge = |side: taffy::LengthPercentage| length_px(side.into_raw()).unwrap_or(0.0);
            let tall = tallest
                + edge(style.padding.top)
                + edge(style.padding.bottom)
                + edge(style.border.top)
                + edge(style.border.bottom);
            let least = length_px(style.min_size.width.into_raw()).unwrap_or(0.0);
            style.min_size.width = taffy::LengthPercentageAuto::length(least.max(tall));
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
        // **A node the engine will not lay out as a container keeps no list from an earlier
        // layout.** The engine records, on each containing block, the positioned boxes it holds,
        // and refreshes that list only when it lays the block out again as a container — never
        // under `display: none`, and never once the block has no children left (it is a leaf
        // then). Yet its rounding walk still visits that block and its list, so a positioned box
        // removed while its block was hidden, or removed as the block's last child, was read from
        // a slot that is gone, and the window stopped. Such a node is given a fresh one, whose list
        // is empty; the old one goes with the nodes nobody holds.
        let laid_out_as_a_container = !unlaid && !child_nodes.is_empty();
        let stale = |node: taffy::NodeId| {
            !laid_out_as_a_container
                && self
                    .tree
                    .hoisted_children(node)
                    .is_ok_and(|kept| !kept.is_empty())
        };
        let node = match self.reusable(c).filter(|&node| !stale(node)) {
            Some(node) => {
                // The parent writes the final grow after seeing all its children. Keep its last
                // grow until then so a settled tree is not dirtied by an intermediate value.
                if parent.flex_child && sizing.part.is_some() {
                    style.flex_grow = self.tree.style(node)?.flex_grow;
                }
                c.base_mut().lifetime.children_changed |=
                    self.refresh(node, style, context, &child_nodes)?;
                node
            }
            None => {
                self.updated += 1;
                c.base_mut().lifetime.children_changed = true;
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
        c.base_mut().subtree_layout_changed = subtree_changed || self.updated != before;
        c.base().layout_tree.set(self.tree_id);
        c.base_mut().node = Some(node);
        laid.push(Laid {
            node,
            sizing,
            order: c.base().style.layout.order,
        });
        Ok(())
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
    ) -> Result<bool, taffy::TaffyError> {
        if self.tree.style(node).ok() != Some(&style) {
            let _ = self.tree.set_style(node, style);
            self.updated += 1;
        }
        if self.tree.get_node_context(node) != context.as_ref() {
            let _ = self.tree.set_node_context(node, context);
            self.updated += 1;
        }
        if self.tree.children(node).ok().as_deref() != Some(children) {
            self.tree.set_children(node, children)?;
            self.updated += 1;
            return Ok(true);
        }
        Ok(false)
    }
}

/// **What a child is laid out with that only its parent knows** — handed from the parent's build
/// to the child's, and applied to the taffy style the child is laid out with
/// ([`lay_out_as_its_parent_says`]). Never written into the child's own style: what its author
/// wrote stays as it was written, and the next pass reads it fresh.
#[derive(Clone, Debug, Default)]
pub(super) struct FromParent {
    /// The parent's main axis.
    pub(super) axis: crate::style::Direction,
    /// `flex` parts apply outside grids and never at the root.
    pub(super) flex_child: bool,
    /// Whether the parent is a viewport, whose content may exceed it.
    pub(super) in_viewport: bool,
    /// Whether the parent has a definite width for a percentage to be a share of.
    pub(super) caps: bool,
    /// The parent's grid, which places each of its boxes — `None` when it is not a grid.
    pub(super) grid: Option<GridPlacement>,
    /// Whether the parent, or anything above it, is out of the layout (`display: none`): the
    /// engine lays out nothing under it this pass.
    pub(super) unlaid: bool,
    /// The parent's resolved font — what a child that declares no font of its own takes (CSS
    /// `font-size` inheritance). `None` at the root.
    pub(super) font: Option<f32>,
    /// The parent's resolved text weight — what a child that declares none takes (CSS
    /// `font-weight` inheritance). `None` at the root.
    pub(super) font_weight: Option<crate::style::FontWeight>,
    /// What lets the parent's subtree ask to be kept in view — its own
    /// [`reveal_when`](crate::builders::FocusExt::reveal_when), else the one it inherited. `None`
    /// at the root.
    pub(super) reveal_allowed: Option<heca_reactive::Signal<bool>>,
    /// The parent's area whose box fills the parent's definite height
    /// ([`Base::fill_height_area`](crate::component::Base)).
    pub(super) fill_height_area: Option<&'static str>,
    /// Whether a widget with no box of its own that holds this child is out of the layout.
    pub(super) hidden: bool,
    pub(super) layout_parent: Option<u64>,
}

impl FromParent {
    /// Whether `c` is the parent's area that fills the parent's definite height.
    fn fills_height(&self, c: &dyn Component) -> bool {
        self.fill_height_area
            .is_some_and(|area| c.base().grid_area.as_deref() == Some(area))
    }
}

/// **Lay `c` out as its parent says**, on the taffy style it is laid out with — see [`FromParent`].
///
/// - **Its grid cell**, resolved against the parent's template: a child says `1 / -1` or
///   `grid-area: title` about itself, as in CSS, and neither means anything until the template is
///   known.
/// - **Its `flex` parts** — CSS `flex: <n> 1 0` — scaled as the parent scales them. A child whose
///   content scrolls keeps its part whatever it holds: its minimum along the line is zero, so docks
///   divide a column by their parts however long their lists are. Anything else keeps its content
///   as its minimum (CSS `min-height: auto`), so text is never squeezed under the line below it.
/// - **Inside a viewport its content does not give way** — that is what a viewport is for: a
///   600px column in a 100px scroll region keeps its 600px to scroll.
/// - **Elsewhere, giving way is not optional when the row has run out of room**: flexbox hands
///   every item a floor it never asked for — `min-width: auto`, its own content width — so a row
///   whose children are willing to shrink still could not fit them (a disclosure caret, a drag
///   handle, a severity icon and a leading slot each pushed the text out of the box). The floor
///   goes here, once; a widget that must keep a size says so with its own `min_width` or
///   `flex_shrink(0.0)`, and this leaves it alone.
/// - **Nothing is wider than what holds it** — CSS's `max-width: 100%`, where the parent has a
///   width to be a share of: a widget with a design width of its own (an alert, a toast, a field),
///   in a narrower panel, painted straight through the panel's border.
///
/// Each one applies only where nothing was said — neither the author in the style nor the widget in
/// its own `taffy_style`.
fn lay_out_as_its_parent_says(
    c: &dyn Component,
    parent: &FromParent,
    sizing: &ParentSizing,
    style: &mut taffy::Style,
) {
    use taffy::{Dimension, LengthPercentageAuto};
    let own = &c.base().style.layout;
    if parent.fills_height(c) {
        style.size.height = Dimension::percent(1.0);
    }
    if let Some(cell) = parent.grid.as_ref().and_then(|grid| grid.cell(c)) {
        style.grid_column = crate::style::grid_line(Some((cell.col, cell.col_span)));
        style.grid_row = crate::style::grid_line(Some((cell.row, cell.row_span)));
    }
    let parts = parent.flex_child.then_some(sizing.part).flatten();
    if let Some(parts) = parts {
        style.flex_grow = parts;
        if parts > 0.0 {
            // **Zero of the parent, not zero pixels** — CSS `flex: 1` is `1 1 0%`. A percentage of
            // a parent whose size along the line is given (a set size, a share, a cell) is zero, so
            // the parts divide the whole; of a parent that is as big as its content it resolves to
            // nothing, and the engine starts the part from its content instead (Flexbox §9.2). A
            // zero in pixels collapsed a part in a parent that hugs its content: there was no room
            // to divide, so it got none.
            style.flex_basis = Dimension::percent(0.0);
        }
    }
    // **A flex item that is a scroll container is held by its parent, not opened by its content**
    // — CSS gives a scroll container (`overflow: hidden | scroll`, never `clip`) no automatic
    // minimum, growing or not. One whose content scrolls further in counts too: a window grid
    // that grew with nothing but `grow` took its whole sidebar's height and pushed the bottom bar
    // out of the window.
    if parent.flex_child && content_scrolls(c) {
        let min = if parent.axis.is_row() {
            &mut style.min_size.width
        } else {
            &mut style.min_size.height
        };
        if min.is_auto() {
            *min = LengthPercentageAuto::length(0.0);
        }
    }
    let is_a_part = parts.is_some_and(|parts| parts > 0.0);
    // **A placed child is out of the flow** (CSS `position: absolute`): it takes part in no
    // shrinking and no cap of its parent's, so the rect it names is the size it gets, whatever its
    // parent's overflow.
    if crate::component::is_positioned(c) {
        return;
    }
    if parent.in_viewport {
        if sizing.shrink.is_none() && !is_a_part {
            style.flex_shrink = 0.0;
        }
        return;
    }
    if own.min_width.is_none() && style.min_size.width.is_auto() {
        style.min_size.width = LengthPercentageAuto::length(0.0);
    }
    if parent.caps && style.max_size.width.is_auto() {
        style.max_size.width = LengthPercentageAuto::percent(1.0);
    }
}

/// **What a widget holds is laid out inside its border** — CSS `border` with `box-sizing:
/// border-box`: the border its outline declares ([`Base::border_width`]) is drawn inside its box
/// and takes layout space, so the content box is smaller by it on every side and the box keeps the
/// size it was given. One rule here, so no widget insets its own content. A focus ring or a
/// selection edge is an outline: drawn outside the box, it takes no space.
///
/// [`Base::border_width`]: crate::component::Base::border_width
fn lay_out_inside_its_border(c: &dyn Component, style: &mut taffy::Style) {
    let width = c.base().border_width(&crate::layout::laid_out().1);
    if width > 0.0 {
        let side = taffy::LengthPercentage::length(width);
        style.border = taffy::Rect {
            left: side,
            right: side,
            top: side,
            bottom: side,
        };
    }
}

/// **Whether what `c` holds scrolls** — it, or something inside it, is a viewport whose content may
/// exceed it ([`Overflow::Scroll`](crate::Overflow::Scroll)).
fn content_scrolls(c: &dyn Component) -> bool {
    c.base().style.layout.keeps_content_size()
        || c.base()
            .children
            .iter()
            .any(|child| content_scrolls(child.as_ref()))
}

/// The pixels a taffy length holds, when it is pixels (not `auto`, a share or a percentage).
fn length_px(raw: taffy::CompactLength) -> Option<f32> {
    (raw.tag() == taffy::CompactLength::LENGTH_TAG).then(|| raw.value())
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

/// **Whether `c` lays out what it holds as a grid** — what its author said in `display`, else what
/// the widget is: a `Grid` unless told `Display::Flex`, any other box once told `Display::Grid`.
/// Its children's `flex` parts and grid places follow this, never the template alone.
fn lays_out_as_a_grid(c: &dyn Component) -> bool {
    use crate::style::Display;
    match c.base().style.layout.display {
        Some(Display::Grid) => true,
        Some(Display::Flex | Display::Contents) => false,
        None => c.grid_template().is_some(),
    }
}

/// **What its author said in `display`** — a box laid out as a flex or a grid container, whatever
/// the widget lays out as when nothing is said. `Contents` never reaches here: such a widget puts
/// what it holds in its parent ([`LayoutEngine::build_contents`]).
fn lay_out_as_it_displays(c: &dyn Component, style: &mut taffy::Style) {
    use crate::style::Display;
    match c.base().style.layout.display {
        Some(Display::Flex) => style.display = taffy::Display::Flex,
        Some(Display::Grid) => style.display = taffy::Display::Grid,
        Some(Display::Contents) | None => {}
    }
}

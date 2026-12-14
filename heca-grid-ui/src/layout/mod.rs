//! Layout engine: drives `taffy` over the component tree.
//!
//! Each layout pass:
//! 1. Walk the tree, giving each component a `taffy` node from its [`Style`]. **The nodes are kept
//!    with the tree** (on its root), so a component that already has one keeps it and its style is
//!    set only when it differs from what the node holds: taffy then dirties exactly the path from
//!    the widget that changed up to the root, and its own cache answers for everything else.
//! 2. `taffy.compute_layout` over the available space — a cache hit for an unchanged tree.
//! 3. Walk again, copying each node's computed rect into `Base.bounds`
//!    (accumulating parent origins, since taffy locations are parent-relative). This one runs every
//!    time: bounds are rewritten from the layout, so a host that shifts a subtree afterwards starts
//!    from the origin again and a scroll region can re-apply its offset.
//!
//! Nothing here is the host's to remember: `LayoutEngine::new().compute(root, size)` on a tree that
//! was laid out before reuses what that tree kept, and on a new tree starts fresh.
//!
//! [`Style`]: crate::style::Style

use crate::component::Component;
use crate::style::WidgetSize;
use heca_core::layout::{Point, Rectangle, Size};
use measure::measure_content;
use std::collections::HashSet;
use taffy::prelude::*;

thread_local! {
    /// The room the last layout was given — the window, for a host that lays out its window.
    static VIEWPORT: std::cell::Cell<Size> =
        const { std::cell::Cell::new(Size::new(f64::INFINITY, f64::INFINITY)) };
    /// The theme the last layout given one was laid out with — what a step of space and a theme
    /// value named by a builder resolve against. A layout given no theme (a widget laying out a
    /// small tree of its own) leaves it as it was.
    static THEME: std::cell::RefCell<std::rc::Rc<heca_theme::Theme>> =
        std::cell::RefCell::new(std::rc::Rc::new(heca_theme::Theme::default()));
}

/// **The UI font of the window laid out last** (`[font.size] ui`, with the app zoom) — the root
/// font its theme carries, what every text, space and size step is a share of.
pub(crate) fn base_font() -> f32 {
    THEME.with(|theme| theme.borrow().root_font())
}

/// **The theme's number of this name**, from the theme the window is laid out with —
/// [`Theme::number_named`](heca_theme::Theme::number_named). What
/// [`Length::theme`](crate::style::Length::theme)
/// resolves through.
pub fn theme_number(name: &str) -> Option<f32> {
    THEME.with(|theme| theme.borrow().number_named(name))
}

/// **The measures every widget is drawn with**, from the theme the window is laid out with — a
/// widget reads its own group (`(metrics().badge.glow_radius.resolve(self.base.font) *
/// metrics().badge.glow)`) instead of writing a number.
pub(crate) fn metrics() -> Metrics {
    THEME.with(|theme| Metrics(theme.borrow().clone()))
}

/// The theme's [`WidgetMetrics`](heca_theme::WidgetMetrics), held for as long as a widget reads it.
pub(crate) struct Metrics(std::rc::Rc<heca_theme::Theme>);

impl Metrics {
    /// The whole theme, for a value that is not one widget's own (the pointer's timings).
    pub(crate) fn theme(&self) -> &heca_theme::Theme {
        &self.0
    }

    /// **How long `timing` is, in seconds**, in this theme — the one place a widget's timing
    /// becomes a number.
    pub(crate) fn seconds(&self, timing: impl Into<heca_theme::Timing>) -> f32 {
        timing.into().duration(&self.0).as_secs_f32()
    }
}

impl std::ops::Deref for Metrics {
    type Target = heca_theme::WidgetMetrics;

    fn deref(&self) -> &Self::Target {
        &self.0.widgets
    }
}

/// **Tell every widget its place is final** — [`Component::on_placed`], parent before children,
/// once a layout has finished and every ancestor is done moving its children.
fn placed(widget: &mut dyn Component) {
    widget.on_placed();
    for child in widget.base_mut().children.iter_mut() {
        placed(child.as_mut());
    }
}

/// **The window's size, known at layout** — the room the host gave the last
/// [`LayoutEngine::compute`]. A widget that places something against the window (a panel hung from
/// its trigger, flipped above when there is no room below) reads it here while it lays out, so the
/// panel is right the first time it opens — not after a paint has told it how big the window is.
/// Infinite before the first layout.
pub fn viewport() -> Size {
    VIEWPORT.with(std::cell::Cell::get)
}

/// The room and theme of the window laid out last, and putting them back — what a
/// [`WindowContext`](crate::WindowContext) keeps for its window, so a widget acting between layouts
/// reads its own window's.
pub(crate) fn laid_out() -> (Size, std::rc::Rc<heca_theme::Theme>) {
    (
        VIEWPORT.with(std::cell::Cell::get),
        THEME.with(|theme| theme.borrow().clone()),
    )
}
pub(crate) fn set_laid_out(viewport: Size, theme: std::rc::Rc<heca_theme::Theme>) {
    VIEWPORT.with(|v| v.set(viewport));
    THEME.with(|t| *t.borrow_mut() = theme);
}

/// Text whose **height depends on the width the engine offers it** — a wrapping label.
///
/// A widget returns one from [`Component::measure_text`] and the engine attaches it to that node as
/// taffy's node context, so taffy can ask for the height *after* it has resolved the width. It
/// carries the text, its cell and its line **by value**: the measure runs while taffy owns the
/// tree, so it cannot reach back into the component, and a self-contained context is what makes
/// that a non-issue rather than a lifetime fight.
///
/// Every other widget measures itself in [`Component::remeasure`] and needs none of this — a fixed
/// size is not a function of the width it is given.
#[derive(Debug, Clone, PartialEq)]
pub struct TextMeasure {
    /// The text to wrap.
    pub text: String,
    /// Does the text reflow? A wrapping text answers with as many lines as the width needs; a
    /// cutting one is always **one** line and simply accepts whatever width it is given.
    pub wrap: bool,
    /// Preserve spaces and explicit newlines instead of wrapping prose.
    pub preserve_whitespace: bool,
    /// The most lines a wrapping text may take (`None` = as many as it needs). The same cap the
    /// paint applies, so the box is as tall as the lines that are drawn.
    pub max_lines: Option<usize>,
    /// The width of one character, in px: the font's monospace advance plus its letter spacing.
    /// The widget computes it once and both the measure and its own paint use it, so the text is
    /// cut and wrapped against the same cell it is drawn in.
    pub cell: f32,
    /// The height of one line, in px (the label's [`LineHeight`](crate::style::LineHeight) step).
    pub line: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Measure {
    Text(TextMeasure),
    Intrinsic {
        size: heca_core::layout::Size,
        ratio: f32,
    },
}

/// **What a tree remembers of its last layout**, kept on its root (`BaseFields::layout_cache`): the
/// taffy tree, which tree it is (so a component moved in from another one is not mistaken for a
/// node here), and which nodes are live (so one that left the tree can be dropped).
pub(crate) struct RetainedLayout {
    tree: TaffyTree<Measure>,
    id: u64,
    live: HashSet<taffy::NodeId>,
    /// How long published boxes have kept asking for another layout — see [`BoxFeedback`].
    feedback: BoxFeedback,
}

/// **Published boxes that never settle.** A follower of a box that changes the layout runs the
/// layout again, which publishes the boxes again; equal writes end that at once in the normal case.
/// One that keeps changing would wake a frame and lay the tree out for ever, so after
/// [`BOX_FEEDBACK_LIMIT`] layouts in a row that end still asked for by box writes, the widgets
/// asking are reported and the values that pass changed are **held**: nothing more is published
/// to them, so no follower runs and no frame is asked for, whatever the host does. Each hold is
/// reported as it begins, so a loop that is released and comes back is said again.
///
/// A held value is released only by a change that is not its own feedback — the layout giving it a
/// value the loop never wrote (its widget really changed, or something around it did)
/// — or by its widget leaving the tree. A tree at rest never releases it: a held loop always lets
/// the tree rest, so releasing it there would only start the loop again.
///
/// ⚠️ **The one case it cannot see.** A real change that lands the widget exactly on a value the
/// loop wrote looks like the loop itself, so that box stays as last published. Telling the two
/// apart would take publishing it again, which is the loop. It is the price of a safety net for a
/// defect already reported, never the normal path.
#[derive(Default)]
struct BoxFeedback {
    /// Layouts in a row that ended still asked for by box writes.
    forced: usize,
    /// The values held back, each with the values its loop wrote.
    held: Vec<Held>,
    /// Every value written since the tree was last at rest — the loop's values, once it is held.
    run: Vec<Published>,
}

/// A published value the guard holds back.
struct Held {
    /// The value it holds, as it was last written.
    target: Published,
    /// Every value the loop wrote to it: what the layout keeps offering while the loop is the only
    /// change, and so what is refused.
    refused: Vec<Published>,
    /// Whether this layout reached its widget; one it did not reach has left the tree.
    seen: bool,
}

/// How many layouts in a row may end still asked for by published boxes before the widgets
/// asking are reported and the values they loop on held.
const BOX_FEEDBACK_LIMIT: usize = 3;

thread_local! {
    /// Hands out the identity each retained tree is known by.
    static NEXT_TREE: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

impl RetainedLayout {
    fn fresh() -> Self {
        let id = NEXT_TREE.with(|n| {
            let id = n.get();
            n.set(id + 1);
            id
        });
        Self {
            tree: TaffyTree::new(),
            id,
            live: HashSet::new(),
            feedback: BoxFeedback::default(),
        }
    }
}

/// Computes layout for a component tree using `taffy`.
pub struct LayoutEngine {
    /// The tree being laid out: the root's retained one, moved in for the length of a
    /// [`compute`](Self::compute) and back out after.
    tree: TaffyTree<Measure>,
    /// Which retained tree `tree` is.
    tree_id: u64,
    /// The nodes that were live before this pass.
    live: HashSet<taffy::NodeId>,
    /// The nodes this pass found a component for.
    seen: HashSet<taffy::NodeId>,
    /// How many nodes this pass had to change (create, restyle, re-measure, re-parent). Zero means
    /// nothing in the tree changed since the last one.
    updated: usize,
    /// The boxes and sizes this pass found changed, written together once it is done.
    to_publish: Vec<Published>,
    /// The widgets the last pass's box writes made ask for another layout, by path.
    asked_by_boxes: Vec<Vec<usize>>,
    /// The values the last pass wrote — what the guard holds when it fires.
    last_published: Vec<Published>,
    /// The tree's guard on boxes that never settle, moved in for the passes of one compute.
    feedback: BoxFeedback,
    /// The UI font asked for with [`base_font`](Self::base_font), when it was — written into the
    /// theme this engine lays out with, its one home.
    base_font: Option<f32>,
    input_style: heca_theme::InputStyle,
    dialog_style: heca_theme::DialogStyle,
    /// The theme this engine lays out with, when it was given one — see [`theme`](Self::theme).
    theme: Option<std::rc::Rc<heca_theme::Theme>>,
    /// What the node being built is laid out with that only its parent knows, set by its parent
    /// just before building it (see `FromParent` in `build.rs`).
    from_parent: build::FromParent,
}

impl LayoutEngine {
    /// A fresh layout engine.
    pub fn new() -> Self {
        Self {
            tree: TaffyTree::new(),
            tree_id: 0,
            live: HashSet::new(),
            seen: HashSet::new(),
            updated: 0,
            to_publish: Vec::new(),
            asked_by_boxes: Vec::new(),
            last_published: Vec::new(),
            feedback: BoxFeedback::default(),
            from_parent: build::FromParent::default(),
            base_font: None,
            input_style: heca_theme::InputStyle::default(),
            dialog_style: heca_theme::DialogStyle::default(),
            theme: None,
        }
    }

    /// Use the same theme for layout metrics and painting. A reload reflows every field.
    pub fn theme(mut self, theme: &crate::Theme) -> Self {
        self.input_style = theme.colors.input;
        self.dialog_style = theme.colors.dialog;
        self.theme = Some(std::rc::Rc::new(theme.colors.clone()));
        self
    }

    /// **How many nodes the last pass changed** — zero when the tree was the same as the one laid
    /// out before, which is when taffy answers from its own cache.
    pub fn updated_nodes(&self) -> usize {
        self.updated
    }

    /// **Lay out at the UI font `base_font`** — the root font every text, space and size step is a
    /// share of, written into the theme this engine lays out with. An engine given a theme takes
    /// its font from it ([`Theme::with_font_size`](crate::Theme::with_font_size)); this is for an
    /// engine given none, laying out at a font of its own.
    pub fn base_font(mut self, base_font: f32) -> Self {
        self.base_font = Some(base_font);
        self
    }

    /// **The theme this pass lays out with, at its UI font** — the one given, or, when only a font
    /// was, the window's own at that font; `None` when neither was, and the pass keeps the theme
    /// that is in place.
    fn theme_at_its_font(&mut self) -> Option<std::rc::Rc<heca_theme::Theme>> {
        let theme = match (&self.theme, self.base_font) {
            (Some(theme), _) => theme.clone(),
            (None, Some(_)) => laid_out().1,
            (None, None) => return None,
        };
        let theme = match self.base_font {
            Some(font) if (theme.root_font() - font).abs() > f32::EPSILON => {
                std::rc::Rc::new((*theme).clone().with_root_font(font))
            }
            _ => theme,
        };
        // Kept, so a theme given once is not copied again at every pass.
        if self.theme.is_some() {
            self.theme = Some(theme.clone());
        }
        Some(theme)
    }

    /// Lay out `root` within `available` (logical pixels) and write the computed
    /// absolute bounds into every component's `Base.bounds`.
    pub fn compute(&mut self, root: &mut dyn Component, available: Size) {
        VIEWPORT.with(|viewport| viewport.set(available));
        // A pass given only a font lays out at it and leaves the window's theme as it found it.
        let mut restore = None;
        if let Some(theme) = self.theme_at_its_font() {
            let previous = THEME.with(|laid| std::mem::replace(&mut *laid.borrow_mut(), theme));
            if self.theme.is_none() {
                restore = Some(previous);
            }
        }
        let retained = root
            .base()
            .layout_cache
            .borrow_mut()
            .take()
            .unwrap_or_else(|| Box::new(RetainedLayout::fresh()));
        let RetainedLayout {
            tree,
            id,
            live,
            feedback,
        } = *retained;
        self.tree = tree;
        self.tree_id = id;
        self.live = live;
        self.feedback = feedback;
        let laid_out = self.settle(root, available);
        if laid_out {
            self.hold_back_box_feedback(root);
            placed(root);
        }
        let feedback = std::mem::take(&mut self.feedback);
        let kept = std::mem::replace(&mut self.tree, TaffyTree::new());
        let live = std::mem::take(&mut self.live);
        // A pass that failed leaves nothing worth keeping: the next one starts the tree afresh.
        *root.base().layout_cache.borrow_mut() = laid_out.then(|| {
            Box::new(RetainedLayout {
                tree: kept,
                id,
                live,
                feedback,
            })
        });
        if let Some(previous) = restore {
            THEME.with(|laid| *laid.borrow_mut() = previous);
        }
    }

    /// The passes of one [`compute`](Self::compute), run on the tree it moved in. `false` when a
    /// pass failed: taffy refused a node it had just been given. That cannot happen for nodes the
    /// engine itself made, so it is reported once and the components keep the bounds they had —
    /// the frame is drawn from the last good layout instead of panicking the window.
    fn settle(&mut self, root: &mut dyn Component, available: Size) -> bool {
        // **Settle before anyone paints.** A widget may only be able to decide its content once it
        // knows the room it got — a row of actions deciding how many fit, a panel deciding whether
        // it needs its scrollbar — and it says so from `on_layout`, which runs *after* the pass
        // that told it. Left to the host's own `take_needs_layout` check, that answer lands on the
        // NEXT frame, so the arrangement being replaced is painted once first. That is a visible
        // flash, and no caller can prevent it or is even in a position to know about it.
        //
        // So the pass repeats here until nothing asks again. The host's check still exists and is
        // still right: it catches a layout asked for by something *other* than a layout — a signal
        // firing, a widget revealed. This only closes the case where the layout is what prompted
        // it.
        //
        // ⚠️ **Bounded, because a widget may genuinely never settle.** `Display::Auto` is the known
        // case: taking the words off makes the row narrower, so it then fits, which is the
        // condition for putting them back. A cap turns that into a fixed cost per frame instead of
        // a hang, and leaves it looking exactly as it does today.
        for _ in 0..Self::SETTLE_PASSES {
            if let Err(err) = self.compute_once(root, available) {
                return Self::failed(err);
            }
            if !crate::component::take_needs_layout(root) {
                return true;
            }
        }
        // Out of passes: lay out once more so what is painted matches the last decision made,
        // rather than the arrangement that decision was about to replace.
        match self.compute_once(root, available) {
            Ok(()) => true,
            Err(err) => Self::failed(err),
        }
    }

    /// Report a failed pass, once per process. Layout runs every frame, so a persistent failure
    /// must not become a line per frame.
    fn failed(err: taffy::TaffyError) -> bool {
        static REPORTED: std::sync::Once = std::sync::Once::new();
        REPORTED.call_once(|| eprintln!("[layout] a pass failed and was skipped: {err}"));
        false
    }

    /// How many times a single [`compute`](Self::compute) will re-run for widgets that change what
    /// they hold in response to the room they were given.
    ///
    /// Two is enough for the shapes here — decide, then lay the decision out — and the third is
    /// headroom for one widget's decision changing another's. It is a cap, not a target: the common
    /// case settles on the first pass and never runs a second.
    const SETTLE_PASSES: usize = 3;

    fn compute_once(
        &mut self,
        root: &mut dyn Component,
        available: Size,
    ) -> Result<(), taffy::TaffyError> {
        self.seen.clear();
        self.updated = 0;
        // The root has no parent to inherit a size variant from — start at the default.
        let node = self.build(root, WidgetSize::default())?;
        // What was in the tree last time and is not now goes: nothing refers to it any more.
        for gone in self
            .live
            .difference(&self.seen)
            .copied()
            .collect::<Vec<_>>()
        {
            self.tree.remove(gone)?;
        }
        self.live = std::mem::take(&mut self.seen);
        self.every_child_is_live(root, node)?;
        // Publish the size the tree is being laid out against **before** anything is placed: a
        // widget that clamps a floating panel on screen does it in `on_layout`, and reading the
        // viewport one pass later (from `PaintCx`) is what made a context menu appear at the raw
        // anchor and jump on the next frame.
        Self::write_viewport_impl(root, available);
        let space = taffy::Size {
            width: AvailableSpace::Definite(available.w as f32),
            height: AvailableSpace::Definite(available.h as f32),
        };
        self.tree
            .compute_layout_with_measure(node, space, |input, node, ctx, style| {
                taffy::compute_leaf_layout(
                    input,
                    style,
                    |_, _| 0.0,
                    |known, available| measure_content(known, available, node, ctx, style),
                )
            })?;
        // The root's own margin is taffy's: it places the root at its margin inside the space it
        // was given, as it places every child, so a `.margin_left(x)` on a root moves it.
        self.assign(root, Point::new(0.0, 0.0));
        if self.to_publish.is_empty() {
            // Nothing to publish — the common case, a tree where no widget follows a box: no write,
            // so nobody asks because of one, and the tree is not walked to find out.
            self.last_published.clear();
            self.asked_by_boxes.clear();
        } else {
            // Who asks for a layout because of what this pass published: those not asking before.
            let asking_before = asking_paths(root);
            self.publish();
            self.asked_by_boxes = asking_paths(root)
                .into_iter()
                .filter(|path| !asking_before.contains(path))
                .collect();
        }
        // The first layout pass that sees a widget is the first moment it is both in a live tree
        // and has a place in it — which is what `mount` means. Anything earlier would fire from a
        // constructor, before the widget is anywhere.
        crate::pointer::fire_mounts(root);
        Ok(())
    }

    /// Stamp `viewport` on every node in the tree.
    fn write_viewport_impl(c: &mut dyn Component, viewport: Size) {
        c.base_mut().viewport = viewport;
        let n = c.base().children.len();
        for i in 0..n {
            let child = &mut c.base_mut().children[i];
            Self::write_viewport_impl(child.as_mut(), viewport);
        }
    }

    /// Recursively copy computed layout into `Base.bounds`, accumulating origin.
    fn assign(&mut self, c: &mut dyn Component, origin: Point) {
        use heca_reactive::SignalGet as _;
        // A component the build did not reach has no node: it keeps the bounds it had.
        let Some(node) = c.base().node else { return };
        let Ok(layout) = self.tree.layout(node) else {
            return;
        };
        // A box placed on the window (`position: fixed`) is at the window's corner, wherever its
        // parent is.
        let abs = if crate::component::is_fixed(c) {
            Point::new(0.0, 0.0)
        } else {
            Point::new(
                origin.x + layout.location.x as f64,
                origin.y + layout.location.y as f64,
            )
        };
        let size = Size::new(layout.size.width as f64, layout.size.height as f64);
        c.base_mut().bounds = Rectangle::new(abs, size);
        let offset = Rectangle::new(
            Point::new(layout.location.x as f64, layout.location.y as f64),
            size,
        );
        // The values read now, current before this widget's own `on_layout` below; the followed
        // ones are written from the same values, all together once the walk is done.
        c.base_mut().offset_box = offset;
        c.base_mut().content_size = self.content_reach(c);
        if let Some(published) = c.base().published_box() {
            let changed = published.get_untracked() != offset;
            self.offer(Published::Box(published, offset), changed);
        }
        let sizes = [
            (c.base().published_scroll_size(), c.base().scroll_size()),
            (c.base().published_content_size(), c.base().content_size()),
        ];
        for (published, now) in sizes {
            if let Some(published) = published {
                let changed = published.get_untracked() != now;
                self.offer(Published::Size(published, now), changed);
            }
        }
        let child_count = c.base().children.len();
        for i in 0..child_count {
            let child = &mut c.base_mut().children[i];
            self.assign(child.as_mut(), abs);
        }
        // Post-order: this node's bounds and all descendants' are now freshly
        // computed, so a widget can reset layout-derived state (e.g. a scroll
        // viewport clears the shift baked into its children's bounds).
        c.on_layout();
    }
}

#[cfg(test)]
thread_local! {
    /// How many times the tree was walked for the widgets asking for a layout — what a pass that
    /// publishes nothing must not pay.
    static ASKING_WALKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The paths of every widget in `root` asking for a layout.
fn asking_paths(root: &dyn Component) -> Vec<Vec<usize>> {
    #[cfg(test)]
    ASKING_WALKS.with(|walks| walks.set(walks.get() + 1));
    fn walk(c: &dyn Component, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.base().needs_layout() {
            out.push(path.clone());
        }
        for (i, child) in c.base().children.iter().enumerate() {
            path.push(i);
            walk(child.as_ref(), path, out);
            path.pop();
        }
    }
    let mut out = Vec::new();
    walk(root, &mut Vec::new(), &mut out);
    out
}

/// A widget's name in a report: its key, or where it is when it has none.
fn reported_name(c: &dyn Component, path: &[usize]) -> String {
    c.base()
        .key
        .clone()
        .unwrap_or_else(|| format!("the widget at {path:?}"))
}

impl LayoutEngine {
    /// **Every node the engine will walk is live** — checked once the pass has removed what it no
    /// longer holds, before the engine walks the tree. The walk is the engine's own: from the root,
    /// through each node's children and through the positioned boxes it keeps as their containing
    /// block (taffy's hoisted list). That list is refreshed only when the engine lays its block out
    /// again as a container, so it may still name a removed box on a block about to be, and must
    /// not on one that will not be: a block out of the layout (`display: none`, itself or above), a
    /// block with no children left, or one the engine answers from its cache. A removed node
    /// reached there would make the engine read a slot that is gone and stop the window. Said
    /// through `defect`, naming the node that lists it, and the pass fails instead: the frame keeps
    /// its last layout and the next one starts the tree afresh.
    fn every_child_is_live(
        &self,
        root: &dyn Component,
        top: taffy::NodeId,
    ) -> Result<(), taffy::TaffyError> {
        let out_of_layout = |node| {
            self.tree
                .style(node)
                .is_ok_and(|s| s.display == taffy::Display::None)
        };
        let mut walked = HashSet::new();
        let mut to_walk = vec![(top, out_of_layout(top))];
        let mut dangling = None;
        while let Some((node, unlaid)) = to_walk.pop() {
            if !walked.insert(node) {
                continue;
            }
            let relaid = !unlaid
                && self.tree.child_count(node) > 0
                && self.tree.dirty(node).unwrap_or(false);
            let listed = [
                (self.tree.children(node).unwrap_or_default(), "child", true),
                (
                    self.tree
                        .hoisted_children(node)
                        .map(<[_]>::to_vec)
                        .unwrap_or_default(),
                    "positioned box it is the containing block of",
                    !relaid,
                ),
            ];
            for (nodes, as_what, walked_as_it_is) in listed {
                for child in nodes {
                    if self.live.contains(&child) {
                        to_walk.push((child, unlaid || out_of_layout(child)));
                    } else if walked_as_it_is && dangling.is_none() {
                        dangling = Some((node, child, as_what));
                    }
                }
            }
        }
        let Some((parent, child, as_what)) = dangling else {
            return Ok(());
        };
        let named = |node| {
            path_to_node(root, node, &mut Vec::new()).map_or_else(
                || "no widget".to_owned(),
                |path| {
                    crate::component::node_at(root, &path)
                        .map_or_else(String::new, |widget| reported_name(widget, &path))
                },
            )
        };
        crate::defect(format_args!(
            "the layout of {} still lists, as a {as_what}, a node the pass removed ({child:?}, \
             held by {}); the pass is skipped and the next one starts the tree afresh",
            named(parent),
            named(child),
        ));
        Err(taffy::TaffyError::InvalidChildNode(child))
    }
}

/// The path from `c` to the widget laid out as `node`, if one is.
fn path_to_node(
    c: &dyn Component,
    node: taffy::NodeId,
    path: &mut Vec<usize>,
) -> Option<Vec<usize>> {
    if c.base().node == Some(node) {
        return Some(path.clone());
    }
    for (i, child) in c.base().children.iter().enumerate() {
        path.push(i);
        if let Some(found) = path_to_node(child.as_ref(), node, path) {
            return Some(found);
        }
        path.pop();
    }
    None
}

/// A value the layout pass found changed, waiting to be written with the others.
#[derive(Clone, Copy, PartialEq)]
enum Published {
    Box(heca_reactive::Signal<Rectangle>, Rectangle),
    Size(heca_reactive::Signal<Size>, Size),
}

impl Published {
    /// Whether both are values for the same published signal.
    fn same_target(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Box(a, _), Self::Box(b, _)) => a == b,
            (Self::Size(a, _), Self::Size(b, _)) => a == b,
            _ => false,
        }
    }
}

impl LayoutEngine {
    /// **Write every box and size this pass changed, together** — after the whole walk, so a
    /// follower that reads two of them never sees one new and one old, and runs once.
    fn publish(&mut self) {
        use heca_reactive::SignalUpdate as _;
        let changed = std::mem::take(&mut self.to_publish);
        self.last_published.clone_from(&changed);
        self.feedback.run.extend_from_slice(&changed);
        heca_reactive::batch(|| {
            for value in changed {
                match value {
                    Published::Box(signal, offset) => signal.set(offset),
                    Published::Size(signal, size) => signal.set(size),
                }
            }
        });
    }

    /// **A value this pass computed, for publishing** — written with the others when it `changed`,
    /// unless the guard holds it (see [`BoxFeedback`]). A held value offered as something its loop
    /// never wrote is released, and written like any other.
    fn offer(&mut self, value: Published, changed: bool) {
        let held = &mut self.feedback.held;
        if let Some(at) = held.iter().position(|h| h.target.same_target(&value)) {
            let hold = &mut held[at];
            hold.seen = true;
            if hold.refused.contains(&value) {
                return;
            }
            held.swap_remove(at);
        }
        if changed {
            self.to_publish.push(value);
        }
    }

    /// **The guard on published boxes that never settle** (see [`BoxFeedback`]): a layout that
    /// ends still asked for by box writes counts; past the limit, each widget asking is reported
    /// and the values that layout wrote are held. A layout that ends settled starts the count
    /// again and keeps what it holds; a held value whose widget this layout did not reach is
    /// dropped.
    fn hold_back_box_feedback(&mut self, root: &dyn Component) {
        let feedback = &mut self.feedback;
        feedback.held.retain(|h| h.seen);
        for hold in &mut feedback.held {
            hold.seen = false;
        }
        // Read without taking: the requests that are not box-made must reach the host untouched.
        let asked: Vec<Vec<usize>> = std::mem::take(&mut self.asked_by_boxes)
            .into_iter()
            .filter(|path| {
                crate::component::node_at(root, path).is_some_and(|w| w.base().needs_layout())
            })
            .collect();
        if asked.is_empty() {
            feedback.forced = 0;
            feedback.run.clear();
            return;
        }
        feedback.forced += 1;
        if feedback.forced <= BOX_FEEDBACK_LIMIT {
            return;
        }
        for path in &asked {
            let Some(widget) = crate::component::node_at(root, path) else {
                continue;
            };
            let name = reported_name(widget, path);
            // Said as the hold begins: what is held, and that only a different layout releases it
            // (see `BoxFeedback` for the one case that cannot release it).
            crate::defect(format_args!(
                "{name} changes the layout every time a box is published, so it never settles; \
                 the boxes it loops on are held at their last value until the layout gives them a \
                 different one"
            ));
        }
        let run = std::mem::take(&mut feedback.run);
        for target in std::mem::take(&mut self.last_published) {
            if !feedback.held.iter().any(|h| h.target.same_target(&target)) {
                feedback.held.push(Held {
                    target,
                    refused: run
                        .iter()
                        .copied()
                        .filter(|v| v.same_target(&target))
                        .collect(),
                    seen: false,
                });
            }
        }
        feedback.forced = 0;
    }

    /// How far `c`'s in-flow children reach from its top-left — not floored at its own size.
    fn content_reach(&self, c: &dyn Component) -> Size {
        c.base()
            .children
            .iter()
            .filter(|child| crate::component::is_in_flow(child.as_ref()))
            .filter_map(|child| self.tree.layout(child.base().node?).ok())
            .fold(Size::default(), |reach, layout| {
                Size::new(
                    reach
                        .w
                        .max(f64::from(layout.location.x + layout.size.width)),
                    reach
                        .h
                        .max(f64::from(layout.location.y + layout.size.height)),
                )
            })
    }
}

impl Default for LayoutEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod box_model_tests;
mod build;
mod measure;
#[cfg(test)]
mod published_tests;
#[cfg(test)]
mod tests;

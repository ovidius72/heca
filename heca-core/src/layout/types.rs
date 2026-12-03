/// **"At the end"** as an index: past every column of a workspace or every row of a column. Every
/// place a column or pane is put clamps to the last place, so this lands it after the last — the
/// one way to say "the end" where an index is asked for, a script's arguments included.
pub const END: usize = usize::MAX;

/// Unique identifier for a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct SessionId(pub u64);

/// Unique identifier for a workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct WorkspaceId(pub u64);

/// Unique identifier for a pane.
// `Ord` so panes can key an ordered map: iteration order is then stable frame to
// frame, which matters wherever per-pane state is *drawn* (e.g. each pane's
// scrollback-search bar) and would otherwise wander with hash seeding.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct PaneId(pub u64);

impl std::fmt::Display for PaneId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Unique identifier for a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct ColumnId(pub u64);

/// Width of a column.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ColumnWidth {
    /// Proportion of the current view width (0.0 - 1.0).
    Proportion(f64),
    /// Fixed width in logical pixels.
    Fixed(f64),
}

/// Sizing mode for a column or pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizingMode {
    Normal,
    Maximized,
    Fullscreen,
}

impl SizingMode {
    #[inline]
    pub fn is_normal(&self) -> bool {
        matches!(self, Self::Normal)
    }

    #[inline]
    pub fn is_maximized(&self) -> bool {
        matches!(self, Self::Maximized)
    }

    #[inline]
    pub fn is_fullscreen(&self) -> bool {
        matches!(self, Self::Fullscreen)
    }
}

/// 2D position in logical pixels.
#[derive(Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn downscale(&self, factor: f64) -> Self {
        Self {
            x: self.x / factor,
            y: self.y / factor,
        }
    }
}

impl std::ops::Add for Point {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl std::ops::Sub for Point {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl std::ops::AddAssign for Point {
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}

impl std::ops::SubAssign for Point {
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.y -= rhs.y;
    }
}

/// 2D size in logical pixels.
#[derive(Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

impl Size {
    pub const fn new(w: f64, h: f64) -> Self {
        Self { w, h }
    }

    pub fn to_point(&self) -> Point {
        Point::new(self.w, self.h)
    }

    /// **This size, never smaller than `floor`** on either side — CSS's scroll size is content's
    /// reach floored at the box's own size.
    pub fn at_least(self, floor: Size) -> Size {
        Size::new(self.w.max(floor.w), self.h.max(floor.h))
    }
}

impl From<Point> for Size {
    fn from(p: Point) -> Self {
        Self::new(p.x, p.y)
    }
}

/// Rectangle in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rectangle {
    pub loc: Point,
    pub size: Size,
}

impl Rectangle {
    /// **This rectangle with `padding` taken off each side** — never smaller than nothing.
    pub fn padded(self, padding: Padding) -> Rectangle {
        let [left, right, top, bottom] =
            [padding.left, padding.right, padding.top, padding.bottom].map(|side| side.max(0.0));
        Rectangle::new(
            Point::new(self.loc.x + left, self.loc.y + top),
            Size::new(
                (self.size.w - left - right).max(0.0),
                (self.size.h - top - bottom).max(0.0),
            ),
        )
    }

    pub const fn new(loc: Point, size: Size) -> Self {
        Self { loc, size }
    }

    pub fn from_size(size: Size) -> Self {
        Self::new(Point::default(), size)
    }

    /// This rectangle scaled to `fraction` of each side, keeping the same centre.
    pub fn centred_fraction(&self, fraction: f64) -> Self {
        let size = Size::new(self.size.w * fraction, self.size.h * fraction);
        let loc = Point::new(
            self.loc.x + (self.size.w - size.w) / 2.0,
            self.loc.y + (self.size.h - size.h) / 2.0,
        );
        Self::new(loc, size)
    }

    pub fn contains(&self, point: Point) -> bool {
        self.loc.x <= point.x
            && point.x < self.loc.x + self.size.w
            && self.loc.y <= point.y
            && point.y < self.loc.y + self.size.h
    }

    pub fn intersection(&self, other: Self) -> Option<Self> {
        let x1 = self.loc.x.max(other.loc.x);
        let y1 = self.loc.y.max(other.loc.y);
        let x2 = (self.loc.x + self.size.w).min(other.loc.x + other.size.w);
        let y2 = (self.loc.y + self.size.h).min(other.loc.y + other.size.h);

        if x1 < x2 && y1 < y2 {
            Some(Self::new(Point::new(x1, y1), Size::new(x2 - x1, y2 - y1)))
        } else {
            None
        }
    }

    /// Whether `other` lies wholly inside this rectangle — its edges may touch this one's.
    pub fn contains_rect(&self, other: Self) -> bool {
        other.loc.x >= self.loc.x
            && other.loc.y >= self.loc.y
            && other.loc.x + other.size.w <= self.loc.x + self.size.w
            && other.loc.y + other.size.h <= self.loc.y + self.size.h
    }

    /// The smallest rectangle holding both this one and `other`.
    pub fn union(&self, other: Self) -> Self {
        let x1 = self.loc.x.min(other.loc.x);
        let y1 = self.loc.y.min(other.loc.y);
        let x2 = (self.loc.x + self.size.w).max(other.loc.x + other.size.w);
        let y2 = (self.loc.y + self.size.h).max(other.loc.y + other.size.h);
        Self::new(Point::new(x1, y1), Size::new(x2 - x1, y2 - y1))
    }
}

/// Which pane focus lands on when it moves to the column on the left or right.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ColumnFocus {
    /// The pane last used in that column.
    #[default]
    Last,
    /// The pane in that column that overlaps the one being left the most.
    Row,
}

use heca_theme::Padding;

/// Layout options derived from config.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutOptions {
    /// Which pane focus lands on when it moves to the next column left or right.
    pub column_focus: ColumnFocus,
    /// The space between two columns and between two panes stacked in a column, in logical
    /// pixels — CSS `gap`: never at an edge.
    pub gap: f64,
    /// The space between the edge of the panes area and the columns — CSS `padding`
    /// ([`Padding`]), measured from a pane's box: its frame is drawn inside it, as a CSS `border`
    /// is. None by default.
    pub padding: Padding,
    /// Whether to center the focused column.
    pub center_focused_column: CenterFocusedColumn,
    /// Center single column even if it fits.
    pub always_center_single_column: bool,
    /// The width every new column gets — the one place it is decided. heca-core builds new
    /// columns at it ([`ScrollingSpace::new_column`](super::scrolling::ScrollingSpace::new_column)),
    /// so no caller chooses a width of its own.
    pub default_column_width: ColumnWidth,
    /// How much of the working area a pane takes when it floats with nowhere given — a fraction of
    /// each side, centred. `0.95` leaves a margin that shows it is floating, not tiled.
    pub float_size: f64,
    /// How far a pane that moved or swapped animates in from, as a fraction of the window: a pane
    /// that crossed the screen eases in from this far away instead of flying over the whole thing.
    /// `0` makes moves jump.
    pub move_slide_reach: f64,
    /// How far into the pane next to it the top and bottom border of a column take a dropped
    /// pane, as a fraction of that pane's height.
    pub drop_edge_reach: f64,
    /// The scale the exposé **opens from**, relative to its own map size — it animates out of this
    /// and back into it on the way out. `1.0` means no animation.
    ///
    /// Here beside the scale it animates from rather than as a constant in the surface, for the
    /// same reason the scale itself is: a value the user sets belongs where the layout keeps its
    /// other answers, not in the one screen that happens to read it first.
    pub overview_zoom_from: f64,
    /// Gap between workspace rows in the overview, as a **fraction of a screen height** (times the
    /// scale) — niri's `workspace_gap = view_size.h * 0.1 * zoom`.
    ///
    /// A fraction rather than a pixel count, because the gap has to stay the same *picture* at
    /// every scale: 16px is a canyon at 0.75 and a hairline at 0.1.
    pub overview_gap: f64,
}

impl LayoutOptions {
    /// **The space between the boxes of two columns, and of two stacked panes** — the
    /// [`gap`](Self::gap), as CSS lays it: a pane's frame is drawn inside its box, so at gap 0 two
    /// frames touch and never overlap. Every reader of the gap reads it here.
    pub fn gap_between(&self) -> f64 {
        self.gap.max(0.0)
    }

    /// **The box the columns are laid out in, inside `area`** — the padding taken off each side. A
    /// pane's frame is inside its box, so at padding 0 it touches the area's edge and nothing that
    /// clips at the area can cut it.
    pub fn working_area(&self, area: Rectangle) -> Rectangle {
        area.padded(self.padding)
    }
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            column_focus: ColumnFocus::Last,
            gap: 8.0,
            padding: Padding::default(),
            center_focused_column: CenterFocusedColumn::Never,
            always_center_single_column: false,
            default_column_width: ColumnWidth::Proportion(0.5),
            float_size: 0.95,
            move_slide_reach: 0.9,
            drop_edge_reach: 0.25,
            // niri's defaults: zoom 0.5, gap a tenth of a screen.
            overview_zoom_from: 0.8,
            overview_gap: 0.1,
            // **Off by default: an exposé shows everything.** A floor sounds prudent and is not —
            // set to 140px it bound on an ordinary session of three workspaces, holding the zoom a
            // hair above the vertical fit so two of the three rows fell off the bottom. Small cards
            // are an honest picture of a large session; hiding two thirds of it is not. A user who
            // would rather scroll than squint sets one.
        }
    }
}

/// When to center the focused column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CenterFocusedColumn {
    /// Focusing an off-screen column scrolls it to the nearest edge and leaves it there.
    ///
    /// **The default, matching niri's.** It was `OnOverflow` while nothing could configure it; a
    /// view that re-centres itself on every focus change moves more than the user asked for, and
    /// the ones who want that now have a setting to say so.
    #[default]
    Never,
    /// Center only when the column doesn't fit with neighbors.
    OnOverflow,
    Always,
}

#[cfg(test)]
mod rectangle_tests {
    use super::{Point, Rectangle, Size};

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rectangle {
        Rectangle::new(Point::new(x, y), Size::new(w, h))
    }

    /// A rectangle holds one inside it, edges touching included, and not one that sticks out.
    #[test]
    fn a_rectangle_contains_what_lies_wholly_inside_it() {
        let room = rect(0.0, 0.0, 100.0, 50.0);
        assert!(room.contains_rect(rect(10.0, 10.0, 20.0, 20.0)));
        assert!(room.contains_rect(room), "edges may touch");
        assert!(
            !room.contains_rect(rect(90.0, 10.0, 20.0, 20.0)),
            "sticks out right"
        );
        assert!(
            !room.contains_rect(rect(10.0, -1.0, 20.0, 20.0)),
            "sticks out above"
        );
    }

    /// The union is the smallest rectangle holding both.
    #[test]
    fn the_union_holds_both() {
        let a = rect(10.0, 20.0, 30.0, 10.0);
        let b = rect(0.0, 25.0, 5.0, 40.0);
        assert_eq!(a.union(b), rect(0.0, 20.0, 40.0, 45.0));
        assert_eq!(a.union(a), a);
    }
}

//! A content-sized box with a vertical resize grip, composed from Grid, Line and Splitter.

use crate::builders::{IntoComponent, PlaceExt, PresenceExt};
use crate::style::{GridTemplate, Length};
use crate::{Base, Component, Glyph, Grid, Icon, LayoutExt, PaintCx, Parent, Splitter};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
use std::{cell::Cell, rc::Rc};

mod grip;

/// The parts, found by name: the content, the corner handle, and the grip drawn in the handle.
const CONTENT_AREA: &str = "content";
const HANDLE_AREA: &str = "handle";
const GRIP_AREA: &str = "grip";

/// A vertically resizable container. It hugs its content until the grip is dragged.
/// Set minimum and maximum height on this container with the shared layout builders.
/// The content fills the chosen height and owns its own overflow and input.
/// The content's pixel minimum is preserved, so an Input retains a complete readable line.
///
/// ```
/// use heca_grid_ui::{Input, Resizable, LayoutExt};
/// let editor = Resizable::new(Input::new().multiline(true))
///     .min_height(60.0).max_height(240.0).width("100%");
/// ```
///
/// The default grip is three diagonal corner strokes, at the inherited font size. Override with
/// [`grip`](Self::grip). There are no new key bindings; Splitter owns pointer capture.
/// The grip overlays the bottom-right corner with the theme's `xs` inset; it adds no footer row.
/// Described children form the content (several children are stacked in a column).
///
/// ```ignore
/// use heca_view::{ViewNode, WidgetId, PropValue};
/// let editor = ViewNode::new(WidgetId::Resizable)
///     .prop("min_height", PropValue::Float(60.0))
///     .prop("max_height", PropValue::Float(240.0))
///     .child(ViewNode::new(WidgetId::Input).prop("multiline", PropValue::Bool(true)));
/// ```
pub struct Resizable {
    grid: Grid,
    /// The height the user dragged to; `None` until the first drag. A drag writes it and the
    /// library lays the widget out again.
    requested: Signal<Option<f32>>,
    actual: Rc<Cell<f32>>,
    minimum: Rc<Cell<f32>>,
    /// Whether the height is fixed — dragged to one, or given one — so the content fills it; while
    /// not, the content keeps its own height. The content follows it.
    fixed: Rc<Cell<bool>>,
}

#[heca_grid_ui_macros::props]
impl Resizable {
    /// Wrap any content. Starts at natural height and preserves the content's pixel minimum.
    pub fn new(content: impl IntoComponent) -> Self {
        let content = content.into_component();
        let content_height = content.base().style.layout.height;
        let fixed = Rc::new(Cell::new(false));
        let fills = fixed.clone();
        // It may give up height, and fills a fixed one; otherwise it keeps the height it came with.
        let content = content.shrink(1.0).height(move || {
            if fills.get() {
                Length::FULL
            } else {
                content_height
            }
        });
        let requested = signal(None::<f32>);
        let actual = Rc::new(Cell::new(0.0));
        let minimum = Rc::new(Cell::new(0.0));
        let (pending, size, floor) = (requested, actual.clone(), minimum.clone());
        let handle = Grid::new()
            .template_row("auto")
            .template_column("auto")
            .padding("1")
            .align_self("end")
            .justify_self("end")
            .child(grip::CornerGrip::new().row(1).column(1).area(GRIP_AREA))
            .child(
                Splitter::horizontal()
                    .grab(crate::style::Spacing::S0)
                    .row(1)
                    .column(1)
                    .on_resize(move |delta| {
                        pending.set(Some(
                            (pending.get_untracked().unwrap_or_else(|| size.get()) + delta)
                                .max(floor.get()),
                        ));
                    }),
            );
        let mut grid = Grid::new()
            .template_column("1fr")
            .template_row("auto")
            .template_area([CONTENT_AREA])
            .keyboard_to(CONTENT_AREA)
            .align_self("start")
            .child(content.area(CONTENT_AREA))
            .child(handle.row(1).column(1).area(HANDLE_AREA));
        grid.base_mut().relayout_on(requested);
        Self {
            grid,
            requested,
            actual,
            minimum,
            fixed,
        }
    }

    /// Replace the default diagonal corner strokes with an icon. Colors and size follow the theme.
    #[heca_grid_ui_macros::prop]
    pub fn grip(mut self, glyph: Glyph) -> Self {
        let grip = self
            .grid
            .base_mut()
            .child_in_area(HANDLE_AREA)
            .and_then(|handle| handle.base_mut().child_in_area(GRIP_AREA));
        if let Some(grip) = grip {
            *grip = crate::WidgetModel::new(Icon::new(glyph).row(1).column(1).area(GRIP_AREA));
        }
        self
    }

    fn content_minimum(&self) -> f32 {
        let Some(content) = self.base().child_area(CONTENT_AREA) else {
            return 0.0;
        };
        match content.taffy_style().min_size.height.expand() {
            taffy::ExpandedLengthPercentageAuto::Length(height) => height.max(0.0),
            _ => 0.0,
        }
    }
}

impl Component for Resizable {
    fn base(&self) -> &Base {
        self.grid.base()
    }
    fn base_mut(&mut self) -> &mut Base {
        self.grid.base_mut()
    }
    fn grid_template(&self) -> Option<GridTemplate<'_>> {
        self.grid.grid_template()
    }
    fn taffy_style(&self) -> taffy::Style {
        let mut style = self.grid.taffy_style();
        style.min_size.height = match style.min_size.height.expand() {
            taffy::ExpandedLengthPercentageAuto::Auto => {
                taffy::LengthPercentageAuto::length(self.minimum.get())
            }
            taffy::ExpandedLengthPercentageAuto::Length(height) => {
                taffy::LengthPercentageAuto::length(height.max(self.minimum.get()))
            }
            _ => style.min_size.height,
        };
        if let Some(height) = self.requested.get_untracked() {
            style.size.height = taffy::Dimension::length(height);
        }
        style
    }
    fn remeasure(&mut self) {
        self.minimum.set(self.content_minimum());
        self.fixed.set(
            self.requested.get_untracked().is_some()
                || self.base().style.layout.height != Length::Auto,
        );
    }
    fn on_layout(&mut self) {
        // Children now have their resolved theme metrics. Settle a changed floor before painting.
        let minimum = self.content_minimum();
        if self.minimum.replace(minimum) != minimum {
            self.base_mut().mark_needs_layout();
        }
        let height = self.base().bounds.size.h as f32;
        self.actual.set(height);
        // The height it was laid out at is what a drag continues from — written only when it
        // differs, or the write would ask for another layout every time.
        if self
            .requested
            .get_untracked()
            .is_some_and(|requested| requested != height)
        {
            self.requested.set(Some(height));
        }
    }
    fn paint(&self, cx: &mut PaintCx) {
        crate::component::paint_widget(&self.grid, cx);
    }
}
impl LayoutExt for Resizable {}

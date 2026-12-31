//! A content-sized box with a vertical resize grip, composed from Grid, Line and Splitter.

use crate::builders::{IntoChildren, PlaceExt, PresenceExt};
use crate::style::Length;
use crate::{Base, Component, Glyph, Grid, Icon, LayoutExt, Parent, Splitter};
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
/// use heca_grid_ui::{Input, Resizable, LayoutExt, Parent};
/// let editor = Resizable::new()
///     .child(Input::new().multiline(true))
///     .min_height(60.0).max_height(240.0).width("100%");
/// ```
///
/// The default grip is three diagonal corner strokes, at the inherited font size. Override with
/// [`grip`](Self::grip). There are no new key bindings; Splitter owns pointer capture.
/// The grip overlays the bottom-right corner with the theme's `xs` inset; it adds no footer row.
/// Its children are its content: one box, or a column holding them when there are several — on
/// both authoring paths.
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
    /// The area a lone content box named itself before it was placed as the content: given back
    /// when a later `child` puts it beside others in the content's column.
    lone_area: Option<Option<String>>,
}

#[heca_grid_ui_macros::props]
impl Resizable {
    /// An empty resizable box; [`child`](Parent::child) gives it its content. Starts at natural
    /// height and preserves the content's pixel minimum.
    pub fn new() -> Self {
        let grid = Grid::new()
            .template_column("1fr")
            .template_row("auto")
            .template_area([CONTENT_AREA])
            .keyboard_to(CONTENT_AREA)
            .align_self("start");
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
            .child(grip::corner().row(1).column(1).area(GRIP_AREA))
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
        let mut grid = grid.child(handle.row(1).column(1).area(HANDLE_AREA));
        grid.base_mut().resizable_height(minimum.clone(), requested);
        Self {
            grid,
            requested,
            actual,
            minimum,
            lone_area: None,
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
}

impl Default for Resizable {
    fn default() -> Self {
        Self::new()
    }
}

/// Its children are one box, the content: a `child` that follows another adds to it.
impl Parent for Resizable {
    fn place_content(&mut self, slot: Option<&str>, children: impl IntoChildren) {
        debug_assert!(slot.is_none(), "a resizable has no slot named {slot:?}");
        let parts = &mut self.grid.base_mut().children;
        let held = parts
            .iter()
            .position(|part| part.base().grid_area.as_deref() == Some(CONTENT_AREA))
            .map(|at| parts.remove(at))
            .map(|mut held| {
                // Only the content's box is placed: a lone box held so far is itself again.
                if let Some(area) = self.lone_area.take() {
                    held.base_mut().grid_area = area;
                }
                held
            });
        if let Some(content) = Base::added_to_one(held, children) {
            if !content.base().implicit_slot_column {
                self.lone_area = Some(content.base().grid_area.clone());
            }
            self.grid
                .base_mut()
                .children
                .insert(0, content.area(CONTENT_AREA));
        }
    }
}

impl Component for Resizable {
    crate::builders::retain_value!(; requested);

    fn base(&self) -> &Base {
        self.grid.base()
    }
    fn base_mut(&mut self) -> &mut Base {
        self.grid.base_mut()
    }
    fn remeasure(&mut self) {
        self.minimum.set(self.base().child_min_height(CONTENT_AREA));
        let fixed = self.requested.get_untracked().is_some()
            || self.base().measurement_height() != Length::Auto;
        self.base_mut().fill_height_area = fixed.then_some(CONTENT_AREA);
    }
    fn on_layout(&mut self) {
        // Children now have their resolved theme metrics. Settle a changed floor before painting.
        let minimum = self.base().child_min_height(CONTENT_AREA);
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
}

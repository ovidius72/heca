//! One pane, reduced to the plain data its shell renders from.
//!
//! Nothing here knows about `AppState`, a window or a GPU: [`super`] gathers these from the
//! session and hands them down, which is what lets every component below be tested headless.

use heca_core::layout::PaneId;

/// Everything the pane shell draws from, for one pane.
///
/// The rect is **given**, never computed: zoom, float, split and remove are performed by
/// `heca-core`'s layout engine through `ActionRegistry` handlers, and the shell only reflects the
/// result. A component that computed its own geometry would be taking over the layout engine's job.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PaneShellModel {
    pub(crate) pane_id: PaneId,
    /// Absolute logical-pixel rect the layout engine placed this pane at.
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    /// Frame style from `[appearance.pane] border_style`.
    pub(crate) frame: heca_config::appearance::BorderStyle,
    /// The frame of the pane without the keyboard: the theme's `pane_border`, or
    /// `float_pane_border` for a float.
    pub(crate) border_color: heca_grid_ui::Color,
    /// The frame of the pane with the keyboard: the theme's `pane_active_border`.
    pub(crate) active_border_color: heca_grid_ui::Color,
    pub(crate) border_width: f32,
    pub(crate) border_radius: f32,
    /// The halo an **active** pane wears: its falloff radius and strength, from the theme's
    /// `active_glow_radius` / `active_glow_strength`.
    pub(crate) active_glow: (f32, f32),
    /// What only a **floating** pane wears: it covers what is under it, so it fills itself or
    /// frosts what lies beneath. `None` for a pane in a column.
    pub(crate) float: Option<FloatLook>,
    /// The held key that picks a tiled pane up to move it — the user's interactive-move modifier.
    pub(crate) move_modifier: heca_config::theme::ModifierKey,
}

/// How a floating pane covers what is under it: it fills itself, or blurs what lies beneath.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FloatLook {
    /// Filled with this colour.
    Solid(heca_grid_ui::Color),
    /// What lies beneath, blurred by this measure.
    Frosted(heca_grid_ui::style::Space),
}

impl FloatLook {
    /// The colour it fills itself with — `None` when it is frosted.
    pub(crate) fn fill(self) -> Option<heca_grid_ui::Color> {
        match self {
            Self::Solid(colour) => Some(colour),
            Self::Frosted(_) => None,
        }
    }

    /// How far it blurs what lies beneath — `None` when it is solid.
    pub(crate) fn frost(self) -> Option<heca_grid_ui::style::Space> {
        match self {
            Self::Frosted(radius) => Some(radius),
            Self::Solid(_) => None,
        }
    }
}

impl PaneShellModel {
    /// **What the built tree depends on**, so the retained tree is rebuilt only when it changes.
    ///
    /// The rect is deliberately absent: a moved or resized pane is re-laid-out and re-positioned
    /// every frame, which is far cheaper than rebuilding, and rebuilding on every pixel of a drag
    /// would throw away the widget signals mid-gesture. Same split
    /// [`pane_header_key`](crate::chrome::panes::pane_header::pane_header_key) makes.
    pub(crate) fn key(&self) -> String {
        // **What focus changes is NOT in here**, and that is deliberate: the pane follows which pane
        // is active by itself (`Pane::active`), so focusing one never rebuilds it — a rebuild lost
        // any gesture in flight, such as the press half of a right-click.
        format!(
            "{}|{:?}|{:?}|{:?}|{:?}|{}|{}|{:?}",
            self.pane_id.0,
            self.frame,
            // Colours change with the theme only — a theme switch rebuilds the frames.
            self.border_color,
            self.active_border_color,
            self.active_glow,
            self.border_width,
            self.border_radius,
            self.float,
        )
    }
}

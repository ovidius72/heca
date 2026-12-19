use super::*;

/// A static swatch that paints a drag drop-indicator over its bounds so the
/// catalog can *show* the visual without a live drag loop: `swap=false` → the
/// **move** insertion line (`drop_indicator`, `After`); `swap=true` → the
/// whole-item **swap** double-frame (`swap_indicator`). Both are host-painted in
/// the real app (F4.5 sidebar pane/column DnD).
pub(super) struct IndicatorSwatch {
    base: heca_grid_ui::component::Base,
    swap: bool,
}

impl IndicatorSwatch {
    pub(super) fn new(swap: bool) -> Self {
        Self {
            base: heca_grid_ui::component::Base::new(),
            swap,
        }
    }
}

impl Component for IndicatorSwatch {
    fn base(&self) -> &heca_grid_ui::component::Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut heca_grid_ui::component::Base {
        &mut self.base
    }
    fn paint(&self, cx: &mut PaintCx) {
        let b = self.base.bounds;
        // A faint tile so the indicator reads against a surface, like a sidebar item.
        cx.rect(
            b,
            cx.theme().colors.surface,
            None,
            cx.theme().border_radius(),
            None,
        );
        if self.swap {
            cx.swap_indicator(b);
        } else {
            cx.drop_indicator(
                b,
                heca_grid_ui::drag::DropSide::After,
                heca_grid_ui::drag::Flow::Down,
            );
        }
    }
}

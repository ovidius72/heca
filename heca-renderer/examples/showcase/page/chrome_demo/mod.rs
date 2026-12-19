use super::*;

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct ChromeDemo {
    theme: Rc<Theme>,
    sidebar_mode: Signal<RegionMode>,
    rail: DemoRail,
    attention: FlashHandle,
}

#[derive(Clone, Copy, PartialEq)]
enum NavExample {
    Dock,
    Pane,
    Column,
}

mod development_dock;
mod drag_demo;
mod explorer;
mod focus_demo;
mod marker_demo;
mod member_row;
mod pinned_dock;
mod prefix_demo;
mod rail_demo;
mod source_control;

impl heca_grid_ui::component::View for ChromeDemo {
    fn render(&self) -> impl Component {
        let nav = signal(None);
        Grid::new()
            .template_column("auto auto 1fr")
            .align("start")
            .gap(Spacing::S6)
            .child(rail_demo::RailDemo::new(
                self.theme.clone(),
                self.rail.clone(),
            ))
            .child(
                ChromeRegion::vertical()
                    .mode(self.sidebar_mode)
                    .gap(Spacing::S3)
                    .padding(Spacing::S3)
                    .background(self.theme.colors.surface)
                    .dock(explorer::Explorer::new(self.sidebar_mode))
                    .dock(source_control::SourceControl::new(self.sidebar_mode, nav))
                    .dock(development_dock::DevelopmentDock::new(self.sidebar_mode))
                    .dock(pinned_dock::PinnedDock::new(self.sidebar_mode)),
            )
            .child(
                Flex::column()
                    .gap(Spacing::S4)
                    .child(pane_cards::PaneCards::new(self.attention))
                    .child(drag_demo::DragDemo::new())
                    .child(marker_demo::MarkerDemo::new(self.rail.clone(), nav))
                    .child(focus_demo::FocusDemo::new())
                    .child(prefix_demo::PrefixDemo::new()),
            )
    }
}

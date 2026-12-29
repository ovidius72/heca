use heca::{ChromeCtx, ContainerContribution, Contribution, Provider, RegionSet};
use heca_grid_ui::builders::Parent;
use heca_grid_ui::widgets::{Grid, Label};

/// A dock with a list of notes. `id` is its name in this placement; a second `Notes::new("..")` is a
/// second placement of the same dock.
pub(super) struct Notes {
    id: String,
    demo: heca::Extension,
}

impl Notes {
    pub(super) fn new(id: impl Into<String>, demo: heca::Extension) -> Self {
        Self {
            id: id.into(),
            demo,
        }
    }
}

impl Provider for Notes {
    fn id(&self) -> &str {
        &self.id
    }

    fn supported_regions(&self) -> RegionSet {
        RegionSet::sidebars()
    }

    fn title(&self) -> &str {
        "Notes"
    }

    fn build_contribution(&self, _ctx: &ChromeCtx<'_>) -> Contribution {
        let demo = self.demo.clone();
        Contribution::Container(ContainerContribution::new(self, move |_ctx, _build| {
            Grid::new()
                .template_row("auto 1fr")
                .child(Label::new("No notes yet"))
                // The same terminal every time this dock is built: `demo.shell`.
                .child(demo.terminal("shell").title("Scratch shell").header(true))
        }))
    }
}

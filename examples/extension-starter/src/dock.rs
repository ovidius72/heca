//! **A dock** — a panel the user places in a sidebar, moves, folds and hides. The same dock is
//! placed twice here, once in each sidebar: a second placement is a second `Notes::new(..)` with
//! its own id, never a second implementation. Where it ends up is the user's choice (`[[docks]]` in
//! `config.toml`); the lines in `register` are only the default.

use heca::{ChromeCtx, ContainerContribution, Contribution, Intent, Provider, RegionSet, regions};
use heca_grid_ui::builders::{EventExt, HintExt, LayoutExt, Parent};
use heca_grid_ui::style::Spacing;
use heca_grid_ui::widgets::{Button, Grid, Label};

pub fn register(starter: &heca::Extension) {
    // A recipe, not a value: heca builds the dock again when a reload brings it back.
    regions("sidebar.left").append({
        let starter = starter.clone();
        move || Notes::new("starter.notes", starter.clone())
    });
    regions("sidebar.right").append({
        let starter = starter.clone();
        move || Notes::new("starter.notes.right", starter.clone())
    });
}

/// A dock with a line of text, a button and a terminal of its own.
struct Notes {
    id: String,
    starter: heca::Extension,
}

impl Notes {
    fn new(id: impl Into<String>, starter: heca::Extension) -> Self {
        Self {
            id: id.into(),
            starter,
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
        "Starter"
    }

    fn build_contribution(&self, _ctx: &ChromeCtx<'_>) -> Contribution {
        let starter = self.starter.clone();
        Contribution::Container(ContainerContribution::new(self, move |_ctx, _build| {
            // Three parts, so a Grid with a track template: two rows sized to their content and the
            // terminal taking the rest.
            Grid::new()
                .template_row("auto auto 1fr")
                .gap(Spacing::S2)
                .padding(Spacing::S2)
                .child(Label::new("Hello from the starter"))
                // A button runs an action by name. `.on_hint(..)` gives it a letter in the
                // `prefix+/` picker, which runs the same action from the keyboard.
                .child(
                    Button::from("Open the panel")
                        .on_click(|ev| ev.dispatch(Intent::new("starter.toggle_panel")))
                        .on_hint(Intent::new("starter.toggle_panel")),
                )
                // A terminal that belongs to the extension: the same shell every time the dock is
                // built, still running while the dock is hidden.
                .child(
                    starter
                        .terminal("shell")
                        .title("Starter shell")
                        .header(true),
                )
        }))
    }

    // Listen for a change while the dock is shown — THE EVENTS. The subscription is dropped, and
    // stops, when the dock is taken out.
    fn on_activate(&mut self, ctx: &ChromeCtx<'_>) -> heca::ProviderHandles {
        heca::ProviderHandles {
            subscriptions: vec![ctx.on("pane.cwd.changed", |_ev| {
                // A pane changed folder: react here (read `ev`, send an action…).
            })],
            ..Default::default()
        }
    }
}

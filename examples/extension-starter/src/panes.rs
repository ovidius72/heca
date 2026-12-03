//! **Things on every pane** — a button in the pane header, a chip in its title, and a line on the
//! pane's card in the sidebar. Each is shown by default; the user's own lists
//! (`title_actions`, `title_segments`, `[appearance.sidebar] pane_lines`) decide once written.

use heca_grid_ui::widgets::Glyph;

pub fn register(starter: &heca::Extension) {
    // A button that runs `starter.toggle_panel`: its icon, words and tooltip come from the action.
    starter.pane_button("toggle_panel");

    // A chip worked out from facts about the pane, again only when they change.
    starter.pane_chip("folder", |facts| {
        let dir = folder_name(facts)?;
        Some(heca::PaneChip::new(Glyph::Folder, format!("in {dir}")))
    });

    // A line under the pane's name on its sidebar card.
    starter.pane_line("folder", |facts| {
        let dir = folder_name(facts)?;
        Some(heca::PaneLine::new(
            Glyph::Folder,
            format!("starter: {dir}"),
        ))
    });
}

/// The last part of the pane's folder, when it has one.
fn folder_name(facts: &heca::PaneFacts) -> Option<String> {
    Some(
        facts
            .cwd
            .as_ref()?
            .file_name()?
            .to_string_lossy()
            .into_owned(),
    )
}

use super::*;
use crate::actions::{ActionCatalog, ActionCategory, ActionMeta};
use crate::app::interaction::ActionPolicy;

fn owner(mount: &str, title: &str, focused: bool) -> OwnerInfo {
    OwnerInfo {
        mount: mount.to_string(),
        title: title.to_string(),
        focused,
    }
}

fn component_action(catalog: &mut ActionCatalog, name: &str, label: &str, owner: &str) {
    let mut meta = ActionMeta::new(name)
        .label(label)
        .description(format!("{label} — what it does."))
        .category(ActionCategory::Chrome)
        .policy(ActionPolicy::ContainerFocused);
    meta.owner = Some(owner.into());
    catalog.insert_dynamic(meta).unwrap();
}

fn find<'a>(rows: &'a [PaletteEntry], id: &str) -> &'a PaletteEntry {
    rows.iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("{id} is not in the palette"))
}

/// A component's action is labelled with its component's title and carries the composite —
/// choosing it focuses the placement that owns it, then acts.
#[test]
fn a_components_action_is_scoped_and_focuses_first() {
    let mut catalog = ActionCatalog::with_builtins();
    component_action(
        &mut catalog,
        "docker.restart",
        "Restart Container",
        "docker",
    );
    let owners = std::collections::HashMap::from([(
        "docker.restart".to_string(),
        owner("docker.right", "Containers", false),
    )]);

    let rows = entries(
        &catalog,
        &owners,
        &crate::chrome::ActionShortcuts::default(),
    );
    let entry = find(&rows, "docker.restart");
    assert_eq!(entry.label, "Containers › Restart Container");
    assert_eq!(entry.description, "Restart Container — what it does.");
    match entry.intent.as_ref().expect("an action row runs something") {
        InteractionIntent::FocusContainerThenAction { container, action } => {
            assert_eq!(
                container, "docker.right",
                "the placement, not the component"
            );
            assert_eq!(action.action, "docker.restart");
        }
        other => panic!("expected the focus-then-act composite, got {other:?}"),
    }
}

/// A session with two named panes in one workspace, and a second, unnamed workspace.
fn session_with_panes() -> heca_core::layout::testing::Windowed {
    use heca_core::layout::{Pane, PaneId, Size};
    let mut session = heca_core::layout::testing::Windowed::new(Size::new(800.0, 600.0), 1.0);
    session.session.workspaces[0].name = Some("Editing".to_string());
    // **The shape a running app actually has**: `title` empty, the name carried by the live
    // runtime. Reading `title` here produced a list of blank rows in the app while the sidebar
    // beside it read `zsh`, so the fixture has to be built this way or the test proves nothing.
    let mut running = Pane::new(PaneId(1), "");
    running.runtime.program = Some("zsh".to_string());
    running.runtime.cwd = Some(std::path::PathBuf::from("/tmp/project"));
    session.m().add_pane(running, None, false);
    // A renamed pane: `custom_name` overrides the process-derived name everywhere it is shown.
    let mut renamed = Pane::new(PaneId(2), "");
    renamed.runtime.program = Some("nvim".to_string());
    renamed.custom_name = Some("logs".to_string());
    session.m().add_pane(renamed, None, false);
    session.m().add_workspace();
    session
}

fn mirrored_panes(session: &heca_core::layout::Session) -> crate::chrome::PaneRuntimeStore {
    let state = crate::chrome::SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    for pane in session
        .workspaces
        .iter()
        .flat_map(|workspace| workspace.panes())
    {
        state
            .panes
            .set_runtime(pane.id, &pane.runtime, pane.custom_name.as_deref());
    }
    state.panes
}

#[test]
fn adding_one_mode_declares_its_rows_and_both_ways_to_open_it() {
    use heca_grid_ui::{Event, WidgetIntent};
    use std::{cell::RefCell, rc::Rc};

    let session = session_with_panes();
    let catalog = ActionCatalog::with_builtins();
    let owners = std::collections::HashMap::new();
    let shortcuts = crate::chrome::ActionShortcuts::default();
    let programs = heca_config::programs::ProgramsConfig::default();
    let panes = mirrored_panes(&session.session);
    let sources = modes::RowSources {
        sessions: &[],
        servers: &[],
        follow: &[],
        notifications: &[],
        catalog: &catalog,
        owners: &owners,
        shortcuts: &shortcuts,
        layout: session.l(),
        programs: &programs,
        panes: &panes,
        add_process_name: false,
        last_focused: None,
        last_visited: None,
    };
    lists::clear_for_tests();
    lists::PaletteList::new("custom")
        .sigil('%')
        .host_rows(|sources| {
            workspace_entries(sources.layout, None)
                .into_iter()
                .map(|mut row| {
                    row.id = format!("custom:{}", row.id);
                    row
                })
                .collect()
        });
    for named in [false, true] {
        let ran = Rc::new(RefCell::new(String::new()));
        let (palette, rows) = modes::populate(
            CommandPalette::new(),
            &sources,
            &|row: &PaletteEntry, _: &str| {
                let ran = ran.clone();
                let id = row.id.clone();
                Command::new(row.label.clone(), move || *ran.borrow_mut() = id.clone())
            },
            |_| Box::new(|| {}),
        );
        assert!(rows.iter().any(|row| row.id == "custom:ws:0"));
        let mut palette = if named {
            palette.query_in(Some("custom"), "edit").default_open(true)
        } else {
            palette.query("%edit").default_open(true)
        };
        heca_grid_ui::dispatch(&mut palette, &Event::Widget(WidgetIntent::Activate));
        assert_eq!(*ran.borrow(), "custom:ws:0", "named={named}");
    }
}

#[test]
fn rpc_keeps_the_mode_and_query_on_the_existing_palette_action() {
    let catalog = ActionCatalog::with_builtins();
    for scope in ["command", "pane", "workspace", "session", "unknown"] {
        let (intent, dock) =
            crate::rpc::parse_rpc(&format!("command_palette mode={scope} query=nvim",))
                .expect("the RPC line parses")
                .into_intent(&catalog)
                .expect("the existing catalog names both optional arguments");
        let args = intent
            .args
            .iter()
            .map(|(key, value)| {
                let PropValue::Text(value) = value else {
                    panic!("RPC argument is not text")
                };
                (key.clone(), value.clone())
            })
            .collect();
        assert_eq!(dock, None);
        assert_eq!(
            crate::input::resolve_action(&intent.action, &args),
            Some(WmAction::CommandPalette {
                mode: Some(scope.to_string()),
                query: Some("nvim".to_string()),
                ask: None,
                arguments: None
            }),
        );
    }
}

/// **A floating pane is in the list too** — the palette lists every pane a workspace holds,
/// not only the ones in its columns.
#[test]
fn a_floating_pane_has_a_row() {
    use heca_core::layout::PaneId;
    let mut session = session_with_panes();
    let editing = &mut session.session.workspaces[0];
    assert!(editing.float_tiled_pane(PaneId(2)).is_some());
    assert!(
        editing
            .find_pane(PaneId(2))
            .is_some_and(|_| editing.floating_panes.len() == 1)
    );

    let rows = pane_entries(
        session.l(),
        &heca_config::programs::ProgramsConfig::default(),
        &mirrored_panes(&session.session),
        true,
        None,
    );
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["pane:1", "pane:2"]);
}

/// A pane row is named the way the sidebar names it, and is ranked by that **name** — the id
/// is minted from a counter that restarts every launch, so counting it would file today's
/// habits against tomorrow's different pane.
#[test]
fn a_pane_row_is_ranked_by_its_display_name_not_its_id() {
    let session = session_with_panes();
    let rows = pane_entries(
        session.l(),
        &heca_config::programs::ProgramsConfig::default(),
        &mirrored_panes(&session.session),
        true,
        None,
    );

    let running = find(&rows, "pane:1");
    assert_eq!(
        running.label, "zsh",
        "the name comes from the live runtime through pane_info_view — `title` is empty in a \
         running app, and reading it left every row blank",
    );
    assert_eq!(
        running.rank_id.as_deref(),
        Some("zsh"),
        "ranked by that name"
    );
    assert_eq!(
        running.description, "/tmp/project · Editing",
        "where it is — the workspace alone leaves several `zsh` rows identical",
    );

    // `custom_name` wins over the process-derived name, and with the setting on the program
    // follows it — exactly as in the sidebar. The icon is the program's, not a generic one.
    let renamed = find(&rows, "pane:2");
    assert_eq!(renamed.label, "logs (Neovim)");
    assert_eq!(renamed.icon, Some(Glyph::FileCode));
    assert_eq!(
        renamed.rank_id.as_deref(),
        Some("logs"),
        "ranked by the name alone"
    );
    assert_eq!(renamed.description, "Editing", "no cwd: just the workspace");

    match renamed.intent.clone().expect("a pane row runs something") {
        InteractionIntent::FocusPane { pane_id } => {
            assert_eq!(
                pane_id,
                heca_core::layout::PaneId(2),
                "runs FocusPane on that pane"
            );
        }
        ref other => panic!("expected FocusPane, got {other:?}"),
    }
}

/// **Exactly one row is the one you are on**, in each list — the accent means nothing if two
/// rows wear it.
#[test]
fn the_focused_pane_and_the_active_workspace_are_marked_current() {
    let session = session_with_panes();

    let panes = pane_entries(
        session.l(),
        &heca_config::programs::ProgramsConfig::default(),
        &mirrored_panes(&session.session),
        true,
        None,
    );
    let current: Vec<&str> = panes
        .iter()
        .filter(|r| r.current)
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(current.len(), 1, "one pane is current, got {current:?}");

    let workspaces = workspace_entries(session.l(), None);
    assert!(find(&workspaces, "ws:0").current, "workspace 0 is active");
    assert!(!find(&workspaces, "ws:1").current, "and it is the only one");
}

/// **Only a named workspace has an identity to rank.** An index is reused, so a persisted count
/// would attach itself to whatever workspace later takes that slot.
#[test]
fn only_a_named_workspace_carries_a_rank_id() {
    let session = session_with_panes();
    let rows = workspace_entries(session.l(), None);

    let named = find(&rows, "ws:0");
    assert_eq!(named.label, "Editing");
    assert_eq!(named.rank_id.as_deref(), Some("Editing"));

    let unnamed = find(&rows, "ws:1");
    assert_eq!(unnamed.label, "Workspace 2", "its position, spelled out");
    assert_eq!(
        unnamed.rank_id, None,
        "no durable identity: 'Workspace 2' is the index, and the index is reused",
    );
    match unnamed
        .intent
        .clone()
        .expect("a workspace row runs something")
    {
        InteractionIntent::ActivateAction(WmAction::FocusWorkspace { ws_idx }) => {
            assert_eq!(ws_idx, 1);
        }
        ref other => panic!("expected FocusWorkspace, got {other:?}"),
    }
}

/// The action's own listing must not change: it is still offered, still runs bare, and both
/// new arguments are optional — a required one would take it out of the palette entirely.
#[test]
fn command_palette_stays_bindable_and_offerable_with_no_arguments() {
    use crate::input::{WmAction, resolve_action};
    assert_eq!(
        resolve_action("command_palette", &std::collections::HashMap::new()),
        Some(WmAction::CommandPalette {
            mode: None,
            query: None,
            ask: None,
            arguments: None
        }),
        "the bare name still parses, and to the same behaviour",
    );
    let catalog = ActionCatalog::with_builtins();
    let meta = catalog
        .all()
        .find(|m| m.name == "command_palette")
        .expect("the action is declared");
    assert!(
        !meta.args.iter().any(|a| a.required),
        "both arguments are optional — a required one is filtered out of the palette",
    );
}

/// An action whose only required argument is a word list is offered **once per word** — and
/// once per *distinct* word: a region's three spellings are one command, not three.
#[test]
fn a_word_list_argument_is_offered_once_per_distinct_word() {
    let catalog = ActionCatalog::with_builtins();
    let rows = entries(
        &catalog,
        &std::collections::HashMap::new(),
        &crate::chrome::ActionShortcuts::default(),
    );
    let regions: Vec<&str> = rows
        .iter()
        .filter(|r| r.id.starts_with("set_region_visible "))
        .map(|r| r.label.as_str())
        .collect();
    assert_eq!(
        regions,
        [
            "Set Region Visibility › sidebar.left",
            "Set Region Visibility › sidebar.right",
            "Set Region Visibility › bar.top",
            "Set Region Visibility › bar.bottom",
        ],
    );
    let row = rows
        .iter()
        .find(|r| r.id == "set_region_visible region=bar.top")
        .expect("the top bar is offered");
    let Some(InteractionIntent::View(intent)) = &row.intent else {
        panic!("a built-in runs as a plain intent, got {:?}", row.intent);
    };
    assert_eq!(intent.action, "set_region_visible");
    assert_eq!(
        intent.args.get("region"),
        Some(&PropValue::Text("bar.top".into()))
    );
    // A target that is not a word list is one row that asks for it, then runs the action.
    let ask = rows
        .iter()
        .find(|r| r.id == "close_pane_by_id")
        .expect("an action with a required argument is listed once");
    assert!(
        ask.label.ends_with('…'),
        "it says more is asked: {}",
        ask.label
    );
    let Some(InteractionIntent::View(intent)) = &ask.intent else {
        panic!("asking is the palette again, got {:?}", ask.intent);
    };
    assert_eq!(intent.action, "command_palette");
    assert_eq!(
        intent.args.get("action"),
        Some(&PropValue::Text("close_pane_by_id".into()))
    );
}

/// A built-in is the app's own: no scope prefix, and no container to focus.
#[test]
fn a_builtin_carries_no_scope_and_no_focus_step() {
    let catalog = ActionCatalog::with_builtins();
    let rows = entries(
        &catalog,
        &std::collections::HashMap::new(),
        &crate::chrome::ActionShortcuts::default(),
    );
    let entry = find(&rows, "close");
    assert!(!entry.label.contains('›'), "no component owns `close`");
    assert!(matches!(entry.intent, Some(InteractionIntent::View(_))));
    for name in ["clear_search_history", "clear_search_ranking"] {
        assert!(matches!(&find(&rows, name).intent,
            Some(InteractionIntent::View(call)) if call.action == name && call.args.is_empty()));
    }
}

#[test]
fn palette_visibility_filters_discovery_for_builtins_and_registered_actions() {
    let mut catalog = ActionCatalog::with_builtins();
    let mut registry = crate::actions::ActionRegistry::new();
    crate::chrome::register_expose_cursor(&mut registry, &mut catalog).unwrap();
    crate::actions::register_dynamic(
        &mut registry,
        &mut catalog,
        ActionMeta::new("demo.relay").show_in_palette(false),
        None,
    )
    .unwrap();
    crate::actions::register_dynamic(
        &mut registry,
        &mut catalog,
        ActionMeta::new("demo.open"),
        None,
    )
    .unwrap();

    let rows = entries(
        &catalog,
        &std::collections::HashMap::new(),
        &ActionShortcuts::default(),
    );
    for name in [
        "open_pane",
        "place_pane",
        "submit_overlay",
        "selection_left",
        "expose_cursor_to",
        "demo.relay",
    ] {
        assert!(rows.iter().all(|row| row.id != name));
        assert!(catalog.describe(name).is_some());
    }
    find(&rows, "demo.open");
    find(&rows, "split_horizontal");
    find(&rows, "rename_target");
    find(&rows, "notification_dismiss_one");
}

/// The focused component's actions sort first. An unfocused component's visible actions
/// are still listed, because choosing one focuses it.
#[test]
fn the_focused_components_actions_come_first_and_the_rest_stay_listed() {
    let mut catalog = ActionCatalog::with_builtins();
    component_action(&mut catalog, "docker.restart", "Restart", "docker");
    component_action(&mut catalog, "ws.delete", "Delete Row", "workspaces");
    let owners = std::collections::HashMap::from([
        (
            "docker.restart".to_string(),
            owner("docker", "Containers", false),
        ),
        (
            "ws.delete".to_string(),
            owner("workspaces", "Workspaces", true),
        ),
    ]);

    let rows = entries(
        &catalog,
        &owners,
        &crate::chrome::ActionShortcuts::default(),
    );
    assert_eq!(rows[0].id, "ws.delete", "the focused component leads");
    assert!(
        rows.iter().any(|e| e.id == "docker.restart"),
        "an unfocused component's actions are listed, not filtered out",
    );
    // Everything else keeps the catalog's own order behind them.
    let builtins: Vec<&str> = rows.iter().skip(1).take(2).map(|e| e.id.as_str()).collect();
    assert_eq!(
        builtins,
        catalog
            .all()
            .filter(|m| m.owner.is_none())
            .take(2)
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
    );
}

/// **A column row is named by the panes it holds** — the names the pane rows use — and the column
/// the window has focused is the current one, where an argument's list starts.
#[test]
fn a_column_row_is_named_by_its_panes_and_the_focused_one_is_current() {
    let session = session_with_panes();
    let panes = mirrored_panes(&session.session);
    let programs = heca_config::programs::ProgramsConfig::default();
    let names = pane_entries(session.l(), &programs, &panes, true, None);
    let rows = column_entries(session.l(), 0, &programs, &panes, true);
    assert_eq!(rows.len(), 2, "one row per column: {rows:?}");
    assert_eq!(rows[0].label, find(&names, "pane:1").label);
    assert_eq!(rows[1].label, find(&names, "pane:2").label);
    let current: Vec<bool> = rows.iter().map(|row| row.current).collect();
    assert_eq!(
        current.iter().filter(|c| **c).count(),
        1,
        "exactly one is where you are"
    );
    assert!(rows.iter().all(|row| row.description.ends_with("Editing")));
    assert!(
        column_entries(session.l(), 9, &programs, &panes, true).is_empty(),
        "no such workspace"
    );
}

/// **A pane row follows its pane while the palette is open** — start another program in it and
/// the row renames itself, with the palette never rebuilt: it is found by its new name.
#[test]
fn a_pane_row_renames_itself_when_its_pane_changes() {
    let session = session_with_panes();
    let programs = std::rc::Rc::new(heca_config::programs::ProgramsConfig::default());
    let panes = mirrored_panes(&session.session);
    let rows = pane_entries(session.l(), &programs, &panes, false, None);
    let label_of = super::live_label(&panes, &programs, false);
    let at = rows
        .iter()
        .position(|row| row.id == "pane:1")
        .expect("the zsh pane has a row");
    let ran = std::rc::Rc::new(std::cell::RefCell::new(None));
    let mut palette = CommandPalette::new()
        .commands(
            rows.iter()
                .enumerate()
                .map(|(i, row)| {
                    let ran = ran.clone();
                    Command::new(label_of(row), move || *ran.borrow_mut() = Some(i))
                })
                .collect::<Vec<_>>(),
        )
        .default_open(true);
    let mut runtime = session.session.workspaces[0]
        .panes()
        .find(|pane| pane.id == heca_core::layout::PaneId(1))
        .expect("pane 1")
        .runtime
        .clone();
    runtime.program = Some("nvim".to_string());
    runtime.status = heca_core::runtime::ProcessStatus::Running;
    panes.set_runtime(heca_core::layout::PaneId(1), &runtime, None);
    // A new program's name settles after a moment, as in the sidebar.
    if let Some(due) = panes.next_name_update() {
        panes.advance_names(due);
    }
    heca_grid_ui::dispatch(
        &mut palette,
        &heca_grid_ui::Event::TextInput("Neovim".into()),
    );
    heca_grid_ui::dispatch(
        &mut palette,
        &heca_grid_ui::Event::Widget(heca_grid_ui::WidgetIntent::Activate),
    );
    assert_eq!(*ran.borrow(), Some(at), "the row follows the pane");
}

/// **A row lists only the keys that work from the window**, where the palette was opened: resize
/// mode's `prefix+r Ctrl+l` and a dock's own key are not keys the user can press there.
#[test]
fn an_action_row_lists_only_the_keys_that_work_from_the_window() {
    use crate::keymap::{BindingIndex, BoundKey, index_binding};
    let mut index = BindingIndex::new();
    index_binding(
        &mut index,
        "focus_right",
        BoundKey::new(crate::keymap::KEYS_LAYER, "prefix+l"),
    );
    index_binding(
        &mut index,
        "focus_right",
        BoundKey::new("[[keys.mode]] resize", "Ctrl+l").after("prefix+r"),
    );
    index_binding(
        &mut index,
        "focus_right",
        BoundKey::new("[[keys.mode]] focus", "Right"),
    );
    let shortcuts =
        crate::chrome::ActionShortcuts::from_index(&index, crate::shortcut::KeyStyle::default());
    let rows = entries(
        &ActionCatalog::with_builtins(),
        &Default::default(),
        &shortcuts,
    );
    assert_eq!(
        find(&rows, "focus_right").shortcuts,
        vec!["prefix+l".to_string()]
    );
}

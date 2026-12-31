use super::*;
use heca_core::runtime::{ContentKind, GitInfo};
use heca_grid_ui::builders::HintExt as _;
use heca_grid_ui::widgets::Label;

fn facts_for(cwd: &str) -> super::super::pane_items::PaneFacts {
    let rt = PaneRuntime {
        program: Some("nvim".into()),
        cwd: Some(std::path::PathBuf::from(cwd)),
        ..PaneRuntime::default()
    };
    super::super::pane_items::PaneFacts::of(
        PaneId(1),
        &ProgramsConfig::default(),
        "shell",
        None,
        Some(&crate::chrome::PanePresentation::immediate(rt)),
    )
}

/// The header preserves values and their fitting hints; labels own shortening and tooltips.
#[test]
fn a_narrow_bar_keeps_full_values_for_the_widgets_tooltips() {
    let chips = super::super::pane_items::PaneChips::default();
    let defs: Vec<_> = ["location", "app_name"]
        .iter()
        .map(|n| chips.get(n).expect("shipped"))
        .collect();
    let facts = facts_for("/a/very/long/path/to/some/project/directory");

    let roomy = segment_items(&chips, &defs, &facts);
    let tight = segment_items(&chips, &defs, &facts);

    assert_eq!(
        roomy[0].chip.text,
        "/a/very/long/path/to/some/project/directory"
    );
    assert_eq!(
        tight[0].chip.text, roomy[0].chip.text,
        "shortening belongs to Label, preserving the tooltip"
    );
    assert_eq!(
        tight[1].chip.text, roomy[1].chip.text,
        "the program name is untouched"
    );
    assert_eq!(tight.len(), 2);
}

/// A pane_name chip builds a bar for a renamed pane and for one that is not renamed.
#[test]
fn a_bar_is_built_from_what_the_chips_say() {
    let chips = super::super::pane_items::PaneChips::default();
    let defs = [chips.get("pane_name").expect("shipped")];
    let facts = facts_for("/tmp");
    let items = segment_items(&chips, &defs, &facts);
    assert!(build_pane_info_bar(items).is_some());
    assert!(
        build_pane_info_bar(Vec::new()).is_none(),
        "no chips, no bar"
    );
}

#[test]
fn header_segments_keep_full_hover_values_and_theme_colours_when_squeezed() {
    use heca_grid_ui::{
        DrawCommand, Flex, Length,
        builders::{LayoutExt, Parent},
    };
    let chips = super::super::pane_items::PaneChips::default();
    let defs: Vec<_> = ["location", "app_name", "git_branch"]
        .iter()
        .map(|name| chips.get(name).unwrap())
        .collect();
    let mut facts = facts_for("/a/very/long/path/to/the/project/directory");
    facts.git = Some(GitInfo {
        branch: Some("feature/a-long-branch-name".into()),
        ..Default::default()
    });
    use heca_grid_ui::builders::{IntoLive, LiveValue};
    use heca_reactive::{SignalUpdate, signal};
    let path = signal("/a/very/long/path/to/the/project/directory".to_owned());
    let tag = segmented_bar(&segment_items(&chips, &defs, &facts), |_, segment| {
        if segment.name == "location" {
            path.into_live()
        } else {
            LiveValue::fixed(segment.chip.text.clone())
        }
    })
    .unwrap();
    let mut root = Flex::row().width(Length::FULL).child(tag);
    let theme = GuiTheme::default();
    for width in [280.0, 480.0] {
        let scene = crate::chrome::paint_chrome_root(&mut root, width, 100.0, &theme);
        assert!(
            scene
                .iter()
                .any(|cmd| matches!(cmd, DrawCommand::Text(text) if text.text == facts.app_name)),
            "the short application name should remain readable"
        );
        let tag = &root.base().children[0];
        // A segment the bar had to cut offers its whole value on hover (its label does that); one
        // that fits offers nothing.
        for (index, full) in [
            (0, "/a/very/long/path/to/the/project/directory"),
            (2, "feature/a-long-branch-name"),
        ] {
            if let Some(tip) = tip_text(tag.base().children[index].as_ref()) {
                assert_eq!(tip, full, "a cut segment offers its whole value");
            }
        }
        if width == 280.0 {
            assert_eq!(
                tip_text(tag.base().children[0].as_ref()).as_deref(),
                Some("/a/very/long/path/to/the/project/directory"),
                "squeezed, the path is cut and offers itself"
            );
        }
        for (index, expected) in [(0, theme.colors.accent), (2, theme.colors.warning)] {
            let segment = tag.base().children[index].base().bounds;
            assert!(scene.iter().any(|cmd| matches!(cmd, DrawCommand::Text(text)
                if segment.contains(text.rect.loc) && text.color == expected)));
        }
        for cmd in scene.iter() {
            if let DrawCommand::Text(text) = cmd {
                assert!(
                    text.rect.loc.x + text.rect.size.w <= f64::from(width) + 1.0,
                    "header text escaped: {text:?}"
                );
            }
        }
    }
    path.set("/another/complete/path/that/is/also/long".to_owned());
    crate::chrome::paint_chrome_root(&mut root, 280.0, 100.0, &theme);
    let tag = &root.base().children[0];
    assert_eq!(
        tip_text(tag.base().children[0].as_ref()).as_deref(),
        Some("/another/complete/path/that/is/also/long")
    );
}

/// The tooltip text found on a widget or the first of its descendants that has one.
fn tip_text(w: &dyn heca_grid_ui::Component) -> Option<String> {
    use heca_reactive::SignalGet;
    w.base()
        .tooltip
        .as_ref()
        .map(|t| t.text.get_untracked())
        .or_else(|| w.base().children.iter().find_map(|c| tip_text(c.as_ref())))
}

/// **Which actions are destructive is the action's own declaration, not a surface's.**
///
/// It was written into this file as a `matches!` on the close button — a styling rule keyed to a
/// name, in a file that should know nothing about which acts cannot be undone. Every surface that
/// renders an action reads the same answer now, exactly as they already do for its icon and its
/// label, so a header button, a menu entry and the palette cannot disagree about what is dangerous.
#[test]
fn a_headers_danger_hue_comes_from_the_action_not_from_its_name() {
    let catalog = crate::actions::ActionCatalog::with_builtins();
    assert!(
        catalog.destructive("close"),
        "closing a pane is declared destructive by the action"
    );
    for safe in ["zoom_column", "float", "add_pane_to_column"] {
        assert!(
            !catalog.destructive(safe),
            "{safe} is not destructive, so nothing should draw it as though it were"
        );
    }
}

/// **A chrome button's pick says what it is, so the picker can refuse it**.
///
/// A button hands over the same closure for its click and its pick — they are one gesture for a
/// button — and a closure is opaque, so the policy had nothing to ask about. `prefix+/`
/// therefore lettered the sidebar toggles while a pane was floating, even though `sidebar_left`
/// is `TiledOnly` and the click was already refused: a letter that did nothing.
///
/// It is named here because this is the one place a chrome button's action name is known — the
/// same place the tooltip and its live keybinding come from. If that ever goes, every chrome
/// button silently escapes the filter again and nothing else would notice.
#[test]
fn a_buttons_pick_is_named_from_its_action() {
    let shortcuts = ActionShortcuts::default();
    let button = Label::new("×").on_hint(|| {});
    let tip = action_tooltip(button, "close", "Close", &shortcuts);

    // Read straight off the widget: the tip is a **property** now, so what comes back is the
    // button itself rather than a wrapper around it — which is exactly what lets a pane header
    // button go into a `ButtonGroup`.
    let named = tip
        .base()
        .hint
        .as_ref()
        .expect("the button declares a pick")
        .intent
        .as_ref()
        .expect("…and it is named");
    assert_eq!(named.action, "close");
}

/// A pick that already said what it is keeps it — the caller knows more than the action name
/// alone (a pane button carries the pane it acts on).
#[test]
fn a_pick_that_already_named_itself_is_left_alone() {
    let shortcuts = ActionShortcuts::default();
    let button = Label::new("×").on_hint(heca_grid_ui::Hint::of(
        heca_view::Intent::new("close_pane_by_id").arg("pane_id", heca_view::PropValue::Int(7)),
        || {},
    ));
    let tip = action_tooltip(button, "close", "Close", &shortcuts);

    let named = tip.base().hint.as_ref().unwrap().intent.as_ref().unwrap();
    assert_eq!(
        named.action, "close_pane_by_id",
        "the caller's own naming wins"
    );
}

#[test]
fn pane_info_view_resolves_program_status_and_git_segments() {
    let programs = ProgramsConfig::default();
    let runtime = PaneRuntime {
        program: Some("v".into()),
        status: ProcessStatus::Running,
        cwd: None,
        exit_code: None,
        git: Some(GitInfo {
            branch: Some("main".into()),
            ahead: 0,
            behind: 0,
            added: 2,
            modified: 3,
            deleted: 1,
            dirty: true,
        }),
        kind: ContentKind::Terminal,
        agent: None,
    };

    let runtime = crate::chrome::PanePresentation::immediate(runtime);
    // No custom name → title is the program name, no process hint (the title IS the process).
    let view = pane_info_view(&programs, "shell", None, Some(&runtime), true);
    assert_eq!(view.title, "Neovim");
    assert_eq!(view.process_hint, None);

    // Custom name + setting on → title is the custom name, hint carries the program name.
    let view = pane_info_view(&programs, "shell", Some("Editor"), Some(&runtime), true);
    assert_eq!(view.title, "Editor");
    assert_eq!(view.process_hint.as_deref(), Some("Neovim"));
    // Custom name + setting off → no hint.
    let view = pane_info_view(&programs, "shell", Some("Editor"), Some(&runtime), false);
    assert_eq!(view.title, "Editor");
    assert_eq!(view.process_hint, None);

    let view = pane_info_view(&programs, "shell", None, Some(&runtime), false);

    assert_eq!(view.icon, Glyph::FileCode);
    assert_eq!(view.title, "Neovim");
    assert_eq!(view.status, ProcessStatus::Running);
    assert_eq!(view.git_branch.as_deref(), Some("main"));
    assert_eq!(view.git_added.as_deref(), Some("+2"));
    assert_eq!(view.git_modified.as_deref(), Some("~3"));
    assert_eq!(view.git_deleted.as_deref(), Some("-1"));
}

#[test]
fn pane_info_view_uses_shell_fallbacks_without_git() {
    let programs = ProgramsConfig::default();
    let runtime = PaneRuntime {
        program: Some("zsh".into()),
        status: ProcessStatus::Idle,
        ..PaneRuntime::default()
    };

    let runtime = crate::chrome::PanePresentation::immediate(runtime);
    let view = pane_info_view(&programs, "pane", None, Some(&runtime), false);

    assert_eq!(view.icon, Glyph::Terminal);
    assert_eq!(view.title, "zsh");
    assert_eq!(view.status, ProcessStatus::Idle);
    assert_eq!(view.git_branch, None);
    assert_eq!(view.git_added, None);
    assert_eq!(view.git_modified, None);
    assert_eq!(view.git_deleted, None);
}

#[test]
fn pane_header_key_tracks_its_shape_never_its_words() {
    let programs = ProgramsConfig::default();
    let chips = super::PaneChips::default();
    let segments: Vec<&crate::chrome::panes::pane_items::PaneChipDef> = ["app_name", "git_branch"]
        .iter()
        .map(|n| chips.get(n).expect("shipped"))
        .collect();
    let buttons = super::PaneButtons::default();
    let actions: Vec<&crate::chrome::panes::pane_items::PaneButtonDef> = ["split", "close"]
        .iter()
        .map(|n| buttons.get(n).expect("shipped"))
        .collect();
    let runtime = PaneRuntime {
        program: Some("zsh".into()),
        status: ProcessStatus::Idle,
        git: Some(GitInfo {
            branch: Some("main".into()),
            ..GitInfo::default()
        }),
        ..PaneRuntime::default()
    };
    let hints = ActionShortcuts::default();
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let facts_of = |rt: &PaneRuntime| {
        crate::chrome::panes::pane_items::PaneFacts::of(
            PaneId(1),
            &programs,
            "shell",
            None,
            Some(&crate::chrome::PanePresentation::immediate(rt.clone())),
        )
    };
    #[allow(clippy::too_many_arguments)]
    fn content<'a>(
        chips: &'a super::PaneChips,
        segments: &'a [&'a crate::chrome::panes::pane_items::PaneChipDef],
        actions: &'a [&'a crate::chrome::panes::pane_items::PaneButtonDef],
        facts: &'a crate::chrome::panes::pane_items::PaneFacts,
        hints: &'a ActionShortcuts,
        catalog: &'a crate::actions::ActionCatalog,
        col_idx: usize,
    ) -> super::PaneHeaderContent<'a> {
        super::PaneHeaderContent {
            segments: segment_items(chips, segments, facts).into(),
            actions,
            ws_idx: 0,
            col_idx,
            zoomed: false,
            floating: false,
            shortcuts: hints,
            catalog,
        }
    }
    let base = super::pane_header_key(&content(
        &chips,
        &segments,
        &actions,
        &facts_of(&runtime),
        &hints,
        &catalog,
        0,
    ));
    // Same inputs ⇒ same key (no needless rebuild).
    assert_eq!(
        base,
        super::pane_header_key(&content(
            &chips,
            &segments,
            &actions,
            &facts_of(&runtime),
            &hints,
            &catalog,
            0
        ))
    );
    // A different column ⇒ different key (re-bakes the split action's col_idx).
    assert_ne!(
        base,
        super::pane_header_key(&content(
            &chips,
            &segments,
            &actions,
            &facts_of(&runtime),
            &hints,
            &catalog,
            1
        ))
    );
    // **A different branch ⇒ the SAME key**. A branch is *words*, and words are
    // a per-frame input written into the retained tree, not part of what the header is. While
    // they were part of its identity, every command rebuilt the whole bar — twice, at the
    // command's start and finish — and a rebuilt widget paints nothing until the layout walk
    // gives it a box, so the buttons blinked out and back both times.
    let mut other = runtime.clone();
    other.git = Some(GitInfo {
        branch: Some("dev".into()),
        ..GitInfo::default()
    });
    assert_eq!(
        base,
        super::pane_header_key(&content(
            &chips,
            &segments,
            &actions,
            &facts_of(&other),
            &hints,
            &catalog,
            0
        )),
        "changing a segment's words rebuilt the header instead of rewriting them",
    );

    // **A segment that GOES ⇒ a different key.** That is a change of shape, not of words: the
    // bar has one section fewer, so it genuinely is a different header. This is the other half
    // of the rule, and without it "words never rebuild" would be satisfied by never rebuilding.
    let mut no_branch = runtime.clone();
    no_branch.git = None;
    assert_ne!(
        base,
        super::pane_header_key(&content(
            &chips,
            &segments,
            &actions,
            &facts_of(&no_branch),
            &hints,
            &catalog,
            0
        )),
        "a segment disappearing must rebuild — it changes what the bar IS",
    );

    // **And the status changes nothing at all.** It is carried on the projection and rendered
    // nowhere in this bar, so Idle → Running → Success used to churn the identity while
    // changing nothing a user could see. That was half of every command's rebuilds.
    let mut running = runtime.clone();
    running.status = heca_core::runtime::ProcessStatus::Running;
    assert_eq!(
        base,
        super::pane_header_key(&content(
            &chips,
            &segments,
            &actions,
            &facts_of(&running),
            &hints,
            &catalog,
            0
        )),
        "a status this bar does not render must not rebuild it",
    );
}

/// **A header button names its action, and one that acts on the focused pane focuses this pane
/// first** — `focus_pane`, then `zoom_column`, in that order, through the widget's own dispatch.
/// The header carries no event channel of its own.
#[test]
fn a_zoom_button_focuses_its_pane_then_zooms() {
    use heca_grid_ui::{LayoutEngine, Size};
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = sent.clone();
    heca_grid_ui::intent::install_intent_sink(move |intent| seen.borrow_mut().push(intent));
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let buttons = crate::chrome::panes::pane_items::PaneButtons::default();
    let zoom = buttons.get("zoom").expect("heca ships zoom");
    let close = buttons.get("close").expect("heca ships close");
    let chips = super::super::pane_items::PaneChips::default();
    let defs = [chips.get("location").expect("shipped")];
    let content = PaneHeaderContent {
        segments: segment_items(&chips, &defs, &facts_for("/a/long/project/path")).into(),
        actions: &[zoom, close],
        ws_idx: 0,
        col_idx: 0,
        zoomed: false,
        floating: false,
        shortcuts: &ActionShortcuts::default(),
        catalog: &catalog,
    };
    let ctx = PaneHeaderCtx {
        pane_id: PaneId(1),
        ws_idx: 0,
        col_idx: 0,
    };
    let mut header = build_pane_header(&content, ctx).expect("a header with a button");
    LayoutEngine::new().compute(&mut header, Size::new(600.0, 40.0));
    // **A destructive action is the same button as its neighbours, in the theme's danger hue**:
    // framed and filling from the bottom like them, red by meaning so a theme reload re-tones it.
    for (action, accent) in [
        ("zoom_column", None),
        ("close", Some(heca_grid_ui::Tone::Danger)),
    ] {
        let key = crate::chrome::pane_control_key(PaneId(1), action);
        let button = heca_grid_ui::node_with_key_mut(&mut header, &key)
            .expect("header action")
            .as_any_mut()
            .downcast_mut::<Button>()
            .expect("action is a button");
        assert_eq!(button.variant_of(), ButtonVariant::Primary, "{action}");
        assert_eq!(button.base().style.visual.accent_tone, accent, "{action}");
    }
    let key = crate::chrome::pane_control_key(PaneId(1), "zoom_column");
    let path = heca_grid_ui::path_with_key(&header, &key).expect("the zoom button is shown");
    let _ = heca_grid_ui::click(&mut header, &path);
    let sent = sent.borrow();
    let names: Vec<&str> = sent.iter().map(|i| i.action.as_str()).collect();
    assert_eq!(names, ["focus_pane", "zoom_column"]);
    assert_eq!(
        sent[0].args.get("pane_id"),
        Some(&crate::chrome::PropValue::Int(1))
    );
}

/// **The header band is the painting theme's bar colour** — derived from its background when the
/// theme leaves it unset — read when drawn, so nothing hands the header a colour.
#[test]
fn the_header_band_is_the_painting_themes_bar_colour() {
    use heca_grid_ui::{DrawCommand, LayoutEngine, Size};
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let buttons = crate::chrome::panes::pane_items::PaneButtons::default();
    let zoom = buttons.get("zoom").expect("heca ships zoom");
    let content = PaneHeaderContent {
        segments: Default::default(),
        actions: &[zoom],
        ws_idx: 0,
        col_idx: 0,
        zoomed: false,
        floating: false,
        shortcuts: &ActionShortcuts::default(),
        catalog: &catalog,
    };
    let ctx = PaneHeaderCtx {
        pane_id: PaneId(1),
        ws_idx: 0,
        col_idx: 0,
    };
    let mut header = build_pane_header(&content, ctx).expect("a header with a button");
    LayoutEngine::new().compute(&mut header, Size::new(600.0, 40.0));
    let mut theme = heca_grid_ui::theme::Theme::default();
    theme.colors.background = heca_grid_ui::Color::rgb(0x40, 0x50, 0x60);
    theme.colors.top_bottom_pane_background = None;
    let mut scene = heca_grid_ui::Scene::new();
    heca_grid_ui::paint_child(&header, &mut heca_grid_ui::PaintCx::new(&mut scene, &theme));
    let band = theme.colors.effective_top_bottom_pane_background();
    assert!(
        scene
            .iter()
            .any(|c| matches!(c, DrawCommand::Rect(r) if r.fill == band)),
        "the band is the painting theme's derived bar colour"
    );
}

/// **A row wears the key of the action as it calls it, with its arguments.** With the shipped
/// keys, the palette's "Command Palette" row (`command_palette`, no arguments) shows `Super+p`,
/// `Ctrl+Shift+p` and `prefix+p` only — `prefix+o`, `prefix+Ctrl+o` call it with a `mode` and
/// open other lists — and the "Sessions" row (`list_sessions`) shows `prefix+#`. Before, every `command_palette` key landed
/// on one row and the session key on none.
#[test]
fn a_row_shows_the_keys_of_its_action_called_its_way() {
    let config = heca_config::theme::Config::default();
    let keymaps = crate::app::registry::build_keymaps(
        &config,
        &mut crate::app::conflicts::Conflicts::default(),
    );
    let shortcuts =
        ActionShortcuts::from_index(&keymaps.by_action, crate::shortcut::KeyStyle::default());
    assert_eq!(
        shortcuts.chords("command_palette"),
        ["Super+p", "Ctrl+Shift+p", "prefix+p"]
    );
    assert!(
        shortcuts
            .chords("list_sessions")
            .iter()
            .any(|k| k == "prefix+#"),
        "{:?}",
        shortcuts.chords("list_sessions")
    );
    let pane_list = crate::keymap::BindingArgs::from([("mode".to_string(), "pane".to_string())]);
    assert_eq!(
        shortcuts.chords_with("command_palette", &pane_list),
        ["prefix+o"]
    );
}

/// **A key inside a mode is shown with the key that opens the mode** — focus-left answers to
/// `Ctrl+h` only inside the resize mode, so the palette shows `λ r ^h`, never a bare `^h` that would
/// read as a key that works anywhere.
#[test]
fn a_key_inside_a_mode_is_shown_after_the_key_that_opens_it() {
    let config = heca_config::theme::Config::default();
    let keymaps = crate::app::registry::build_keymaps(
        &config,
        &mut crate::app::conflicts::Conflicts::default(),
    );
    let shortcuts =
        ActionShortcuts::from_index(&keymaps.by_action, crate::shortcut::KeyStyle::default());
    let keys = shortcuts.chords("focus_left");
    assert!(keys.iter().any(|k| k == "prefix+h"), "{keys:?}");
    assert!(keys.iter().any(|k| k == "prefix+r Ctrl+h"), "{keys:?}");
    assert!(!keys.iter().any(|k| k == "Ctrl+h"), "never bare: {keys:?}");
    assert_eq!(
        keys.first().map(String::as_str),
        Some("prefix+h"),
        "direct keys first: {keys:?}"
    );
}

/// **The header keeps its own distance from the pane's frame, and its last action ends inside the
/// pane at any width** — the real header, in a pane's content: it names no width, so in its cell it
/// stretches across less its own inset (the theme's `widgets.pane_header.inset`), and the button
/// at its far end stays inside the pane. No caller adds the inset.
#[test]
fn the_header_keeps_its_inset_and_its_last_action_inside_the_pane_at_any_width() {
    use heca_grid_ui::builders::{LayoutExt, Parent};
    use heca_grid_ui::{LayoutEngine, Size, WidgetModel};
    let theme = heca_grid_ui::Theme::default();
    let inset = f64::from(
        theme
            .colors
            .widgets
            .pane_header
            .inset
            .resolve_in(16.0, &theme.colors),
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let buttons = crate::chrome::panes::pane_items::PaneButtons::default();
    use heca_reactive::{SignalUpdate, signal};
    let actions = ["zoom", "split", "move_left", "move_right", "float", "close"]
        .map(|name| buttons.get(name).expect("shipped action"));
    let chips = super::super::pane_items::PaneChips::default();
    let defs = [chips.get("location").expect("shipped")];
    let long_path = facts_for("/a/very/long/project/path/that/must/yield/to/the/actions");
    for actions in [&actions[..1], &actions[..]] {
        for segments in [Vec::new(), segment_items(&chips, &defs, &long_path)] {
            let content = PaneHeaderContent {
                segments: segments.into(),
                actions,
                ws_idx: 0,
                col_idx: 0,
                zoomed: false,
                floating: false,
                shortcuts: &ActionShortcuts::default(),
                catalog: &catalog,
            };
            let ctx = PaneHeaderCtx {
                pane_id: PaneId(1),
                ws_idx: 0,
                col_idx: 0,
            };
            let header = build_pane_header(&content, ctx).expect("a header with a button");
            let terminal = crate::chrome::panes::terminal::Terminal::unbound();
            let size = signal(Length::Px(900.0));
            let mut pane = heca_grid_ui::widgets::Pane::new()
                .width(size)
                .height(200.0)
                .child(crate::chrome::panes::terminal::content::layout(
                    Some(WidgetModel::new(header)),
                    WidgetModel::new(terminal),
                ));
            let mut engine = LayoutEngine::new().theme(&theme);
            // Resize the same mounted header. Rebuilding it would mask a group stuck in overflow.
            for width in [900.0_f32, 160.0, 100.0, 60.0, 300.0, 900.0] {
                size.set(Length::Px(width));
                heca_grid_ui::testing::settle(|| {
                    engine.compute(&mut pane, Size::new(f64::from(width), 200.0));
                    heca_grid_ui::take_needs_layout(&pane)
                });
                let band =
                    heca_grid_ui::area(&pane, crate::chrome::panes::terminal::content::HEADER_AREA)
                        .expect("the header")
                        .base()
                        .bounds;
                // Measured inside the pane's border, which is part of the pane.
                let border =
                    f64::from(heca_grid_ui::Component::base(&pane).border_width(&theme.colors));
                assert_eq!(
                    (band.loc.x - border, band.loc.y - border),
                    (inset, inset),
                    "at {width}px the header keeps its own inset"
                );
                if !content.segments.is_empty() {
                    let part = |name| {
                        heca_grid_ui::area(&pane, name)
                            .expect("header part")
                            .base()
                            .bounds
                    };
                    let title = part("title");
                    let group = part("actions");
                    assert!(
                        title.loc.x + title.size.w <= group.loc.x,
                        "the title overlaps the actions at {width}px"
                    );
                }
                for action in actions {
                    let key = crate::chrome::pane_control_key(PaneId(1), &action.action_name);
                    let node = heca_grid_ui::node_with_key(&pane, &key).expect("a mounted button");
                    if width == 900.0 || (actions.len() == 1 && width >= 160.0) {
                        assert!(node.is_shown(), "{key} should fit at {width}px");
                    }
                    if node.is_shown() {
                        let button = node.base().bounds;
                        assert!(
                            button.loc.x + button.size.w <= f64::from(width) - inset + 0.01,
                            "at {width}px {key} extends past the header's edge"
                        );
                    }
                }
            }
        }
    }
}

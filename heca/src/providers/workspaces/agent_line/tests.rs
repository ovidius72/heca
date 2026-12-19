use std::rc::Rc;

use heca_config::{
    programs::ProgramsConfig,
    settings::{AgentStatusConfig, AgentsConfig},
};
use heca_core::{
    agent::{AgentState, AgentStatus},
    layout::PaneId,
    runtime::PaneRuntime,
};
use heca_grid_ui::style::Length;
use heca_grid_ui::theme::Theme;
use heca_grid_ui::widgets::Flex;
use heca_grid_ui::{
    Component, DrawCommand,
    builders::{LayoutExt, Parent},
};
use heca_reactive::{SignalGet, SignalUpdate, signal};

use crate::chrome::{PaneFacts, panes::pane_items::LineCx};

/// Every tooltip's words in the tree under `node` — where a status's label now lives.
/// A built-in pane line as the dock builds it: the line and its binding to the pane's facts.
fn built_in_line(name: &str, cx: &LineCx) -> heca_grid_ui::WidgetModel {
    let line = crate::providers::workspaces::row_lines::builtin_row_lines()
        .into_iter()
        .find(|line| line.name == name)
        .unwrap_or_else(|| panic!("{name} is a built-in line"));
    (line.build)(cx)
}

fn tooltips(node: &dyn heca_grid_ui::Component) -> Vec<String> {
    use heca_reactive::SignalGet;
    let mut found: Vec<String> = node
        .base()
        .tooltip
        .as_ref()
        .map(|tip| tip.text.get_untracked())
        .into_iter()
        .collect();
    for child in &node.base().children {
        found.extend(tooltips(child.as_ref()));
    }
    found
}

#[test]
fn status_icons_and_tones_change_together_without_rebuilding_the_row() {
    use heca_grid_ui::widgets::Glyph;
    let theme = Theme::default();
    let agent = signal(Some(AgentState::new(
        "custom",
        "Program",
        AgentStatus::new("working"),
    )));
    let facts: Rc<dyn Fn() -> PaneFacts> = Rc::new(move || {
        PaneFacts::of(
            PaneId(1),
            &ProgramsConfig::default(),
            "shell",
            None,
            Some(&crate::chrome::PanePresentation::immediate(PaneRuntime {
                agent: agent.get(),
                ..Default::default()
            })),
        )
    });
    let statuses = signal(Rc::new(AgentsConfig::default().statuses));
    let mut root = Flex::column().width(Length::FULL).child(built_in_line(
        "agent",
        &LineCx {
            read_head: Rc::new(Default::default),
            facts,
            agent_statuses: statuses,
            agent_session_line: signal(Default::default()),
        },
    ));
    for (state, label, glyph, color) in [
        ("working", "Working", Glyph::Lightning, theme.colors.accent),
        (
            "waiting_input",
            "Waiting…",
            Glyph::Hourglass,
            theme.colors.warning,
        ),
        (
            "waiting_permission",
            "Waiting…",
            Glyph::Lock,
            theme.colors.warning,
        ),
        ("finished", "Finished", Glyph::Check, theme.colors.success),
        (
            "success",
            "Success",
            Glyph::CheckCircle,
            theme.colors.success,
        ),
        ("error", "Error", Glyph::XCircle, theme.colors.danger),
    ] {
        agent.update(|agent| agent.as_mut().unwrap().status = AgentStatus::new(state));
        let scene = crate::chrome::paint_chrome_root(&mut root, 640.0, 240.0, &theme);
        assert!(
            tooltips(&root).iter().any(|tip| tip == label),
            "{state}: its label is the icon's tooltip"
        );
        assert!(
            !scene
                .iter()
                .any(|cmd| matches!(cmd, DrawCommand::Text(text) if text.text == label)),
            "{state}: the label is not written out"
        );
        let expected = glyph.primary_char().unwrap().to_string();
        assert!(
            scene.iter().any(|cmd| matches!(cmd, DrawCommand::Text(text)
            if text.text == expected && text.color == color)),
            "wrong icon/tone for {state}: {expected}"
        );
    }
    statuses.update(|statuses| {
        Rc::make_mut(statuses).insert(
            "custom_ready".into(),
            AgentStatusConfig {
                label: Some("Ready".into()),
                icon: Some("check_circle".into()),
                tone: Some("success".into()),
                ..Default::default()
            },
        );
    });
    agent.update(|agent| agent.as_mut().unwrap().status = AgentStatus::new("custom_ready"));
    let scene = crate::chrome::paint_chrome_root(&mut root, 640.0, 240.0, &theme);
    let ready = Glyph::CheckCircle.primary_char().unwrap().to_string();
    assert!(scene.iter().any(|cmd| matches!(cmd, DrawCommand::Text(text)
        if text.text == ready && text.color == theme.colors.success)));
    assert!(tooltips(&root).iter().any(|tip| tip == "Ready"));
}

#[test]
fn the_line_follows_reports_and_config_without_a_rebuild() {
    let theme = Theme::default();
    let agent = signal(None::<AgentState>);
    let statuses = signal(Rc::new(AgentsConfig::default().statuses));
    let facts: Rc<dyn Fn() -> PaneFacts> = Rc::new(move || {
        PaneFacts::of(
            PaneId(1),
            &ProgramsConfig::default(),
            "shell",
            None,
            Some(&crate::chrome::PanePresentation::immediate(PaneRuntime {
                agent: agent.get(),
                ..Default::default()
            })),
        )
    });
    let cx = LineCx {
        read_head: Rc::new(Default::default),
        facts,
        agent_statuses: statuses,
        agent_session_line: signal(Default::default()),
    };
    let mut root = Flex::column()
        .width(Length::FULL)
        .child(built_in_line("agent", &cx));
    let mut task = Flex::column()
        .width(Length::FULL)
        .child(built_in_line("agent_task", &cx));
    let draw = |root: &mut Flex| {
        crate::chrome::paint_chrome_root(root, 340.0, 240.0, &theme)
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Text(text) => Some(text.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(
        draw(&mut root).is_empty(),
        "non-agent panes have no extra line"
    );
    let mut report = AgentState::new("custom", "My program", AgentStatus::new("reviewing"));
    report.task = Some("Review parser".into());
    agent.set(Some(report));
    let text = draw(&mut root);
    assert!(text.iter().any(|text| text == "My program"), "{text:?}");
    assert!(
        !text.iter().any(|text| text == "Review parser"),
        "the task is a line of its own, `agent_task`: {text:?}"
    );
    let tasks = draw(&mut task);
    assert!(
        tasks.iter().any(|text| text == "Review parser"),
        "the agent_task line says it: {tasks:?}"
    );
    assert!(
        !text.iter().any(|text| text == "reviewing"),
        "the status is not written out"
    );
    assert!(
        tooltips(&root).iter().any(|tip| tip == "reviewing"),
        "the status's words are its icon's tooltip"
    );
    statuses.update(|statuses| {
        Rc::make_mut(statuses).insert(
            "reviewing".into(),
            AgentStatusConfig {
                label: Some("Checking".into()),
                ..Default::default()
            },
        );
    });
    draw(&mut root);
    assert!(
        tooltips(&root).iter().any(|tip| tip == "Checking"),
        "a configured label replaces the status's words in its tooltip"
    );
    agent.set(None);
    assert!(draw(&mut root).is_empty());
    assert!(draw(&mut task).is_empty(), "no agent, no task line");
}

#[test]
fn long_reported_text_stays_inside_a_narrow_sidebar() {
    let theme = Theme::default();
    let mut report = AgentState::new(
        "custom",
        "A very long program name",
        AgentStatus::new("working"),
    );
    report.task = Some("A task title long enough to extend far beyond a narrow sidebar".into());
    let facts: Rc<dyn Fn() -> PaneFacts> = Rc::new(move || {
        PaneFacts::of(
            PaneId(1),
            &ProgramsConfig::default(),
            "shell",
            None,
            Some(&crate::chrome::PanePresentation::immediate(PaneRuntime {
                agent: Some(report.clone()),
                ..Default::default()
            })),
        )
    });
    let line = built_in_line(
        "agent",
        &LineCx {
            read_head: Rc::new(Default::default),
            facts,
            agent_statuses: signal(Rc::new(AgentsConfig::default().statuses)),
            agent_session_line: signal(Default::default()),
        },
    );
    let mut root = Flex::column().width(Length::FULL).child(line);
    for width in [150.0, 240.0, 420.0] {
        let scene = crate::chrome::paint_chrome_root(&mut root, width, 240.0, &theme);
        for command in scene.iter() {
            if let DrawCommand::Text(text) = command {
                assert!(
                    text.rect.loc.x >= 0.0 && text.rect.loc.x < f64::from(width),
                    "text starts outside: {text:?}"
                );
                assert!(
                    text.rect.loc.x + text.rect.size.w <= f64::from(width),
                    "text exceeds its sidebar: {text:?}"
                );
            }
        }
        assert!(root.base().bounds.size.w <= f64::from(width));
    }
}

/// **The model the agent answers with, else its name**, and the session line as
/// `[appearance.sidebar] agent_session_line` says: by default only a title the agent reported that is
/// not the pane's name already; `always` falls back to the pane's name; `never` hides it.
#[test]
fn the_identity_is_the_model_else_the_name_and_the_session_line_follows_its_setting() {
    use heca_config::appearance::AgentSessionLine;
    let theme = Theme::default();
    let agent = signal(Some(AgentState::new(
        "custom",
        "Program",
        AgentStatus::new("working"),
    )));
    let line = signal(AgentSessionLine::Reported);
    let facts: Rc<dyn Fn() -> PaneFacts> = Rc::new(move || {
        PaneFacts::of(
            PaneId(1),
            &ProgramsConfig::default(),
            "shell",
            Some("My pane"),
            Some(&crate::chrome::PanePresentation::immediate(PaneRuntime {
                agent: agent.get(),
                ..Default::default()
            })),
        )
    });
    let cx = LineCx {
        read_head: Rc::new(Default::default),
        facts,
        agent_statuses: signal(Rc::new(AgentsConfig::default().statuses)),
        agent_session_line: line,
    };
    let mut root = Flex::column()
        .width(Length::FULL)
        .child(built_in_line("agent", &cx))
        .child(built_in_line("agent_session", &cx));
    let words = |root: &mut Flex| {
        crate::chrome::paint_chrome_root(root, 480.0, 240.0, &theme)
            .iter()
            .filter_map(|cmd| match cmd {
                DrawCommand::Text(text) => Some(text.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let painted = words(&mut root);
    assert!(
        painted.iter().any(|text| text == "Program"),
        "no model: the name"
    );
    assert!(
        !painted.iter().any(|text| text == "My pane"),
        "no reported title: the pane's name is not repeated"
    );

    agent.update(|agent| {
        let agent = agent.as_mut().unwrap();
        agent.model = Some("Actual model".into());
        agent.session_title = Some("Actual session".into());
    });
    let painted = words(&mut root);
    assert!(
        painted.iter().any(|text| text == "Actual model"),
        "the model, once reported"
    );
    assert!(!painted.iter().any(|text| text == "Program"));
    assert!(painted.iter().any(|text| text == "Actual session"));

    agent.update(|agent| agent.as_mut().unwrap().session_title = Some("My pane".into()));
    assert!(
        !words(&mut root).iter().any(|text| text == "My pane"),
        "a title that is the pane's name is not repeated"
    );

    agent.update(|agent| agent.as_mut().unwrap().session_title = None);
    line.set(AgentSessionLine::Always);
    assert!(
        words(&mut root).iter().any(|text| text == "My pane"),
        "always: the pane's name stands in"
    );
    line.set(AgentSessionLine::Never);
    agent.update(|agent| agent.as_mut().unwrap().session_title = Some("Actual session".into()));
    assert!(
        !words(&mut root).iter().any(|text| text == "Actual session"),
        "never: no session line"
    );
}

#[test]
fn arbitrary_driver_artwork_uses_the_shared_image_widget_and_clears_in_place() {
    use heca_core::agent::AgentIcon;
    use heca_grid_ui::scene::{HostDraw, Scene};
    let theme = Theme::default().with_font_size(22.0);
    let mut report = AgentState::new("external-example", "External", AgentStatus::new("working"));
    report.session_title = Some("Session title".into());
    report.icon = Some(AgentIcon::svg(include_str!(
        "../../../../../heca-renderer/assets/showcase/image.svg"
    )));
    let agent = signal(Some(report));
    let facts: Rc<dyn Fn() -> PaneFacts> = Rc::new(move || {
        PaneFacts::of(
            PaneId(1),
            &ProgramsConfig::default(),
            "shell",
            None,
            Some(&crate::chrome::PanePresentation::immediate(PaneRuntime {
                agent: agent.get(),
                ..Default::default()
            })),
        )
    });
    let cx = LineCx {
        read_head: Rc::new(Default::default),
        facts,
        agent_statuses: signal(Rc::new(AgentsConfig::default().statuses)),
        agent_session_line: signal(Default::default()),
    };
    let mut root = Flex::column()
        .width(Length::FULL)
        .child(built_in_line("agent", &cx))
        .child(built_in_line("agent_session", &cx));
    let images = |scene: &Scene| {
        scene.iter().filter(|cmd| matches!(cmd, DrawCommand::Host(host) if matches!(host.draw, HostDraw::Image { .. }))).count()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let scene = crate::chrome::paint_chrome_root(&mut root, 360.0, 240.0, &theme);
        if images(&scene) == 1 {
            for width in [320.0, 480.0] {
                let scene = crate::chrome::paint_chrome_root(&mut root, width, 240.0, &theme);
                let text = |name| {
                    scene
                        .iter()
                        .find_map(|cmd| match cmd {
                            DrawCommand::Text(text) if text.text == name => Some(text.rect),
                            _ => None,
                        })
                        .unwrap_or_else(|| {
                            panic!("missing complete {name} at {width}px: {scene:?}")
                        })
                };
                let primary = text("External");
                let lightning = heca_grid_ui::widgets::Glyph::Lightning
                    .primary_char()
                    .unwrap()
                    .to_string();
                let status = text(&lightning);
                let session = text("Session title");
                assert!(
                    scene.iter().any(|cmd| matches!(cmd, DrawCommand::Text(text)
                    if text.text == "Session title" && text.color == theme.colors.foreground)),
                    "the session name must keep full foreground contrast"
                );
                let logo = scene
                    .iter()
                    .find_map(|cmd| match cmd {
                        DrawCommand::Host(host) if matches!(host.draw, HostDraw::Image { .. }) => {
                            Some(host.rect)
                        }
                        _ => None,
                    })
                    .unwrap();
                let center_y = |rect: heca_core::layout::Rectangle| rect.loc.y + rect.size.h / 2.0;
                assert!((center_y(logo) - center_y(primary)).abs() <= 1.0);
                assert!((center_y(status) - center_y(primary)).abs() <= 1.0);
                assert!(
                    session.loc.y > primary.loc.y,
                    "the session is the line below"
                );
                // Its own line, aligned like the folder line: the clock, then the title.
                let clock = heca_grid_ui::widgets::Glyph::ClockCounterClockwise
                    .primary_char()
                    .unwrap()
                    .to_string();
                let clock = text(&clock);
                assert!(clock.loc.x < session.loc.x, "the clock is before the title");
                assert!(
                    (center_y(clock) - center_y(session)).abs() <= 1.0,
                    "on one line"
                );
            }
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "driver artwork never reached the shared scene"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    agent.update(|agent| agent.as_mut().unwrap().icon = None);
    let scene = crate::chrome::paint_chrome_root(&mut root, 360.0, 240.0, &theme);
    assert_eq!(images(&scene), 0);
    assert!(
        scene
            .iter()
            .any(|cmd| matches!(cmd, DrawCommand::Text(text) if text.text == "External"))
    );
}

/// How many times the program's glyph (`Glyph::Folder` here) is drawn by a line placed alone.
fn program_glyphs(line: heca_grid_ui::component::Mounted<super::AgentLine>) -> usize {
    use heca_grid_ui::widgets::Glyph;
    let folder = Glyph::Folder.primary_char().unwrap().to_string();
    let mut root = Flex::column().width(Length::FULL).child(line);
    crate::chrome::paint_chrome_root(&mut root, 360.0, 240.0, &Theme::default())
        .iter()
        .filter(|cmd| matches!(cmd, DrawCommand::Text(text) if text.text == folder))
        .count()
}

/// **The program's glyph stands in for a logo, once**: with no logo it is drawn, and with a logo
/// that cannot be drawn it is drawn in the logo's place — never twice.
#[test]
fn the_programs_glyph_stands_in_for_the_logo_once() {
    use super::{AgentLine, AgentLineProps as _};
    use heca_grid_ui::image::ImageSource;
    use heca_grid_ui::widgets::Glyph;
    assert_eq!(
        program_glyphs(AgentLine::new("model", Glyph::Folder)),
        1,
        "no logo"
    );
    let broken = ImageSource::bytes(b"not a picture".to_vec());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    // A picture is loaded off the frame; its failure arrives a moment later.
    loop {
        let drawn =
            program_glyphs(AgentLine::new("model", Glyph::Folder).logo(Some(broken.clone())));
        if drawn == 1 || std::time::Instant::now() > deadline {
            assert_eq!(drawn, 1, "a logo that cannot be drawn");
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// **What the agent says about its work is the line's tooltip**, and it follows the report.
#[test]
fn the_agents_detail_is_the_lines_tooltip_and_follows_it() {
    use super::{AgentLine, AgentLineProps as _};
    use heca_grid_ui::widgets::Glyph;
    let detail = signal("Reading the parser".to_string());
    let mut root = Flex::column()
        .width(Length::FULL)
        .child(AgentLine::new("model", Glyph::Folder).detail(detail));
    crate::chrome::paint_chrome_root(&mut root, 360.0, 240.0, &Theme::default());
    assert!(
        tooltips(&root)
            .iter()
            .any(|tip| tip == "Reading the parser")
    );
    detail.set("Writing tests".into());
    crate::chrome::paint_chrome_root(&mut root, 360.0, 240.0, &Theme::default());
    assert!(
        tooltips(&root).iter().any(|tip| tip == "Writing tests"),
        "{:?}",
        tooltips(&root)
    );
}

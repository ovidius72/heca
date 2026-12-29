"""D20 fixtures run by the syntax gate, including on an empty diff."""

from syntax_components import MAX_LINES, definitions, module_findings, widget_types


def components_in(text, widgets=frozenset(), path=""):
    return [(line, name) for line, name, _ in definitions(text, widgets, path)]


def check_components():
    check_folder_placement()
    two = "\n".join([
        "pub struct Card { base: Base }",
        "impl Component for Card {",
        "    fn base(&self) -> &Base { &self.base }",
        "}",
        "pub(crate) struct PaneRow;",
        "impl PaneRow {",
        "    pub(crate) fn build(self, seams: &Seams) -> Row {",
        "        Row::new()",
        "    }",
        "}",
    ])
    app = "impl Component for AppRow {}\nimpl Builder {\n    fn build(self) -> AppRow {}\n}"
    assert [name for _, name in components_in(app)] == ["AppRow", "Builder"]
    assert [name for _, name in components_in(two, {"Row"})] == ["Card", "PaneRow"], (
        "[one-component-per-module] sees a widget and a component in one file")
    one = "\n".join([
        "pub struct Card { base: Base }",
        "impl Component for Card {",
        "    fn base(&self) -> &Base { &self.base }",
        "}",
        "impl Card {",
        "    fn render(&self) -> Flex { Flex::row() }",
        "}",
        "struct Pending { at: usize }",
        "impl Pending {",
        "    fn next(&self) -> usize { self.at }",
        "}",
    ])
    assert [name for _, name in components_in(one, {"Flex"})] == ["Card"], (
        "[one-component-per-module] leaves one component and its helper types alone")
    two_trees = "\n".join([
        "pub(super) fn title_line(cx: &LineCx) -> Flex {",
        "    Flex::row()",
        "}",
        "fn git_line(cx: &LineCx) -> impl IntoComponent {",
        "    Label::new(\"main\")",
        "}",
        "fn with_actions(row: Flex, actions: &[Action]) -> Flex {",
        "    row",
        "}",
    ])
    widgets = {"Flex", "Label", "IntoComponent"}
    demo = "heca-renderer/examples/showcase/page/picker"
    view = "impl<T: Preset> heca_grid_ui::component::View for Picker<T> {"
    flat = "heca-grid-ui/src/widgets/alert.rs"
    factory = "fn alert() -> Alert { todo!() }"
    assert list(module_findings(flat, factory, {"Alert"}, factory))
    native = "impl Component for Alert {}"
    assert [r for _, r, _ in module_findings(flat, native, widgets)] == ["component-in-own-folder"]
    generic = "impl<\n    T: Into<Vec<String>>,\n> Component for Example<T> {}"
    assert [r for _, r, _ in module_findings(flat, generic, widgets)] == ["component-in-own-folder"]
    home = "heca-grid-ui/src/widgets/alert/mod.rs"
    assert list(module_findings("heca-grid-ui/src/widgets/mod.rs", native, widgets))
    assert not list(module_findings(home, native, widgets))
    parent = {"heca-grid-ui/src/widgets/mod.rs": "pub use alert::Alert;"}
    for target in ("Alert", "super::Alert", "crate::widgets::Alert", "crate::widgets::alert::Alert"):
        pair = f"impl Component for {target} {{}} impl Alert {{ fn build(self) -> Label {{}} }}"
        assert not list(module_findings(home, pair, widgets, sources=parent))
        assert list(module_findings(flat, pair, widgets, pair, sources=parent))
    alias = "use crate::widgets::alert::Alert as Alias; impl Component for Alias {}"
    assert not list(module_findings(home, alias + "impl Alert { fn build(self) -> Label {} }", widgets))
    other = "impl Component for crate::other::Alert {}"
    assert list(module_findings(home, native + other, widgets))
    assert list(module_findings(flat, other, widgets, other))
    nested = "mod inner {\n    impl Component for Alert {}\n}"
    assert [r for _, r, _ in module_findings(flat, nested, widgets)] == ["component-in-own-folder"]
    hidden = '#[cfg(test)]\n' + nested + '\n/* ' + nested + ' */\nconst DOC: &str = r#"' + nested + '"#;'
    assert not list(module_findings(flat, hidden, widgets))
    assert list(module_findings(flat, hidden + "\n" + nested, widgets, hidden))
    assert list(module_findings(flat, native, widgets, nested))
    assert list(module_findings(flat, nested, widgets, nested))
    array = "impl<T: AsRef<[u8; 4]>> Component for Chip<T> {}"
    assert [r for _, r, _ in module_findings(flat, array, widgets)] == ["component-in-own-folder"]
    assert list(module_findings("demo/mod.rs", nested + "\n" + native, widgets))
    assert list(module_findings(flat, native, widgets, native))
    assert list(module_findings(flat, native, widgets, "impl Component for Other {}"))
    limit = view + "\n// line" * (MAX_LINES - len(view.splitlines()))
    within = demo + "/mod.rs"
    assert not list(module_findings(within, limit, widgets))
    beyond = limit + "\n// new"
    assert [r for _, r, _ in module_findings(within, beyond, widgets, limit)] == ["file-length"]
    assert not list(module_findings(within, beyond, widgets, beyond))
    assert not list(module_findings(within, beyond + "\u2028text", widgets, beyond))
    assert list(module_findings(within, nested, widgets))
    growth = beyond + "\n// more"
    assert list(module_findings(within, growth, widgets, beyond, tests=True))
    assert not list(module_findings(within, beyond, widgets, growth))
    outside = "heca/examples/root_view/app/mod.rs"
    pair = native + "\n" + view
    assert [r for _, r, _ in module_findings(outside, pair, widgets)] == ["one-component-per-module"]
    inline = "mod inner { fn one<T: Into<Vec<u8>>>() -> Label {} fn two() -> Label {} }"
    assert [r for _, r, _ in module_findings(flat, inline, widgets)] == [
        "one-component-per-module", "component-in-own-folder"]
    generic_builder = "mod inner { impl<T> Card<T> where T: Clone { fn build(self) -> Label {} } }"
    assert [r for _, r, _ in module_findings(flat, generic_builder, widgets)] == ["component-in-own-folder"]
    assert not components_in("impl Helpers { fn child() -> Label {} }", widgets)
    assert len(components_in(native + "\nimpl self::Alert { fn build(self) -> Label {} }", widgets)) == 1
    for result in ("(impl Component)", "impl Send + Component", "impl Component + Send"):
        assert list(module_findings(flat, "fn title() -> " + result + " {}", {"Component"}))
    for result in ("C + Sized", "Send + C + 'static", "Into<Label> + C", "Into<Option<Label>> + C"):
        source = "use heca_grid_ui::Component as C; fn title() -> impl " + result + " {}"
        assert list(module_findings(flat, source, {"Component"}))
    assert not components_in("fn pane() -> heca_core::layout::Pane {}", {"Pane"})
    assert components_in("use heca_grid_ui::Label as Caption; fn title() -> Caption {}", widgets)
    assert not components_in("fn f() -> crate::layout::Pane {}", {"Pane"}, "heca-core/src/a.rs")
    assert components_in("use heca_grid_ui as ui; fn f() -> ui::Label {}", widgets)
    assert not components_in("use heca_grid_ui::Label as Caption; fn f(l: heca_grid_ui::Label) -> Caption { l }", widgets)
    assert not components_in("use other::View as Page; impl Page for Record {}")
    assert not widget_types("impl foreign::Component for Record {}")
    assert not widget_types("#[other::view] struct Record {}")
    assert widget_types("use heca_grid_ui::component as ui; impl ui::View for Screen {}") == {"Screen"}
    for kind in ("impl Component", "Flex"):
        wrapper = f"fn wrap(child: {kind}) -> {kind} {{ Flex::column().child(child) }}"
        assert components_in(wrapper, widgets | {"Component"})
        modifier = f"fn modify(child: {kind}) -> {kind} {{ child }}"
        assert not components_in(modifier, widgets | {"Component"})
    def builds(body):
        return components_in("fn card(child: Flex, on: bool) -> Flex { " + body + " }", widgets)

    assert builds("match on { true => { child } false => { Flex::row().child(child) } }")
    assert not builds("match on { true => { child.grow(1.) } false => { child } }")
    assert builds("let x = if on { return Flex::row().child(child); } else { 0 }; child")
    assert builds("let mut row = child; if on { row = Flex::column().child(row); } row")
    assert not builds("let mut row = child; if on { row = row.grow(1.); } row")
    assert components_in("fn row() -> ::heca_grid_ui::Flex { todo!() }", widgets)
    assert components_in("impl ::heca_grid_ui::Component for Demo {}")
    assert components_in("impl ::heca_grid_ui::component::View for crate::Demo {}")
    assert builds("let child = Flex::row().child(child); child")
    assert builds("if on { child } else { Flex::column().child(child) }")
    assert not builds("if on { child.grow(1.) } else { child }")
    assert not builds("let child = child.grow(1.); child")
    assert not builds("let styled = if on { child.grow(1.) } else { child }; styled")
    callback = "fn register(build: impl FnOnce(&Cx) -> WidgetModel) -> LayerId {}"
    assert not list(module_findings(flat, callback, widgets | {"WidgetModel"}))
    for builder in ("fn title() -> impl Component {}", "impl Title { fn build(self) -> Label {} }"):
        assert list(module_findings(flat, builder, widgets | {"Component"}))
        assert list(module_findings(flat, builder, widgets | {"Component"}, builder))
    functions = "fn one() -> impl Component {}\nfn two() -> impl Component {}"
    assert [r for _, r, _ in module_findings(outside, functions, widgets | {"Component"})] == [
        "one-component-per-module"]
    assert [r for _, r, _ in module_findings(demo + ".rs", view, widgets)] == ["component-in-own-folder"]
    assert not list(module_findings(demo + "/mod.rs", view, widgets))
    assert [r for _, r, _ in module_findings(demo + "/mod.rs", view + "\n}\nimpl View for RowDemo {", widgets)] == ["one-component-per-module"]
    assert [name for _, name in components_in(two_trees, widgets)] == ["title_line", "git_line"], (
        "[one-component-per-module] sees two tree-building functions, and not a modifier")
    assert components_in("fn title() -> Label {} mod inner { use other::Label; }", widgets)
    assert not components_in("mod inner { use other::Label; fn f() -> Label {} }", widgets)
    assert not components_in("mod inner { use heca_grid_ui::Label as Caption; } fn f() -> Caption {}", widgets)
    assert components_in("fn title() -> Label { use other::Label; }", widgets)
    alias = "use heca_grid_ui::Component as Widget; impl Widget for Card {}"
    assert list(module_findings(flat, alias, widgets))
    assert list(module_findings(flat, alias, widgets, native.replace("Alert", "Card")))
    assert list(module_findings(flat, native.replace("Alert", "Card"), widgets, alias))
    assert list(module_findings(flat, "use heca_grid_ui::{View as Page}; impl Page for Card {}", widgets))


def check_folder_placement():
    """Same component in a flat file, in its module, or under a test-only declaration."""
    widgets = {"Label", "Flex", "Panel", "Overlay", "Component", "WidgetModel", "Terminal"}
    flat = "ui/src/panel/summary.rs"
    home = "ui/src/panel/summary/mod.rs"
    tree = "fn actions() -> Flex { Flex::column().child(Label::new(1)) }"
    assert list(module_findings(flat, "type Tools = Flex; " + tree.replace("-> Flex", "-> Tools"), widgets))
    assert not list(module_findings(flat, "#[cfg(all(test, unix))] " + tree, widgets))
    assert list(module_findings(home, "impl Factory {" + tree + tree.replace("actions", "body") + "}", widgets))
    assert list(module_findings(flat, "impl Factory for Flex { fn build(&self) -> Flex { self.clone().child(Label::new(1)) } }", widgets))
    assert list(module_findings(flat, "trait Primary {" + tree + "}", widgets))
    assert list(module_findings(flat, "fn register() {" + tree + "}", widgets))
    assert list(module_findings(flat, "fn append(row: Flex) -> Flex {let label = Label::new(1); row.child(label)}", widgets))
    adapter = "fn decode(node: &ViewNode, cx: &mut RealizeCx<'_>) -> Result<Flex, Error>"
    for source in (
        "#[view] pub struct Summary;",
        "#[non_exhaustive] #[heca_grid_ui::view] pub struct Summary;",
        "#[heca_grid_ui::view(root)] #[derive(PartialEq)] pub(in crate::page) struct Workspace;",
        "use heca_grid_ui::view as show; #[show] struct Summary;",
        "impl heca::BarItem for Summary {}",
        "use heca::Provider as Dock; impl Dock for Summary {}",
        "fn summary() -> Option<Label> { Some(Label::new(text)) }",
        "fn summary() -> Result<Option<Label>, E> { Ok(Some(Label::new(text))) }",
        "fn summary() -> Box<dyn Component> { Box::new(Label::new(text)) }",
        "fn tagged(row: Flex) -> Flex { row.child(Label::new(text)) }",
        "fn card() -> Result<impl Component, Error> { Ok(Flex::row().child(view)) }",
        "impl Menu { fn line(&self) -> Flex { Flex::column().child(self.name()) } }",
        "use heca_view::build; fn card() -> build::Panel { build::Panel::new().child(title) }",
        "use heca_view::build::HStack; fn list() -> HStack { HStack::new().child(title) }",
        'use heca_view::build; fn list() -> build::VStack { build::VStack::new().gap("2").child(row) }',
        "demo.layer(name).arg(key, kind, true, help).view(move |_| Overlay::new().panel(body));",
        adapter + " { Ok(Flex::row().child(Label::new(extra))) }",
    ):
        assert [rule for _, rule, _ in module_findings(flat, source, widgets, source)] == [
            "component-in-own-folder"], source
        assert not list(module_findings(home, source, widgets)), source
        assert not list(module_findings(flat, source, widgets, tests=True)), source
    for source in (
        "use foreign::Provider; impl Provider for Source {}",
        "impl Ref { fn node(&self) -> Terminal { Terminal::of(self.shared.clone()) } }",
        "impl Factory for Label { fn build(&self) -> Label { self.clone() } }",
        "impl<F: Fn(Point) -> Label> Factory for F { fn build(&self, at: Point) -> Label { self(at) } }",
        "fn cached() -> Option<Label> { value.take() }",
        "fn decorate(label: Label) -> Label { label.bold() }",
        "use heca_view::build::Command; fn cmd() -> Command { Command::new(label, intent) }",
        "demo.layer(name).view(summary::view);",
        "#[test] fn helper() { impl Component for Test {} }",
        "mod tests { #![cfg(test)] impl View for Dummy {} }",
        adapter + " { Ok(Flex::row().child(cx.children(node)?)) }",
    ):
        assert not list(module_findings(flat, source, widgets)), source
    assert not widget_types("impl Provider for Dock {} impl BarItem for Clock {}")

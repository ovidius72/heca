#!/usr/bin/env python3
"""THE SYNTAX, checked on the lines a change adds.

THE SYNTAX (docs/components.md) says every widget and component is one builder expression: parts found by name,
nothing written by hand, no hand wiring. Saying it was not enough — the same breaks came back in
review again and again, each one found by a person. This finds the ones a machine can see, on the
lines a branch adds, so the author hears about it before anyone has to read the diff.

    scripts/syntax-check.py                    # this repo, against main
    scripts/syntax-check.py --base develop     # against another branch
    scripts/syntax-check.py --repo ../another-repo --base develop
    scripts/syntax-check.py --rules            # every rule: what it catches and how to fix it
    scripts/syntax-check.py --all heca heca-grid-ui   # every line of these, not only the added ones

Line rules check additions. D20 also checks whole changed Rust files, including renames.
Every component belongs in its own folder, including those that predate the change.
The merge base only sets the line ceiling for files already over 800 lines.
A deliberate exception says why, on the line itself or in the comment just above it (a reason may
take several lines, but no code line may come between it and the line it excuses):

    let first = row.children[0];  // syntax-ok: the test reads the first cell it just built

Exit 1 when something is found.
"""

import argparse
import functools
import re
import sys
from pathlib import Path

sys.dont_write_bytecode = True  # Checking a worktree must not create files in it.
from syntax_git import (added_lines, baseline_sources, git_paths, merge_base, physical_lines,
                        rust_sources, source_text)
from syntax_rules import COMPONENT_RULES, MULTILINE_RULES, RULES
from syntax_rust import production_code, test_modules
from syntax_hooks import component_methods
from syntax_components import MAX_LINES, MODULE_CHECKS, module_findings, widget_types
from syntax_component_fixtures import check_components

ALLOW_ATTR = re.compile(r"#!?\[allow\(")

# An old name kept beside its new one: old names are removed, never deprecated — callers move.
DEPRECATED = re.compile(r"#\[deprecated\b")

# The layout writing what an author wrote: the parent's facts go to the taffy style the child is laid
# out with (`FromParent` in layout/build.rs), never into the child's own style.
AUTHORED_FIELDS = (
    "width|height|min_width|min_height|max_width|max_height|flex_grow|flex_shrink|flex_basis|"
    "align_self|justify_self|grid_cell|margin|margin_left|margin_right|margin_top|margin_bottom"
)
LAYOUT_REWRITE = re.compile(
    r"(style\.layout\.|\bs\.)(" + AUTHORED_FIELDS + r")\s*=[^=]"
)
LAYOUT_CODE = ("heca-grid-ui/src/layout/",)

# The checks that are not one pattern on one line, each with what it catches and how to fix it —
# the one place their words live, read by the checks and by `--rules`.
OTHER_CHECKS = {
    "deprecated": "an old name kept deprecated — old names are removed, not kept: move every caller "
    "to the new one and delete the old",
    "layout-rewrites-author": "the layout rewrites what the author wrote — apply the parent's facts "
    "to the taffy style the child is laid out with (`FromParent`), never to the child's own style",
    "missing-library-capability": "`{method}` is written by hand in {copies} widgets — a capability "
    "the library is missing: give it one home there (a declaration on `Base`, a builder) so no "
    "widget writes it",
    "allow-without-reason": "a lint silenced with no reason — say why on the line above, or fix what "
    "the lint points at",
    "live-values-door": "the live-values engine as a dependency — depend on `heca-reactive`; only "
    "that crate depends on the engine",
    "local-path": "an absolute path into one person's computer — anything others read uses paths "
    "relative to the repository",
    **MODULE_CHECKS,
    "snapshot-in-keyed": "a value read once inside a keyed list's builders — a kept child is never "
    "made again, so it would show that value for ever: bind to the value it is handed "
    "(`Label::new(move || item.get().name)`)",
}

# A keyed list's call — `BoundChildren::keyed(..)`, `signal.keyed(..)` — and a read that does not
# follow: what the snapshot-in-keyed check looks for inside the call.
KEYED_CALL = re.compile(r"(?<!fn )\bkeyed\s*(?:::\s*<.*?>\s*)?\(")
SNAPSHOT = re.compile(r"\.(get|with)_untracked\s*\(")


def widget_names(sources):
    names = {"WidgetModel", "IntoComponent", "Component", "View"}
    for path, text in sources:
        if "Component" in text or "View" in text or "view" in text:
            types = widget_types(text)
            names.update(types)
            crate = Path(path).parts[0].replace("-", "_")
            names.update(f"{crate}::{name}" for name in types)
    return names


# Anything another person or machine reads must not point into one person's computer.
LOCAL_PATH = re.compile("/" + r"Users/[^/\s\"'`]+/|" + "/" + r"home/[^/\s\"'`]+/")  # split so this line is not a match

ALLOW = re.compile(r"//\s*syntax-ok:\s*\S")

# Rules about names written in code: a string that names a removed thing (a table of retired keys
# that warns a config still using one) is data, not a use of it.
CODE_ONLY = {"removed-name"}


def without_strings(code):
    """`code` with what is inside its string literals left out (the quotes stay)."""
    return re.sub(r'"(?:[^"\\]|\\.)*"', '""', code)


def sees(name, pattern, code):
    """Whether rule `name` finds what it looks for on this line — the one test the check and its
    own self-test both use."""
    return bool(pattern.search(without_strings(code) if name in CODE_ONLY else code))

# A named constant: what `number-in-const` judges, so `number-in-paint` leaves it to that rule.
CONST_LINE = re.compile(r"\s*(pub(\([^)]*\))?\s+)?const\s")


def every_line(repo, roots):
    """`{path: {line number: text}}` for every line of every Rust file git tracks or would track
    under `roots` — what `--all` checks instead of the added lines."""
    found = {}
    listed = git_paths(repo, "ls-files", "--cached", "--others", "--exclude-standard", "--", *roots)
    for path in listed:
        if not path.endswith(".rs"):
            continue
        try:
            text = physical_lines(source_text(Path(repo) / path))
        except OSError:
            continue
        found[path] = {n: t for n, t in enumerate(text, start=1)}
    return found


VIEW_ATTR = re.compile(r"#\[heca_grid_ui::view(?:\(root\))?\]")
FIELD = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?([a-z_][a-z0-9_]*)\s*:\s*(.+?),?\s*$")
# A design-system size: a theme step or a `Length`, never a plain number of pixels.
SIZE_TOKEN = re.compile(
    r"^((Option|LiveValue)<)?(TextToken|Length|Spacing|Space|WidgetSize|TextSize)(?(1)>)$"
)


def view_props(whole):
    """The properties of every `#[heca_grid_ui::view]` struct in a file whose type is a size token.
    A component's property is the value its caller decided — handing it to a builder in `render()`
    is how a `View` is written, not a size carried along by hand. A prop holding a plain number is
    not one of them: it would carry pixels in."""
    props, inside = set(), False
    for n, line in enumerate(whole):
        if VIEW_ATTR.search(line):
            inside = None
        elif inside is None and "struct" in line and "{" in line:
            inside = True
        elif inside is True:
            if line.strip().startswith("}"):
                inside = False
            elif (m := FIELD.match(line)) and SIZE_TOKEN.match(m.group(2).replace(" ", "")):
                props.add(m.group(1))
    return props


def a_views_own_prop(match, props):
    """Whether this size builder (a match of the rule) is handed one of the component's own size
    properties — the argument of this builder, not another one on the same line."""
    arg = match.group(0).split("(", 1)[1].rstrip(")").strip()
    return arg.startswith("self.") and arg[len("self."):] in props


def check(repo, base, roots=None):
    findings = []
    baseline = None if roots else merge_base(repo, base)
    sources = dict(rust_sources(repo))
    existing = dict(baseline_sources(repo, baseline)) if not roots else {}
    tests = test_modules(sources)
    methods = component_methods(sources)
    lines_to_check = every_line(repo, roots) if roots else added_lines(repo, baseline)
    for path, lines in sorted(lines_to_check.items()):
        if path in tests:
            continue
        try:
            source = source_text(Path(repo) / path)
        except OSError:
            source = None
        whole = (physical_lines(production_code(source, keep_literals=True)) if source is not None
                 else numbered(lines))
        code = production_code(source, keep_literals=False) if source is not None else ""
        for name, pattern, why in MULTILINE_RULES:
            for match in pattern.finditer(code):
                first = code.count("\n", 0, match.start()) + 1
                last = code.count("\n", 0, call_end(code, code.index("(", match.start()))) + 1
                if any(n in lines for n in range(first, last + 1)) and not exempt(
                    whole, first, last
                ):
                    findings.append((path, first, name, why, whole[first - 1].strip()))
        keyed = keyed_call_lines(whole)
        props = view_props(whole)
        for n in sorted(lines):
            text = whole[n - 1]
            if not text.strip() or exempt(whole, n):
                continue
            code = text.split("//", 1)[0]
            for name, pattern, why, outside in RULES:
                if path.startswith(outside):
                    continue
                if sees(name, pattern, code):
                    findings.append((path, n, name, why, text.strip()))
            for name, pattern, why, applies in COMPONENT_RULES:
                if name == "number-in-paint" and CONST_LINE.match(code):
                    continue
                if name == "size-from-a-variable":
                    if any(not a_views_own_prop(m, props) for m in pattern.finditer(code)):
                        findings.append((path, n, name, why, text.strip()))
                    continue
                if applies(path) and pattern.search(code):
                    findings.append((path, n, name, why, text.strip()))
            if DEPRECATED.search(code):
                findings.append((path, n, "deprecated", OTHER_CHECKS["deprecated"], text.strip()))
            if path.startswith(LAYOUT_CODE) and LAYOUT_REWRITE.search(code):
                findings.append((path, n, "layout-rewrites-author",
                                 OTHER_CHECKS["layout-rewrites-author"], text.strip()))
            hand = methods.get((path, n))
            if hand:
                method, kind, copies = hand
                what = method if kind == method else f"{method}` that {kind} (`{method}"
                why = OTHER_CHECKS["missing-library-capability"].format(method=what, copies=copies)
                findings.append((path, n, "missing-library-capability", why, text.strip()))
            if ALLOW_ATTR.search(code) and not reason_above(repo, path, n):
                findings.append((path, n, "allow-without-reason",
                                 OTHER_CHECKS["allow-without-reason"], text.strip()))
            if n in keyed and SNAPSHOT.search(code):
                findings.append((path, n, "snapshot-in-keyed", OTHER_CHECKS["snapshot-in-keyed"],
                                 text.strip()))
    widgets = widget_names((p, s) for p, s in sources.items() if p not in tests)
    # A pure rename has no added lines. Check its destination against the same
    # path at the merge base just like any other newly introduced Rust file.
    paths = set(lines_to_check)
    if not roots:
        paths.update(git_paths(repo, "diff", "--name-only", "--diff-filter=ACMRT", baseline,
                               "--", "*.rs"))
        # A change in the parent alone can turn unchanged test helpers into production UI.
        paths.update(test_modules(existing) - tests)
    for path in sorted(paths):
        try:
            source = source_text(Path(repo) / path)
            text = physical_lines(source)
        except OSError:
            continue
        # Component definitions are anchored at module scope. A `#[cfg(test)] mod tests;`
        # declaration near the top does not turn production Views below it into tests.
        test_only = path in tests
        prior = existing.get(path, "")
        # D20 still calls for human agreement before editing historical debt.
        # Report additions even when deletions offset them under the merge-base ceiling.
        if MAX_LINES < len(text) <= len(physical_lines(prior)) and lines_to_check.get(path):
            print(f"{path}:{min(lines_to_check[path])}: [D20 baseline] additions in a file "
                  f"still over {MAX_LINES} lines ({len(text)}). Confirm the split agreement.",
                  file=sys.stderr)
        for line, rule, why in module_findings(path, source, widgets, prior,
                                              tests=test_only, sources=sources):
            findings.append((path, line, rule, why, text[line - 1].strip()))
    for path, lines in sorted(({} if roots else added_lines(repo, baseline, ".")).items()):
        if path.startswith((".planner/", "target")):
            continue
        engine_dependency = path.endswith("Cargo.toml") and not path.startswith("heca-reactive/")
        for n, text in sorted(lines.items()):
            if engine_dependency and re.match(r"\s*floem_reactive\s*=", text):
                findings.append((path, n, "live-values-door", OTHER_CHECKS["live-values-door"],
                                 text.strip()))
            if LOCAL_PATH.search(text) and not exempt(file_lines(repo, path, lines), n):
                findings.append((path, n, "local-path", OTHER_CHECKS["local-path"], text.strip()))
    return findings


def exempt(lines, first, last=None):
    """Whether lines `first` to `last` (from 1; `last` defaults to `first`) of `lines` are excused —
    the one exemption every line rule honours, on one line or across several. The reason is a
    `syntax-ok:` comment on one of those lines, or in the comment block right above the first. It
    may take several lines; a code line between it and the line ends the block, so a reason always
    touches the code it excuses."""
    last = first if last is None else last
    if any(ALLOW.search(line) for line in lines[first - 1:last]):
        return True
    at = first - 2
    while at >= 0 and lines[at].strip().startswith("//"):
        if ALLOW.search(lines[at]):
            return True
        at -= 1
    return False


def numbered(lines):
    """Added lines `{n: text}` as a file's lines, blank where nothing was added — what a check
    reads when the file itself cannot be."""
    return [lines.get(n, "") for n in range(1, max(lines, default=0) + 1)]


def file_lines(repo, path, lines):
    """Every line of `path`, or its added `lines` when the file cannot be read."""
    read = source_lines(repo, path)
    return list(read) if read is not None else numbered(lines)


@functools.lru_cache(maxsize=None)
def source_lines(repo, path):
    """Every line of `path`, read once per run; `None` when it cannot be read."""
    try:
        return tuple(physical_lines(source_text(Path(repo) / path)))
    except OSError:
        return None


def call_end(text, opening):
    """Where the call whose `(` is at `opening` closes — its matching `)`, or the end of `text`
    when it never does. The one walk that tells which lines a call spans."""
    depth = 0
    for at in range(opening, len(text)):
        depth += {"(": 1, ")": -1}.get(text[at], 0)
        if depth == 0:
            return at
    return len(text) - 1


def self_test():
    """The checks' own parts, tried on every run: a rule that has stopped working says so here
    instead of passing everything in silence."""
    two_line_reason = [
        "    // syntax-ok: a kept row's key never changes, so the text it inserts is fixed",
        "    // for its life.",
        "    let text = item.get_untracked();",
    ]
    assert exempt(two_line_reason, 3), "a reason written over two lines excuses the line under it"
    split_by_code = [
        "    // syntax-ok: a reason for something else",
        "    let other = 1;",
        "    let text = item.get_untracked();",
    ]
    assert not exempt(split_by_code, 3), "a code line between a reason and a line ends the reason"
    same_line = ["let first = row.children[0];  // syntax-ok: the test reads the cell it built"]
    assert exempt(same_line, 1), "a reason on the line itself excuses it"
    spanning = [
        "let _ = Tooltip::new(  // syntax-ok: the old form, kept to show it",
        "    content,",
        ");",
    ]
    assert exempt(spanning, 1, 3), "a reason on any line of a span excuses the span"
    assert not exempt(spanning[1:], 1, 2), "a span without a reason is not excused"
    call = [
        "let rows = BoundChildren::keyed::<Item, u32, Row>(",
        "    read,",
        "    |item| item.id,",
        "    |item| Label::new(item.get_untracked().name),",
        ");",
        "let after = item.get_untracked();",
    ]
    inside = keyed_call_lines(call)
    assert 4 in inside, "a read inside a keyed call, turbofish included, is inside it"
    assert 6 not in inside, "a read after the call is not"
    assert not keyed_call_lines(["fn keyed(read: R) -> Self {"]), "the definition is no call"
    view = [
        "#[heca_grid_ui::view]",
        "#[derive(PartialEq)]",
        "pub(crate) struct Gauge {",
        "    text: LiveValue<String>,",
        "    #[optional]",
        "    font_size: Option<TextToken>,",
        "    width: f64,",
        "    gap: LiveValue<Spacing>,",
        "    count: LiveValue<f64>,",
        "}",
        "struct Meter { spacing: Space }",
    ]
    props = view_props(view)
    assert props == {"font_size", "gap"}, f"a view's size-token properties, nothing else: {props}"
    size = dict((n, p) for n, p, _, _ in COMPONENT_RULES)["size-from-a-variable"]
    caught = lambda line: [m for m in size.finditer(line) if not a_views_own_prop(m, props)]
    assert not caught(".font_size(self.font_size)"), "a view hands on its size property"
    assert caught(".width(self.width)"), "a prop holding pixels is still caught"
    assert caught(".gap(self.spacing)"), "a widget's own field is still caught"
    assert caught(".font_size(self.font_size).gap(self.spacing)"), "each builder on a line is judged"
    rule = {name: pattern for name, pattern, _, _ in RULES + COMPONENT_RULES}
    for name, bad, good in [
        ("manual-lifecycle", "card.on_unmount();", "parent.child(card)"),
        ("manual-lifecycle", "card.on_unmount(move |_| unsubscribe())", "card.on_click(handler)"),
        ("manual-lifecycle", "Self::on_mount(self, cx);", "fn on_mount(&self, cx: &MountCx)"),
        ("manual-lifecycle", "self.provider.on_activate(ctx);", "grid.on_activate(move |key| choose(key))"),
        ("manual-lifecycle", "fn on_activate(&mut self, ctx: &heca::ChromeCtx<'_>)", "fn on_activate(mut self, f: impl Fn(&str))"),
        ("manual-lifecycle", "node.on(ViewEvent::Appear, action)", "node.on(ViewEvent::Activate, action)"),
        ("manual-lifecycle", 'node.on("on_unmount", action)', 'node.on("press", action)'),
        ("poll-pinned", "reveal = child.take_reveal();", "pin.reveal(RevealEdge::Above);"),
        ("poll-pinned", "fn scroll_facts(&mut self, facts: ScrollFacts)", "let facts = pin.facts();"),
        ("host-paints-a-widget", "root.paint(&mut cx);", "let scene = page.frame(size, elapsed);"),
        ("host-paints-a-widget", "heca_grid_ui::paint_widget(&ui, &mut cx);", "root.render(App::new());"),
        ("pixels-in-template", 'format!("minmax({least}px, auto)")', '.template_row("auto 1fr auto")'),
        ("pixels-in-template", '.template_column("minmax(12px, 1fr)")', '"a 12 px glyph"'),
        ("pixels-in-template", '.template_row("22px 1fr")', 'f.write_str("expected a length like \\"8px\\"")'),
        ("children-by-hand", "let mut rows: Vec<WidgetModel> = Vec::new();", ".child([top, middle])"),
        ("children-by-hand", "rows.push(WidgetModel::new(bar));", "names.push(name);"),
        ("size-from-a-variable", ".width(region_w)", ".width(Length::FULL)"),
        ("size-from-a-variable", ".gap(self.gap)", ".gap(Spacing::S2)"),
        ("component-takes-the-app", "fn build(state: &AppState) -> Grid", "fn build(cx: &ChromeCtx)"),
        ("removed-name", "let chrome = ChromeConfig::of(state);", "let size = state.window_size();"),
        ("removed-name", "state.left_sidebar_width() > 0.0", "sidebar_on_screen_in(root, region)"),
        ("removed-name", "LayoutOptions { frame_reach: 3.0, ..d }", "frame_reach(style, width)"),
        ("removed-name", "theme.font_size = 20.0;", "let theme = theme.with_font_size(20.0);"),
        ("removed-name", "let font = theme.font_size;", "let font = theme.font_size();"),
        ("removed-name", "ScrollRegion::new().axes(ScrollAxes::Both)", "ScrollRegion::new().both()"),
        ("removed-name", 'DockFrame::new("x").leading(avatar)', 'DockFrame::new("x").header(title)'),
        ("removed-name", "Tile::new().title(name)", "Flex::row().child(name)"),
        ("removed-name", "let words = label.text_signal();", "let words = signal(text); Label::new(words)"),
        ("removed-name", "Label::new(\"x\").align(TextAlign::End)", "Label::new(\"x\").text_align(TextAlign::End)"),
        ("removed-name", "impl LayoutExt for Meter {}", "impl StyleExt for Meter {}"),
        ("removed-name", "if let SignalData::String(t) = a.data {", "Input::new().on_submit(|text| send(text))"),
        ("removed-name", "let font = theme.font_size;", '("widgets.badge.font_size", "what replaced it"),'),
        ("own-style-by-hand", "base.style.layout.gap = Space::Step(Spacing::S3);", ".gap(Spacing::S3)"),
        ("own-style-by-hand", "self.base.style.layout.align = \"center\".into();", "self.align(\"center\")"),
        ("own-style-by-hand", "authored_style.layout.padding = DIALOG_PAD.into();", "self.padding(DIALOG_PAD)"),
        ("own-style-by-hand", "dialog.authored_style.layout.flex_basis = None;", "dialog.basis(Length::Auto)"),
        ("removed-name", "Button::empty().child(row)", "Button::new().child(row)"),
        ("removed-name", "ButtonGroup::new().display(Display::IconOnly)", "ButtonGroup::new().display_mode(DisplayMode::IconOnly)"),
        ("removed-name", ".display(heca_view::ViewDisplay::Full)", ".display_mode(heca_view::ViewDisplayMode::Full)"),
        ("removed-name", "wrap_transparently(&mut base, &child);", "let base = Base::container().contents();"),
        ("removed-name", "base.transparent = true;", "let base = Base::container().contents();"),
        ("removed-name", ".hint_placement(HintPlacement::CenterRight)", ".hint_position(HintPosition::Right)"),
        ("removed-name", "let p = ViewHintPlacement::TopCenter;", "let p = ViewHintPosition::Top;"),
        ("removed-name", ".hint_offset_y(Spacing::S1)", ".hint_offset(Spacing::S0, Spacing::S1)"),
        ("removed-name", "Toggle::new().default_on(true)", "Toggle::new().default_value(true)"),
        ("removed-name", "use heca_grid_ui::widgets::Item;", "use heca_grid_ui::widgets::Row;"),
        ("removed-name", "let body = container().child(rows);", "pub fn container() -> Self {"),
        ("removed-name", "Container::column().child(rows)", ".width(Size::Container(Container::Xl))"),
        ("plain-fill", "cx.rect(self.base.bounds, color, None, 0.0, None);", "cx.fill(self.base.bounds, color);"),
        ("removed-name", "self.base.fill_slot(\"leading\", part);", "self.child_in_slot(\"leading\", part)"),
        ("removed-name", "let part = slot_in(base, name);", "let part = area_slot(base, name);"),
        ("removed-name", "focus.offer_to_overlay(&mut ui, &ev)", "heca_grid_ui::dispatch(&mut ui, &ev)"),
        ("removed-name", "focus.deliver_key(&mut ui, key);", "focus.advance(&mut ui, true);"),
        ("removed-name", "if toggle.is_on() { save(); }", "Toggle::new().on(enabled).on_change(|on| save(on))"),
        ("removed-name", "link.underline_signal().set(true);", "Label::new(\"docs\").underline(hovered)"),
        ("hand-slot", "c.attach(body.base_mut());", "c.attach(self.base_mut().content_mut(None));"),
        ("border-placement", "Some(Border::inside(color, width))", "cx.edge(&self.base, Edge::Theme, color)"),
        ("border-placement", "let line = scene::Border::outside(c, w);", "cx.mark(&self.base, Edge::Selection, c)"),
    ]:
        assert sees(name, rule[name], bad), f"[{name}] sees {bad!r}"
        assert not sees(name, rule[name], good), f"[{name}] leaves {good!r} alone"
    check_components()
    hand_hidden = rule["hidden-by-hand"]
    assert hand_hidden.search("slot.base_mut().set_hidden(true);"), "a part hidden by hand is seen"
    assert not hand_hidden.search("Label::new(t).hidden(move || t.get().is_empty())"), (
        "the builder is not hiding by hand")


def keyed_call_lines(lines):
    """The line numbers (from 1) that lie inside a keyed list's call, its arguments included."""
    text = "\n".join(lines)
    inside = set()
    for call in KEYED_CALL.finditer(text):
        at = call_end(text, call.end() - 1)
        first = text.count("\n", 0, call.start()) + 1
        last = text.count("\n", 0, at) + 1
        inside.update(range(first, last + 1))
    return inside


def print_rules():
    """Every rule: its name, then what it catches and how to fix it."""
    named = [(name, why) for name, _, why, _ in RULES]
    named += [(name, why) for name, _, why in MULTILINE_RULES]
    named += [(name, why) for name, _, why, _ in COMPONENT_RULES]
    named += [(name, why.format(method="<method>", copies="<n>", names="<names>")) for name, why in OTHER_CHECKS.items()]
    for name, why in named:
        print(f"[{name}]\n    {why}")


def reason_above(repo, path, n):
    """Whether the line above line `n` of `path` is a comment saying why."""
    lines = source_lines(repo, path) or ()
    above = lines[n - 2].strip() if 2 <= n <= len(lines) + 1 else ""
    return above.startswith("//")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", default=Path(__file__).resolve().parent.parent)
    parser.add_argument("--base", default="main")
    parser.add_argument("--all", nargs="+", metavar="PATH",
                        help="check every line of the files under these paths, not only the added ones")
    parser.add_argument("--rules", action="store_true",
                        help="print every rule — what it catches and how to fix it — and exit")
    args = parser.parse_args()
    self_test()
    if args.rules:
        print_rules()
        return 0
    findings = check(args.repo, args.base, args.all)
    for path, n, name, why, text in findings:
        print(f"{path}:{n}: [{name}] {why}\n    {text}")
    if findings:
        print(f"\nTHE SYNTAX: {len(findings)} finding(s) to fix (docs/components.md). "
              "`// syntax-ok: <reason>` applies only to line rules. D20 checks whole files.")
        return 1
    print("THE SYNTAX: no blocking findings.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

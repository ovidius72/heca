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

Only added lines count: code that was already there does not block a change that did not touch it.
A deliberate exception says why, on the line itself or in the comment just above it (a reason may
take several lines, but no code line may come between it and the line it excuses):

    let first = row.children[0];  // syntax-ok: the test reads the first cell it just built

Exit 1 when something is found.
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True  # Checking a worktree must not create files in it.
from syntax_rules import COMPONENT_RULES, RULES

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

# A widget's own job, written by every widget: what it holds, how it looks, the input it takes.
# Any other `Component` method written by hand in more than this many widgets is a capability the
# library is missing — the next widget should not have to know to write it.
WIDGET_HOOKS = {"base", "base_mut", "paint", "on_event", "on_event_capture"}
MOST_HAND_COPIES = 3
WIDGETS = "heca-grid-ui/src/widgets/"

# **What an override does, not that it is written.** Some hooks are a widget's own job when they do
# one thing: chrome drawn over its content (`paint_over`), a layout algorithm reading what the
# layout placed (`on_layout`), a widget measuring itself (`remeasure`). Those are not counted. What
# a hook does that many widgets do alike is a capability the library is missing, named here by what
# it does — the first matching pattern names the group; a hook matching none is the widget's own.
# Any other method is counted by its name, as before.
HOOK_KINDS = {
    "paint_over": [],
    "on_layout": [
        (re.compile(r"\bTip::cut_text\b"), "offers its cut text on hover"),
    ],
    "remeasure": [
        (re.compile(r"\bset_hidden\b"), "takes itself out of the layout"),
        (re.compile(r"\bbuilt\b"), "builds its tree once"),
    ],
    "around_children": [
        (re.compile(r"\bpresence\b"), "plays its arrival and exit"),
        (re.compile(r"\bwith_(?:content_color|accent|content_glow)\b"),
         "colours its content from its own state"),
    ],
}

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
    "one-component-per-module": "more than one component or widget in this file ({names}) — "
    "one component per file, in its own module (`<name>/mod.rs` or `<name>.rs`), imported where "
    "it is used; helpers stay in that file or in a module that defines no component",
    "snapshot-in-keyed": "a value read once inside a keyed list's builders — a kept child is never "
    "made again, so it would show that value for ever: bind to the value it is handed "
    "(`Label::new(move || item.get().name)`)",
}

# A keyed list's call — `BoundChildren::keyed(..)`, `signal.keyed(..)` — and a read that does not
# follow: what the snapshot-in-keyed check looks for inside the call.
KEYED_CALL = re.compile(r"(?<!fn )\bkeyed\s*(?:::\s*<.*?>\s*)?\(")
SNAPSHOT = re.compile(r"\.(get|with)_untracked\s*\(")


# Where components and widgets are written: one of them per file.
COMPONENT_HOMES = (
    "heca/src/chrome/", "heca/src/components/", "heca/src/providers/", "heca-grid-ui/src/widgets/",
)
COMPONENT_IMPL = re.compile(r"^impl(?:<[^>]*>)?\s+(?:[\w:]+::)?Component\s+for\s+(\w+)", re.M)
INHERENT_IMPL = re.compile(r"^impl(?:<[^>]*>)?\s+(\w+)(?:<[^>]*>)?\s*\{", re.M)
BUILDS_A_TREE = re.compile(r"^    (?:pub(?:\([\w:]+\))?\s+)?fn (?:build|render)\s*\(\s*&?(?:mut\s+)?self\b",
                           re.M)


# A function at the top of a file that returns a widget: it builds and returns a tree, so it is a
# component (a type with props and a render). One that is also handed a widget of the type it
# returns changes that widget instead, and is not counted here.
TREE_FN = re.compile(
    r"^(?:pub(?:\([\w:]+\))?\s+)?fn (\w+)(?:<[^>]*>)?\(([^)]*)\)\s*->\s*(?:impl\s+)?"
    r"(?:[\w]+::)*(\w+)",
    re.M,
)


def widget_names(repo):
    """Every widget type the library defines (it implements `Component`), and the types any widget
    tree is handed back as."""
    names = set()
    for path in (Path(repo) / "heca-grid-ui/src").rglob("*.rs"):
        names.update(COMPONENT_IMPL.findall(path.read_text(errors="replace")))
    return names | {"WidgetModel", "IntoComponent", "Component"}


def tree_functions(text, widgets):
    """`[(line, name, modifies)]` — every top-level function returning a widget; `modifies` when
    it is handed a widget of the type it returns."""
    found = []
    for fn in TREE_FN.finditer(text):
        name, params, returned = fn.groups()
        if returned not in widgets:
            continue
        modifies = re.search(r":\s*(?:&\s*(?:mut\s+)?)?(?:impl\s+)?(?:[\w]+::)*" + returned + r"\b",
                             params) is not None
        found.append((text.count("\n", 0, fn.start()) + 1, name, modifies))
    return found


def components_in(text, widgets=frozenset()):
    """`[(line, name)]` — every component or widget a file defines, at the line it starts: a type
    that implements `Component`, one whose own `build` / `render` makes its tree, or a top-level
    function that builds and returns one."""
    found = {}
    for line, name, modifies in tree_functions(text, widgets):
        if not modifies:
            found.setdefault(name, line)
    for impl in COMPONENT_IMPL.finditer(text):
        found.setdefault(impl.group(1), text.count("\n", 0, impl.start()) + 1)
    for impl in INHERENT_IMPL.finditer(text):
        depth, end = 1, impl.end()
        while depth and end < len(text):
            depth += {"{": 1, "}": -1}.get(text[end], 0)
            end += 1
        if BUILDS_A_TREE.search(text[impl.end():end]):
            found.setdefault(impl.group(1), text.count("\n", 0, impl.start()) + 1)
    return sorted((line, name) for name, line in found.items())


def block_end(text, start):
    """Where the `{` block opened just before `start` closes."""
    depth, end = 1, start
    while depth and end < len(text):
        depth += {"{": 1, "}": -1}.get(text[end], 0)
        end += 1
    return end


def hook_kind(method, body):
    """What a hand-written `method` does, as the group it is counted in — `None` for a widget's own
    job (see `HOOK_KINDS`); the method's name for a hook not classified."""
    if method not in HOOK_KINDS:
        return method
    return next((kind for pattern, kind in HOOK_KINDS[method] if pattern.search(body)), None)


def component_methods(repo):
    """`{(file, line): (kind, {file, …})}` — every `Component` method written in a widget, at the
    line it starts, with the widgets that write a hook of the same kind."""
    hooks = []
    for path in sorted((Path(repo) / WIDGETS).rglob("*.rs")):
        text = path.read_text(errors="replace")
        rel = str(path.relative_to(repo))
        for start in re.finditer(r"impl(?:<[^>]*>)?\s+Component\s+for\s+\w+[^{]*\{", text):
            end = block_end(text, start.end())
            for method in re.finditer(r"^    fn (\w+)[^{;]*\{", text[start.end():end], re.M):
                at = start.end() + method.end()
                body = text[at:block_end(text, at)]
                line = text.count("\n", 0, start.end() + method.start()) + 1
                kind = hook_kind(method.group(1), body)
                hooks.append((rel, line, method.group(1), kind))
    groups = {}
    for rel, _, method, kind in hooks:
        if kind is not None and method not in WIDGET_HOOKS:
            groups.setdefault((method, kind), set()).add(rel)
    return {(rel, line): (method, kind, groups.get((method, kind), set()))
            for rel, line, method, kind in hooks if kind is not None}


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


def git(repo, *args):
    return subprocess.run(
        ["git", "-C", str(repo), *args], capture_output=True, text=True, check=False
    ).stdout


def added_lines(repo, base, spec="*.rs"):
    """`{path: {line number: text}}` for every line added since `base`, staged or not, plus every
    line of a file git does not track yet. `spec` is the git pathspec of the files looked at."""
    merge_base = git(repo, "merge-base", "HEAD", base).strip()
    diffs = [git(repo, "diff", "-U0", "--no-color", merge_base or base, "--", spec)]
    found = {}
    for diff in diffs:
        path, line = None, 0
        for raw in diff.splitlines():
            if raw.startswith("+++ "):
                path = raw[6:] if raw.startswith("+++ b/") else None
            elif raw.startswith("@@"):
                line = int(re.search(r"\+(\d+)", raw).group(1))
            elif path and raw.startswith("+"):
                found.setdefault(path, {})[line] = raw[1:]
                line += 1
            elif path and not raw.startswith("-"):
                line += 1
    for path in git(repo, "ls-files", "--others", "--exclude-standard", "--", spec).splitlines():
        try:
            text = (Path(repo) / path).read_text(errors="replace").splitlines()
        except (OSError, UnicodeDecodeError):
            continue
        found[path] = {n: t for n, t in enumerate(text, start=1)}
    return found


def is_test_file(path):
    return "/tests/" in path or path.endswith("tests.rs") or path.endswith("_tests.rs") or "/benches/" in path


def declared_for_tests(repo, path):
    """Whether the module that declares this file does it under `#[cfg(test)]` — a test helper
    compiled only into tests (`testing.rs`), whatever it is named."""
    file = Path(repo) / path
    stem = file.stem
    if stem == "mod":
        stem, folder = file.parent.name, file.parent.parent
    else:
        folder = file.parent
    parents = [folder / "mod.rs", folder / "lib.rs", folder / "main.rs", folder.with_suffix(".rs")]
    declared = re.compile(
        r"#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+" + re.escape(stem) + r"\s*;"
    )
    for parent in parents:
        try:
            if declared.search(parent.read_text(errors="replace")):
                return True
        except OSError:
            continue
    return False


def test_module_start(repo, path):
    """The line a file's `#[cfg(test)] mod …` starts at, if it has one — tests sit at the end."""
    try:
        lines = (Path(repo) / path).read_text(errors="replace").splitlines()
    except OSError:
        return None
    for n, text in enumerate(lines, start=1):
        if text.strip() == "#[cfg(test)]":
            following = next((l.strip() for l in lines[n:] if l.strip()), "")
            if following.startswith("mod ") or following.startswith("pub mod "):
                return n
    return None


def every_line(repo, roots):
    """`{path: {line number: text}}` for every line of every Rust file git tracks or would track
    under `roots` — what `--all` checks instead of the added lines."""
    found = {}
    listed = git(repo, "ls-files", "--cached", "--others", "--exclude-standard", "--", *roots)
    for path in listed.splitlines():
        if not path.endswith(".rs"):
            continue
        try:
            text = (Path(repo) / path).read_text(errors="replace").splitlines()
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
    methods = component_methods(repo)
    lines_to_check = every_line(repo, roots) if roots else added_lines(repo, base)
    for path, lines in sorted(lines_to_check.items()):
        if is_test_file(path):
            continue
        tests_from = test_module_start(repo, path)
        try:
            whole = (Path(repo) / path).read_text(errors="replace").splitlines()
        except OSError:
            whole = []
        keyed = keyed_call_lines(whole)
        props = view_props(whole)
        for n, text in sorted(lines.items()):
            if tests_from and n >= tests_from:
                continue
            code = text.split("//", 1)[0] if "//" in text and not ALLOW.search(text) else text
            if ALLOW.search(text) or excused(whole, n) or code.strip().startswith(("///", "//!")):
                continue
            for name, pattern, why, exempt in RULES:
                if path.startswith(exempt):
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
            if path.startswith(WIDGETS) and hand and hand[0] not in WIDGET_HOOKS:
                method, kind, copies = hand
                if len(copies) > MOST_HAND_COPIES:
                    what = method if kind == method else f"{method}` that {kind} (`{method}"
                    why = OTHER_CHECKS["missing-library-capability"].format(
                        method=what, copies=len(copies))
                    findings.append((path, n, "missing-library-capability", why, text.strip()))
            if ALLOW_ATTR.search(code) and not reason_above(repo, path, n):
                findings.append((path, n, "allow-without-reason",
                                 OTHER_CHECKS["allow-without-reason"], text.strip()))
            if n in keyed and SNAPSHOT.search(code):
                findings.append((path, n, "snapshot-in-keyed", OTHER_CHECKS["snapshot-in-keyed"],
                                 text.strip()))
    widgets = widget_names(repo)
    for path in sorted(lines_to_check):
        if (
            not path.startswith(COMPONENT_HOMES)
            or is_test_file(path)
            or declared_for_tests(repo, path)
        ):
            continue
        try:
            text = (Path(repo) / path).read_text(errors="replace").splitlines()
        except OSError:
            continue
        tests_from = test_module_start(repo, path)
        found = components_in("\n".join(text[: tests_from - 1] if tests_from else text), widgets)
        if len(found) > 1:
            line, _ = found[1]
            why = OTHER_CHECKS["one-component-per-module"].format(
                names=", ".join(name for _, name in found))
            findings.append((path, line, "one-component-per-module", why, text[line - 1].strip()))
    for path, lines in sorted(({} if roots else added_lines(repo, base, ".")).items()):
        if path.startswith((".planner/", "target")):
            continue
        engine_dependency = path.endswith("Cargo.toml") and not path.startswith("heca-reactive/")
        for n, text in sorted(lines.items()):
            if engine_dependency and re.match(r"\s*floem_reactive\s*=", text):
                findings.append((path, n, "live-values-door", OTHER_CHECKS["live-values-door"],
                                 text.strip()))
            if LOCAL_PATH.search(text) and not ALLOW.search(text):
                findings.append((path, n, "local-path", OTHER_CHECKS["local-path"], text.strip()))
    return findings


def excused(lines, n):
    """Whether line `n` (from 1) of `lines` is excused: a `syntax-ok:` reason in the comment block
    right above it. The reason may take several lines; a code line between it and the line ends the
    block, so a reason always touches the code it excuses."""
    at = n - 2
    while at >= 0 and lines[at].strip().startswith("//"):
        if ALLOW.search(lines[at]):
            return True
        at -= 1
    return False


def self_test():
    """The checks' own parts, tried on every run: a rule that has stopped working says so here
    instead of passing everything in silence."""
    two_line_reason = [
        "    // syntax-ok: a kept row's key never changes, so the text it inserts is fixed",
        "    // for its life.",
        "    let text = item.get_untracked();",
    ]
    assert excused(two_line_reason, 3), "a reason written over two lines excuses the line under it"
    split_by_code = [
        "    // syntax-ok: a reason for something else",
        "    let other = 1;",
        "    let text = item.get_untracked();",
    ]
    assert not excused(split_by_code, 3), "a code line between a reason and a line ends the reason"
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
        ("removed-name", "Button::empty().child(row)", "Button::new().child(row)"),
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
    assert [name for _, name in components_in(two)] == ["Card", "PaneRow"], (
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
    assert [name for _, name in components_in(one)] == ["Card"], (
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
    assert [name for _, name in components_in(two_trees, widgets)] == ["title_line", "git_line"], (
        "[one-component-per-module] sees two tree-building functions, and not a modifier")
    hand_hidden = rule["hidden-by-hand"]
    assert hand_hidden.search("slot.base_mut().set_hidden(true);"), "a part hidden by hand is seen"
    assert not hand_hidden.search("Label::new(t).hidden(move || t.get().is_empty())"), (
        "the builder is not hiding by hand")


def keyed_call_lines(lines):
    """The line numbers (from 1) that lie inside a keyed list's call, its arguments included."""
    text = "\n".join(lines)
    inside = set()
    for call in KEYED_CALL.finditer(text):
        depth, at = 0, call.end() - 1
        while at < len(text):
            depth += {"(": 1, ")": -1}.get(text[at], 0)
            if depth == 0:
                break
            at += 1
        first = text.count("\n", 0, call.start()) + 1
        last = text.count("\n", 0, at) + 1
        inside.update(range(first, last + 1))
    return inside


def print_rules():
    """Every rule: its name, then what it catches and how to fix it."""
    named = [(name, why) for name, _, why, _ in RULES]
    named += [(name, why) for name, _, why, _ in COMPONENT_RULES]
    named += [(name, why.format(method="<method>", copies="<n>", names="<names>")) for name, why in OTHER_CHECKS.items()]
    for name, why in named:
        print(f"[{name}]\n    {why}")


def reason_above(repo, path, n):
    """Whether the line above line `n` of `path` is a comment saying why."""
    try:
        lines = (Path(repo) / path).read_text(errors="replace").splitlines()
    except OSError:
        return False
    above = lines[n - 2].strip() if n >= 2 else ""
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
        print(f"\nTHE SYNTAX: {len(findings)} line(s) to fix (docs/components.md, THE SYNTAX). A deliberate "
              "exception says why on the line or in the comment just above it: `// syntax-ok: <reason>`.")
        return 1
    print("THE SYNTAX: nothing found in the added lines.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

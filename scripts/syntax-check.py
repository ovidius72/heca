#!/usr/bin/env python3
"""THE SYNTAX, checked on the lines a change adds.

THE SYNTAX (docs/components.md) says every widget and component is one builder expression: parts found by name,
nothing written by hand, no hand wiring. Saying it was not enough — the same breaks came back in
review again and again, each one found by a person. This finds the ones a machine can see, on the
lines a branch adds, so the author hears about it before anyone has to read the diff.

    scripts/syntax-check.py                    # this repo, against main
    scripts/syntax-check.py --base develop     # against another branch
    scripts/syntax-check.py --repo ../another-repo --base develop

Only added lines count: code that was already there does not block a change that did not touch it.
A deliberate exception says why, on the line itself or on the line just above it:

    let first = row.children[0];  // syntax-ok: the test reads the first cell it just built

Exit 1 when something is found.
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

# Where the library builds the machinery the rules point to. Code here is how a builder, a layout
# pass or the reactive system is written, not a use of them.
MACHINERY = (
    "heca-grid-ui/src/builders/",
    "heca-grid-ui/src/component/",
    "heca-grid-ui/src/layout/",
    "heca-grid-ui/src/reactive/",
    "heca-grid-ui/src/scene/",
    "heca-grid-ui/src/style/",
    "heca-grid-ui-macros/",
)

# Where widgets and components are written: the code a number in a constant must not hide in.
UI_CODE = (
    "heca-grid-ui/src/widgets/",
    "heca/src/chrome/",
    "heca/src/components/",
    "heca/src/providers/",
    "heca-view-realize/src/",
    "heca-renderer/examples/",
)

# Where numbers and colours are supposed to live.
THEME = ("heca-theme/",)

# The builders that take a space: in a string a bare number is a step of Tailwind's spacing scale
# (`.gap("2")`), so only an unquoted number is a pixel there.
SPACE_BUILDERS = (
    "gap|row_gap|column_gap|"
    "padding|padding_x|padding_y|padding_top|padding_bottom|padding_left|padding_right|"
    "margin|margin_x|margin_y"
)
SIZE_BUILDERS = (
    "width|height|min_width|min_height|max_width|max_height|" + SPACE_BUILDERS + "|radius|font_size|border_width"
)
OTHER_SIZE_BUILDERS = "width|height|min_width|min_height|max_width|max_height|radius|font_size|border_width"

# A number that is not zero.
NUMBER = r"-?(0*[1-9]\d*(\.\d+)?|0*\.\d*[1-9]\d*)"

RULES = [
    (
        "child-by-position",
        # Any index into `children` — a digit, a named constant or a variable — and `get`, `nth`,
        # `first`, `last`: a named index is still a position, wrong as soon as a part is inserted.
        re.compile(
            r"children\s*\[|children\.(get|get_mut)\(|children\.(first|last)(_mut)?\(\)"
            r"|children\.iter(_mut)?\(\)\.nth\("
        ),
        "a child found by its position — a widget names the parts it holds (`fill_slot` / "
        "`slotted`, or `.area(..)`) and finds them by name; a walk along a recorded path uses "
        "`node_at` / `nodes_on_path` / `child_on_path`",
        MACHINERY,
    ),
    (
        "hand-style",
        # The receiver is another widget: not `self`, and not the widget's own `base` (its own
        # style, set in its constructor or its own methods, is its business).
        re.compile(
            r"(?<![\w.])(?!self\b|base\b)([a-z_][a-z0-9_]*)(\(\))?(\.as_mut\(\))?"
            r"\.(authored_style_mut\(\)|(base_mut\(\)\.)?style\.layout\.\w+\s*=[^=])"
        ),
        "another widget's style written by hand — that widget needs a builder that takes the "
        "value (fixed or changing); if it has none, build it",
        MACHINERY,
    ),
    (
        "hand-wiring",
        re.compile(r"\bcreate_effect\s*\("),
        "an effect that copies one value into another by hand — pass a value that changes to the "
        "widget's builder instead; if the builder does not take one, build that",
        MACHINERY,
    ),
    (
        "number-in-layout",
        re.compile(
            # Zero is not a size but "may shrink to nothing" (`min_width(0.0)`), so it passes.
            # `"1em"` exactly is "as tall as the line of text" — the CSS idiom for an icon in a line —
            # and is not a size someone tuned; any other em is a pixel in disguise.
            r"\.(" + OTHER_SIZE_BUILDERS + r")\(\s*(" + NUMBER + r"|\"(?!1em\")" + NUMBER + r"|Length::Px\(\s*" + NUMBER + r")"
            r"|\.(" + SPACE_BUILDERS + r")\(\s*(" + NUMBER + r"|\"" + NUMBER + r"px\"|Length::Px\(\s*" + NUMBER + r")"
            r"|Length::Px\(\s*" + NUMBER + r"|\"100%\""
        ),
        "a size written as a number — sizes come from the theme (`Spacing::S2`, a size variant, a "
        "theme value) or fill what holds them (`fill_parent()`)",
        MACHINERY + THEME,
    ),
    (
        "colour-by-hand",
        re.compile(r"Color::(rgb|rgba|from_rgb|from_rgba|from_hex)\s*\(|\"#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?\""),
        "a colour written by hand — colours come from the theme",
        MACHINERY + THEME,
    ),
    (
        "write-from-outside",
        re.compile(r"\.(state|nav_state|active_state|\w+_signal)\(\)\s*\.(set|update)\s*\("),
        "a widget's state written from outside — give the widget the value once through its "
        "builder (fixed or live); a value the user changes is the caller's and the widget writes it back",
        MACHINERY,
    ),
    (
        "type-tagged-change",
        # The library's own reaction (`base.on_change`) is the mechanism, not a report.
        re.compile(r"\bSignalData::|(?<!base)\.on_change\s*\("),
        "a change reported through a callback with a type tag — the value belongs to the caller: "
        "give the widget a live value and let it write the change back",
        MACHINERY,
    ),
    (
        "per-frame-step",
        # The widget's own hooks (`advance(&mut self, dt: f32)`, `own_redraw(&self)`), not every
        # function that happens to be called `advance` (a clock, a focus move, a layout motion).
        re.compile(
            r"\bfn\s+advance\s*\(\s*&mut\s+self\s*,\s*_?\w+\s*:\s*f32\s*\)"
            r"|\bfn\s+own_redraw\s*\(\s*&self\s*\)"
        ),
        "per-frame code in a widget — follow values through builders and animate with the "
        "library's service; the per-frame walk is the library's",
        MACHINERY,
    ),
    (
        "manual-render",
        re.compile(r"\bKeyed::new\s*\(|\.on_props\s*(::<[^>]*>)?\s*\(|\.set_props\s*\("),
        "a manual render path — give the component its values once; the library keeps it in step",
        MACHINERY,
    ),
    (
        "per-frame-push",
        re.compile(r"\bselect_key_in_scope\s*\("),
        "state pushed into the tree every frame — the widget follows a live value it was given",
        ("heca-grid-ui/",),
    ),
    (
        "size-by-hand",
        re.compile(
            r"\.(" + SIZE_BUILDERS + r")\(\s*[^)\"]*[\w)\]]\s*[-+*/]\s*[\w(]"
        ),
        "a size computed by hand — sizes are shares and theme steps; the layout engine places "
        "everything",
        MACHINERY + THEME,
    ),
]

# Rules that hold only in some places: a shared component is pure — it receives values; and a
# component beside a surface does not take the whole app (only the surface's controller, its
# `mod.rs`, reads state).
COMPONENT_RULES = [
    (
        "component-reads-state",
        re.compile(r"\b(cx|ctx)\.state\s*\(|\bheca::store\s*\("),
        "a component reading state — it receives values through its properties; only the "
        "surface's controller reads state",
        lambda path: path.startswith("heca/src/components/"),
    ),
    (
        "number-in-const",
        # A size, a glow or a duration given a name is still a number in the code: it belongs to the
        # theme (`[widgets.badge] glow_radius`), where a theme can retune it and no widget repeats it.
        re.compile(
            r"\bconst\s+[A-Z_0-9]+\s*:\s*f(32|64)\s*=\s*(?!-?0[0_]*(\.[0_]*)?\s*;)"
            r"-?\d[\d_]*(\.[\d_]*)?(e-?\d+)?\s*;"
        ),
        "a number hidden in a constant — a widget's measure is a theme value (`metrics().<widget>."
        "<name>`, `widgets.<widget>.<name>` in the theme); a size is a theme step or a share",
        lambda path: path.startswith(UI_CODE),
    ),
    (
        "number-in-paint",
        # A float written in a widget's code is a measure, an intensity, a mix or a duration someone
        # tuned by eye: it belongs to the widget's theme table, where a theme can retune it. Halves,
        # doubles, one, zero and a byte's 255 are arithmetic, not appearance. A named `const` is the
        # rule above's; a tolerance says so with `// syntax-ok:`.
        re.compile(
            r"(?<![\w.])(?!(?:(?:0|1|2|255)\.0+|0\.50*)(?:_?f(?:32|64))?(?![\w.]))\d[\d_]*\.\d[\d_]*(?:e-?\d+)?(?:_?f(?:32|64))?(?![\w.])"
        ),
        "a number tuned by eye in a widget — a measure, an intensity, a mix or a duration is a value "
        "of the widget's theme table (`metrics().<widget>.<name>`); a tolerance says so with "
        "`// syntax-ok: tolerance, not appearance`",
        lambda path: path.startswith("heca-grid-ui/src/widgets/"),
    ),
    (
        "font-scale",
        # A font written as a share of another is a size nobody can retune; a text step is the
        # theme's and follows the user's font. `.font_scale()` with nothing in it reads the size
        # variant's own share, which is the library's.
        re.compile(r"\.font_scale\(\s*[^)\s]"),
        "a font written as a share — name a text step: `.font_size(TextSize::Sm)`",
        lambda path: not path.startswith(MACHINERY),
    ),
    (
        "pixels-by-hand",
        # A measure in pixels given to a builder is the theme's or the user's: a widget names a step
        # or a theme value. A widget writing its own style from what it measured is not a builder
        # call, and the theme, the config chain and the library's machinery build pixels freely.
        re.compile(
            r"\.\w+\(\s*([\w:]+::)?(Token|Space|BorderToken|RadiusToken|TextToken|SizeToken)"
            r"::Px\s*\("
        ),
        "a measure built in pixels — name a step (`Spacing::S2`, `BorderWidth::Thin`) or a theme "
        "value (`Space::theme(\"widgets.<w>.<name>\")`); pixels are the theme's and the user's",
        lambda path: not path.startswith(MACHINERY + THEME + ("heca-config/",)),
    ),
    (
        "component-takes-the-app",
        re.compile(r"&\s*(mut\s+)?(crate::app_state::)?AppState\b"),
        "a component taking the whole app — it receives values; only the surface's controller "
        "(its mod.rs) reads state",
        lambda path: path.startswith(("heca/src/components/", "heca/src/chrome/"))
        and not path.endswith("/mod.rs"),
    ),
]

ALLOW_ATTR = re.compile(r"#!?\[allow\(")

# Anything another person or machine reads must not point into one person's computer.
LOCAL_PATH = re.compile("/" + r"Users/[^/\s\"'`]+/|" + "/" + r"home/[^/\s\"'`]+/")  # split so this line is not a match

ALLOW = re.compile(r"//\s*syntax-ok:\s*\S")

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


def check(repo, base):
    findings = []
    for path, lines in sorted(added_lines(repo, base).items()):
        if is_test_file(path):
            continue
        tests_from = test_module_start(repo, path)
        try:
            whole = (Path(repo) / path).read_text(errors="replace").splitlines()
        except OSError:
            whole = []
        for n, text in sorted(lines.items()):
            if tests_from and n >= tests_from:
                continue
            code = text.split("//", 1)[0] if "//" in text and not ALLOW.search(text) else text
            above = whole[n - 2] if 2 <= n <= len(whole) + 1 else ""
            if ALLOW.search(text) or ALLOW.search(above) or code.strip().startswith(("///", "//!")):
                continue
            for name, pattern, why, exempt in RULES:
                if path.startswith(exempt):
                    continue
                if pattern.search(code):
                    findings.append((path, n, name, why, text.strip()))
            for name, pattern, why, applies in COMPONENT_RULES:
                if name == "number-in-paint" and CONST_LINE.match(code):
                    continue
                if applies(path) and pattern.search(code):
                    findings.append((path, n, name, why, text.strip()))
            if ALLOW_ATTR.search(code) and not reason_above(repo, path, n):
                findings.append((path, n, "allow-without-reason",
                                 "a lint silenced with no reason — say why on the line above, or "
                                 "fix what the lint points at", text.strip()))
    for path, lines in sorted(added_lines(repo, base, ".").items()):
        if path.startswith((".planner/", "target")):
            continue
        for n, text in sorted(lines.items()):
            if LOCAL_PATH.search(text) and not ALLOW.search(text):
                findings.append((path, n, "local-path",
                                 "an absolute path into one person's computer — anything others "
                                 "read uses paths relative to the repository", text.strip()))
    return findings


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
    args = parser.parse_args()
    findings = check(args.repo, args.base)
    for path, n, name, why, text in findings:
        print(f"{path}:{n}: [{name}] {why}\n    {text}")
    if findings:
        print(f"\nTHE SYNTAX: {len(findings)} line(s) to fix (docs/components.md, THE SYNTAX). A deliberate "
              "exception says why on the line or just above it: `// syntax-ok: <reason>`.")
        return 1
    print("THE SYNTAX: nothing found in the added lines.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

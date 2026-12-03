#!/usr/bin/env python3
"""Write the widget tables of docs/design-system.md from the theme's own code.

Every widget measure is declared once, in heca-theme/src/theme/widgets.rs: its name, its type, its
default and the doc line that says what it controls. This reads that file and rewrites the part of
docs/design-system.md between the two markers, so the page lists exactly what the theme holds.

    scripts/design-system.py           # rewrite the tables
    scripts/design-system.py --check   # exit 1 when the page is not what the theme says

Run it after adding, removing or changing a widget measure; a test in heca-theme fails when a
theme key has no entry in the page.
"""

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WIDGETS = ROOT / "heca-theme/src/theme/widgets.rs"
PAGE = ROOT / "docs/design-system.md"
BEGIN = "<!-- widgets:begin — written by scripts/design-system.py; do not edit by hand -->"
END = "<!-- widgets:end -->"

# The steps' default pixels, as the scales declare them (heca-theme/src/theme/tokens.rs and
# spacing.rs). Only used to show a default's size beside its name.
# Tailwind's spacing scale: the Rust name after `S` (`2_5`), or `Px`, and its pixels.
SPACING = {"Px": ("px", 1)}
for n, px in [("0", 0), ("0_5", 2), ("1", 4), ("1_5", 6), ("2", 8), ("2_5", 10), ("3", 12), ("3_5", 14),
              ("4", 16), ("5", 20), ("6", 24), ("7", 28), ("8", 32), ("9", 36), ("10", 40), ("11", 44),
              ("12", 48), ("14", 56), ("16", 64), ("20", 80), ("24", 96), ("28", 112), ("32", 128),
              ("36", 144), ("40", 160), ("44", 176), ("48", 192), ("52", 208), ("56", 224), ("60", 240),
              ("64", 256), ("72", 288), ("80", 320), ("96", 384)]:
    SPACING["S" + n] = (n.replace("_", "."), px)
CONTAINER = {"Xs3": ("3xs", 256), "Xs2": ("2xs", 288), "Xs": ("xs", 320), "Sm": ("sm", 384),
             "Md": ("md", 448), "Lg": ("lg", 512), "Xl": ("xl", 576), "Xl2": ("2xl", 672),
             "Xl3": ("3xl", 768), "Xl4": ("4xl", 896), "Xl5": ("5xl", 1024), "Xl6": ("6xl", 1152),
             "Xl7": ("7xl", 1280)}
BORDER = {"Thin": 1, "Medium": 2, "Thick": 3, "Heavy": 5}
RADIUS = {"Xs": 2, "Sm": 4, "Md": 6, "Lg": 8, "Xl": 12, "Xl2": 16, "Full": None}
MOTION_RS = ROOT / "heca-theme/src/theme/motion.rs"


def motion_steps():
    """The motion scale's default milliseconds, read from `impl Default for MotionScale` — so the
    page shows what the theme ships, never a copy of it."""
    text = MOTION_RS.read_text()
    body = text[text.index("impl Default for MotionScale"):]
    body = body[:body.index("\n}\n")]
    steps = dict(re.findall(r"(\w+): Duration::from_millis\((\d+)\)", body))
    return {name.capitalize(): (name, int(ms)) for name, ms in steps.items()}


MOTION = motion_steps()
TEXT = {"Xs3": 0.5, "Xs2": 0.625, "Xs": 0.75, "Sm": 0.875, "Base": 1.0, "Lg": 1.125, "Xl": 1.25,
        "Xl2": 1.5, "Xl3": 1.875, "Xl4": 2.25, "Xl5": 3.0}
UI_FONT = 16


def num(text):
    """A number written in Rust (`16.0 / 17.0`, `0.3`, `40`), as a short decimal."""
    try:
        value = eval(text.replace("_", ""), {"__builtins__": {}})  # noqa: S307 — digits and / only
    except Exception:  # noqa: BLE001
        return f"`{text}`"
    return f"{value:.3f}".rstrip("0").rstrip(".")


def token(text):
    """One measure's default, said the way a theme file says it, with its size."""
    text = text.strip()
    if m := re.fullmatch(r"(?:Space|SizeToken)::Step\((?:Spacing|Size)::(\w+)\)", text):
        name, px = SPACING[m[1]]
        return f"`\"{name}\"` ({px} px)"
    if m := re.fullmatch(r"SizeToken::Step\(Size::Container\(Container::(\w+)\)\)", text):
        name, px = CONTAINER[m[1]]
        return f"container `{name}` ({px / 16:g}rem, {px} px at 16)"
    if m := re.fullmatch(r"BorderToken::Step\(BorderWidth::(\w+)\)", text):
        return f"`{m[1].lower()}` ({BORDER[m[1]]} px)"
    if m := re.fullmatch(r"RadiusToken::Step\(Radius::(\w+)\)", text):
        name = "2xl" if m[1] == "Xl2" else m[1].lower()
        px = RADIUS[m[1]]
        return f"`{name}`" + (f" ({px} px)" if px is not None else "")
    if m := re.fullmatch(r"TextToken::Step\(TextSize::(\w+)\)", text):
        name = re.sub(r"^(Xl|Xs)(\d)$", lambda n: n[2] + n[1].lower(), m[1]).lower()
        return f"`{name}` ({TEXT[m[1]] * UI_FONT:g} px at 16)"
    if m := re.fullmatch(r"Motion::Step\(Speed::(\w+)\)", text):
        name, ms = MOTION[m[1]]
        return f"`\"{name}\"` ({ms} ms)"
    if m := re.fullmatch(r"Motion::Time\(Duration::from_millis\((\d+)\)\)", text):
        return f"`\"{m[1]}ms\"`"
    if m := re.fullmatch(r"\w+::Em\(([^)]+)\)", text):
        return f"`\"{num(m[1])}em\"` (a share of the widget's own font)"
    if m := re.fullmatch(r"\w+::Px\(([^)]+)\)", text):
        return f"{num(m[1])} px"
    if m := re.fullmatch(r"BySize::each\((.*)\)", text, re.S):
        parts = [p.strip() for p in re.split(r",(?![^()]*\))", m[1]) if p.strip()]
        names = ["caption", "small", "normal", "large", "header"]
        return " · ".join(f"{n} {token(p)}" for n, p in zip(names, parts))
    return num(text)


def kind(ty):
    """What a theme writes for a measure of this type."""
    return {
        "Space": "space step",
        "SizeToken": "size",
        "BorderToken": "line width",
        "RadiusToken": "radius",
        "TextToken": "text step",
        "Em": "share of the font",
        "Motion": "motion",
        "f32": "number",
        "f64": "number",
        "usize": "count",
    }.get(re.sub(r"BySize<(\w+)>", r"\1", ty), ty) + (" per size" if ty.startswith("BySize") else "")


def parse():
    """Each widget group: its name, its doc line, and its fields (name, type, default, doc)."""
    groups = []
    lines = WIDGETS.read_text().splitlines()
    i = lines.index("widget_metrics! {")
    doc = []
    while i < len(lines):
        line = lines[i]
        if m := re.match(r"^    /// (.*)", line):
            doc.append(m[1])
        elif m := re.match(r"^    (\w+): \w+Metrics \{$", line):
            groups.append((m[1], " ".join(doc), []))
            doc = []
        elif m := re.match(r"^        /// ?(.*)", line):
            doc.append(m[1])
        elif m := re.match(r"^        (\w+): ([\w<>]+) = (.*)$", line):
            name, ty, rest = m[1], m[2], m[3]
            depth = rest.count("(") - rest.count(")")
            while depth > 0 or not rest.rstrip().endswith(","):
                i += 1
                rest += " " + lines[i].strip()
                depth = rest.count("(") - rest.count(")")
            groups[-1][2].append((name, ty, rest.rstrip().rstrip(","), " ".join(doc)))
            doc = []
        elif line.strip().startswith("#[") or not line.strip():
            pass
        else:
            doc = []
        i += 1
    return groups


def tables(groups):
    out = [BEGIN, ""]
    for group, gdoc, fields in groups:
        out += [f"### `widgets.{group}`", "", gdoc, "",
                "| key | default | kind | what it controls |", "| --- | --- | --- | --- |"]
        for name, ty, default, doc in fields:
            doc = doc.replace("|", "\\|") or "—"
            out.append(f"| `{name}` | {token(default)} | {kind(ty)} | {doc} |")
        out.append("")
    out.append(END)
    return "\n".join(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    page = PAGE.read_text()
    start, end = page.index(BEGIN), page.index(END) + len(END)
    written = page[:start] + tables(parse()) + page[end:]
    if args.check:
        if written != page:
            print("docs/design-system.md is not what the theme says: run scripts/design-system.py")
            return 1
        return 0
    PAGE.write_text(written)
    return 0


if __name__ == "__main__":
    sys.exit(main())

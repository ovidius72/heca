#!/usr/bin/env python3
"""Write each widget's "Constructors and properties" table in docs/widgets.md from the code.

A widget's builders are declared once, in heca-grid-ui/src/widgets/: each `pub fn` on the widget's own
`impl` block, with the doc comment above it that says what it does. This reads those blocks and
rewrites, under each widget's heading in docs/widgets.md, the part between that widget's two markers,
so the catalog lists exactly the constructors and properties the widget has — never one that was
removed, never without one that was added.

    scripts/widget-props.py           # rewrite the tables
    scripts/widget-props.py --check   # exit 1 when a table is not what the code says

The builders every widget shares (layout, style, events, focus…) are in the catalog's own sections;
these tables list what is particular to each widget.
"""

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WIDGETS = ROOT / "heca-grid-ui/src/widgets"
PAGE = ROOT / "docs/widgets.md"
SUMMARY_LIMIT = 220


def begin(widget):
    return f"<!-- props:{widget} — written by scripts/widget-props.py; do not edit by hand -->"


def end(widget):
    return f"<!-- /props:{widget} -->"


def widget_names():
    """Every `pub struct` declared under widgets/ — the candidates for a table."""
    names = set()
    for path in WIDGETS.rglob("*.rs"):
        names.update(re.findall(r"^pub struct ([A-Z]\w*)", path.read_text(), re.M))
    return names


def impl_blocks(widget):
    """The bodies of the widget's own `impl` blocks (never `impl Trait for Widget`)."""
    pattern = re.compile(rf"^impl(?:<[^>{{]*>)?\s+{widget}(?:<[^>{{]*>)?\s*\{{", re.M)
    for path in sorted(WIDGETS.rglob("*.rs")):
        text = path.read_text()
        cut = text.find("#[cfg(test)]")
        if cut != -1:
            text = text[:cut]
        for start in pattern.finditer(text):
            depth, i = 1, start.end()
            while depth and i < len(text):
                depth += {"{": 1, "}": -1}.get(text[i], 0)
                i += 1
            yield text[start.end():i - 1]


def summary(doc_lines):
    """The doc comment's first paragraph, in one line, without markdown emphasis."""
    paragraph = []
    for line in doc_lines:
        if not line.strip():
            if paragraph:
                break
            continue
        if line.strip().startswith("```"):
            break
        paragraph.append(line.strip())
    text = " ".join(paragraph).replace("**", "")
    # Rustdoc links read as plain names here: [`Item`](super::Item) and [`Surface::new`] → `Item`.
    text = re.sub(r"\[(`[^`]+`)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"\[(`[^`]+`)\]", r"\1", text)
    text = text.replace("|", "\\|")
    if len(text) > SUMMARY_LIMIT:
        cut = text[:SUMMARY_LIMIT]
        stop = max(cut.rfind(". "), cut.rfind("; "))
        text = (cut[: stop + 1] if stop > SUMMARY_LIMIT // 2 else cut.rstrip() + "…").rstrip()
    return text or "—"


def signature(params):
    """`(mut self, tone: impl IntoLive<Option<Tone>>)` said briefly: `(tone)`."""
    names = []
    start = depth = 0
    for i, char in enumerate(params + ","):
        if char in "<([":
            depth += 1
        elif char in ">)]" and not (char == ">" and params[i - 1] == "-"):
            depth -= 1
        elif char == "," and depth == 0:
            part = params[start:i].strip()
            if part and not re.fullmatch(r"(mut\s+)?&?(mut\s+)?self", part):
                names.append(part.split(":")[0].strip().removeprefix("mut "))
            start = i + 1
    return "(" + ", ".join(names) + ")"


def members(widget):
    """`(constructors, properties)`: each a list of `(name(args), summary)` in source order."""
    constructors, properties = [], []
    # Public builders only: a `pub(super)` / `pub(crate)` helper is not something a caller can write.
    fn = re.compile(r"^\s*pub\s+(?:const\s+)?fn\s+(\w+)(?:<[^>]*>)?\s*\(([^)]*)\)\s*->\s*([^{;]+)")
    for body in impl_blocks(widget):
        doc, pending = [], ""
        for line in body.split("\n"):
            stripped = line.strip()
            if pending:
                pending += " " + stripped
                if "{" not in stripped and ";" not in stripped:
                    continue
                line, pending = pending, ""
                stripped = line.strip()
            if stripped.startswith("///"):
                doc.append(stripped[3:].removeprefix(" "))
                continue
            if stripped.startswith("#[") or not stripped:
                continue
            if stripped.startswith("pub ") and " fn " in f" {stripped}" and "{" not in stripped and ";" not in stripped:
                pending = stripped
                continue
            m = fn.match(line)
            if m:
                name, params, returns = m[1], m[2], m[3].strip()
                takes_self = re.match(r"\s*(mut\s+)?self\b", params) is not None
                returns_self = returns.startswith(("Self", widget))
                entry = (f"`{name}{signature(params)}`", summary(doc))
                if returns_self and not takes_self:
                    constructors.append(entry)
                elif returns_self and takes_self:
                    properties.append(entry)
            doc = []
    return constructors, properties


def table(widget):
    constructors, properties = members(widget)
    if not constructors and not properties:
        return None
    lines = [begin(widget), "", "**Constructors and properties** (from the code):", "",
             "| | what it does |", "|---|---|"]
    lines += [f"| {name} | {text} |" for name, text in constructors]
    lines += [f"| `.{name[1:]} | {text} |" for name, text in properties]
    lines += ["", end(widget)]
    return "\n".join(lines)


def section_end(lines, heading):
    """Where the widget's own top section ends: the next heading of any level."""
    for i in range(heading + 1, len(lines)):
        if re.match(r"^#{1,6} ", lines[i]):
            return i
    return len(lines)


def rewrite(page):
    lines = page.split("\n")
    names = widget_names()
    out = page
    for widget in sorted(names):
        generated = table(widget)
        b, e = begin(widget), end(widget)
        if b in out:
            start = out.index(b)
            stop = out.index(e, start) + len(e)
            out = out[:start] + (generated or "") + out[stop:]
            continue
        if generated is None:
            continue
        lines = out.split("\n")
        heading = next((i for i, l in enumerate(lines)
                        if re.match(rf"^#{{2,4}} `?{widget}`?(\s|$|\s—)", l)), None)
        if heading is None:
            continue
        at = section_end(lines, heading)
        while at > heading + 1 and not lines[at - 1].strip():
            at -= 1
        lines[at:at] = ["", generated]
        out = "\n".join(lines)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    page = PAGE.read_text()
    new = rewrite(page)
    if args.check:
        if new != page:
            print("docs/widgets.md: a widget's table differs from its code — run scripts/widget-props.py",
                  file=sys.stderr)
            return 1
        return 0
    PAGE.write_text(new)
    return 0


if __name__ == "__main__":
    sys.exit(main())

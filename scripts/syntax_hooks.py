"""Count repeated Component hooks across the current widget library."""

import re
from collections import defaultdict

from syntax_components import TRAIT_IMPL, ui_symbol
from syntax_rust import block_end, imports_in, module_items, production_code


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


def hook_kind(method, body):
    """What a hand-written `method` does, as the group it is counted in — `None` for a widget's own
    job (see `HOOK_KINDS`); the method's name for a hook not classified."""
    if method not in HOOK_KINDS:
        return method
    return next((kind for pattern, kind in HOOK_KINDS[method] if pattern.search(body)), None)


METHOD = re.compile(r"^[ \t]*fn\s+(\w+)[^{;]*\{", re.M)


def widget_hooks(sources):
    """Use the same masked production source and trait resolution as the placement check."""
    for path, source in sources.items():
        if not path.startswith(WIDGETS):
            continue
        code = production_code(source)
        imports = imports_in(code)

        for impl in module_items(code, TRAIT_IMPL):
            if ui_symbol(impl[1], imports) != "Component":
                continue
            start = code.find("{", impl.end()) + 1
            if not start:
                continue
            end = block_end(code, start)
            for method in METHOD.finditer(code, start, end):
                if method[1] in WIDGET_HOOKS:
                    continue
                stop = block_end(code, method.end())
                kind = hook_kind(method[1], code[method.end():stop])
                if kind is not None:
                    line = code.count("\n", 0, method.start()) + 1
                    yield path, line, method[1], kind


def component_methods(sources):
    """A repeated hook is a finding wherever it was written, including a moved definition."""
    hooks = list(widget_hooks(sources))
    groups = defaultdict(set)
    for path, _, method, kind in hooks:
        groups[method, kind].add(path)
    return {(path, line): (method, kind, len(groups[method, kind]))
            for path, line, method, kind in hooks
            if len(groups[method, kind]) > MOST_HAND_COPIES}

"""D20 detection of native widgets, views and functions that build widget trees."""

import re
from pathlib import PurePosixPath

from syntax_git import physical_lines
from syntax_rust import (block_end, generic_end, imported_path, imports_in, module_items, module_sources,
                         production_code, widget_identity)


TYPE_PATH = r"((?:::)?(?:\w+::)*\w+)"
VIEW_DECL = re.compile(
    r"(?=#\s*\[\s*([\w:]+)\s*(?:\(\s*root\s*\))?\s*\]\s*(?:#\s*\[[^\]]+\]\s*)*"
    r"(?:pub(?:\([^)]*\))?\s+)?struct\s+(\w+))", re.M)
TRAIT_IMPL = re.compile(r"\bimpl\s+" + TYPE_PATH + r"\s+for\s+" + TYPE_PATH)
INHERENT_IMPL = re.compile(r"\bimpl(?:<[^>]*>)?\s+" + TYPE_PATH + r"\s*(?:<[^{};]*>)?\s*(?:where\b[^{};]*)?\{", re.M)
# Match the result of the function itself, skipping any callback parameter lists.
PARAMETERS = r"(?:[^()]|\((?:[^()]|\([^()]*\))*\))*"
RESULT = r"\s*->\s*(?:\(\s*)?(?:impl\s+)?"
BOUND = re.compile(r"([\w:']+)\s*")
PLUS = re.compile(r"\s*\+\s*")
TREE_FN = re.compile(r"\bfn\s+(\w+)\s*(?:<[^>]*>)?\((" + PARAMETERS + r")\)" + RESULT)
WRAPPED = re.compile(r"(?:(?:core|std|alloc)::(?:result|option|boxed)::)?"
                     r"(?:Option|Result|Box|Vec)\s*<\s*(?:(?:impl|dyn)\s+)?")
CONSTRUCTOR = re.compile(TYPE_PATH + r"::(?:new|from|row|column)\s*\(")
CHILD = re.compile(r"\.(?:child|panel|leading|trailing|header|footer|action)\s*\(\s*" + CONSTRUCTOR.pattern)
PARENT = re.compile(TYPE_PATH + r"::new\s*\(" + PARAMETERS + r"\)"
                    + r"(?:\s*\.\w+\s*\(" + PARAMETERS + r"\))*\s*\.child\s*\(")
LAYER = re.compile(r"\.layer\s*\(" + PARAMETERS + r"\)\s*(?:\.arg\s*\(" + PARAMETERS
                   + r"\)\s*)*\.view\s*\(\s*(?:move\s+)?\|")
WIDGET_TRAITS = {"Component", "View"}
CONTROLLER_TRAITS = {"BarItem", "Provider"}


def ui_symbol(spelling, imports):
    """Unqualified UI names and project re-exports, never a foreign trait with the same name."""
    path = imported_path(spelling, imports)
    root, _, name = path.rpartition("::")
    if not root or root.split("::")[0] in {
        "heca_grid_ui", "heca_grid_ui_macros", "heca", "crate", "self", "super",
    }:
        return name
    return None


def declarations(text, imports):
    """Match the trait after resolving its local spelling. Ignore unrelated imports."""
    for match in VIEW_DECL.finditer(text):
        if ui_symbol(match[1], imports) == "view":
            yield match.start(), match[2], "View"
    for match in TRAIT_IMPL.finditer(text):
        trait = ui_symbol(match[1], imports)
        if trait in WIDGET_TRAITS or trait in CONTROLLER_TRAITS:
            yield match.start(), match[2].removeprefix("self::"), trait


def widget_types(text):
    return {name.split("::")[-1] for _, _, body in module_sources(production_code(text))
            for _, name, kind in declarations(body, imports_in(body)) if kind in WIDGET_TRAITS}


ARGUMENT = re.compile(r"\b(\w+)\s*:\s*(?:&\s*(?:mut\s+)?)?(?:impl\s+)?" + TYPE_PATH)


def modifies_input(body, fn, resolve, widget):
    """A same-typed argument can also be the child of a newly built tree."""
    # A trait can forward its receiver or call an injected factory. Only
    # forwarding bare arguments is transparent, never a new child or wrapper.
    args = {name for name, _ in ARGUMENT.findall(fn[2])}
    forward = re.fullmatch(r"(?:return\s+)?self\s*(?:\.\s*clone\s*)?\(([^()]*)\)\s*;?", body.strip())
    if forward and all(value in args for value in parts(forward[1], ",")):
        return True
    inputs = {var for var, arg in ARGUMENT.findall(fn[2]) if resolve(arg) == widget}
    return bool(inputs) and returns_input(body, inputs)


def parts(text, separator):
    """Split statements or match arms without entering a nested block or call."""
    start = depth = 0
    for at, token in enumerate(text):
        if token in "({[":
            depth += 1
        elif token in ")}]":
            depth -= 1
        if depth:
            continue
        if token == separator:
            if text[start:at].strip():
                yield text[start:at].strip()
            start = at + 1
        elif token == "}" and separator == "," and "=>" in text[start:at]:
            # Rust permits a block-valued match arm without a trailing comma.
            if re.match(r".*?=>\s*\{", text[start:at], re.S):
                yield text[start:at + 1].strip()
                start = at + 1
        elif token == "}" and separator == ";" and text[start:].lstrip().startswith("if "):
            # A guard can stand before the result without a semicolon.
            if not text[at + 1:].lstrip().startswith("else"):
                yield text[start:at + 1].strip()
                start = at + 1
    if text[start:].strip():
        yield text[start:].strip()


def returns_input(body, inputs):
    """Follow local rebinding. A conditional is a modifier only on every return path."""
    names = set(inputs)
    statements = list(parts(body, ";"))
    for statement in statements[:-1]:
        # A local initializer can return from this function before it binds a name.
        if not all(derived(value, names) for value in re.findall(r"\breturn\s+([^;}]+)", statement)):
            return False
        binding = re.match(r"(?:let\s+)?(?:mut\s+)?(\w+)\s*(?::[^=]+)?=(?!=|>)\s*(.*)", statement, re.S)
        if binding:
            name, value = binding.groups()
            if derived(value, names):
                names.add(name)
            else:
                names.discard(name)
        elif "{" in statement:
            # A branch may replace a previously derived local without returning it yet.
            for name, value in re.findall(r"\b(\w+)\s*=(?!=|>)\s*([^;}]+)", statement):
                if name in names and not derived(value, names):
                    names.discard(name)
    return bool(statements) and derived(statements[-1], names)


def derived(expression, names):
    value = expression.strip().removeprefix("return ").strip()
    if value.startswith("{"):
        return returns_input(value[1:block_end(value, 1) - 1], names)
    if value.startswith(("if ", "match ")) and "{" in value:
        start = value.index("{") + 1
        end = block_end(value, start)
        body = value[start:end - 1]
        if value.startswith("if "):
            other = value[end:].strip()
            return (other.startswith("else") and returns_input(body, names)
                    and derived(other[4:], names))
        arms = list(parts(body, ","))
        return bool(arms) and all(derived(arm.partition("=>")[2], names) for arm in arms)
    returned = re.match(r"(\w+)\s*(?:\.|$)", value)
    return bool(returned and returned[1] in names)


def result_widget(text, pos, resolve):
    """Resolve each top-level bound, skipping the types inside its generic arguments."""
    while bound := BOUND.match(text, pos):
        widget = resolve(bound[1])
        if widget:
            return widget
        pos = bound.end()
        if text.startswith("<", pos):
            pos = generic_end(text, pos + 1)
        if pos is None or not (plus := PLUS.match(text, pos)):
            break
        pos = plus.end()
    return None


def constructs_tree(fn, body, resolve, widget, require_constructor):
    """A modifier or registry adapter may author a new subtree of its own."""
    if any(resolve(call[1]) for call in CHILD.finditer(body)):
        return True
    for name, kind in re.findall(r"\blet\s+(\w+)\s*=\s*" + CONSTRUCTOR.pattern, body):
        if resolve(kind) and re.search(r"\.child\s*\(\s*" + name + r"\s*\)", body):
            return True
    arguments = {name.rsplit("::", 1)[-1] for _, name in ARGUMENT.findall(fn[2])}
    if {"ViewNode", "RealizeCx"} <= arguments or modifies_input(body, fn, resolve, widget):
        return False
    return not require_constructor or any(resolve(call[1]) for call in CONSTRUCTOR.finditer(body))


def tree_functions(text, resolve, *, methods=False):
    """Keep getters, modifiers and registry decoders distinct from authored trees."""
    for fn in module_items(text, TREE_FN):
        pos = fn.end()
        while wrapper := WRAPPED.match(text, pos):
            pos = wrapper.end()
        if factory := re.compile(r"Fn(?:Once|Mut)?\s*\(" + PARAMETERS + r"\)" + RESULT).match(text, pos):
            pos = factory.end()
        widget = result_widget(text, pos, resolve)
        if not widget:
            continue
        start = text.find("{", fn.end())
        if start < 0 or ";" in text[fn.end():start]:
            continue
        body = text[start + 1:block_end(text, start + 1) - 1]
        # A getter or fallible decoder can also return an existing widget.
        require_constructor = pos != fn.end() or (methods and fn[1] not in {"build", "render"})
        if constructs_tree(fn, body, resolve, widget, require_constructor):
            yield fn


def builders(text, resolve):
    for fn in tree_functions(text, resolve):
        yield fn.start(), fn[1], "function"
    for impl in module_items(text, INHERENT_IMPL):
        body = text[impl.end():block_end(text, impl.end()) - 1]
        for index, method in enumerate(tree_functions(body, resolve, methods=True)):
            owner = impl[1].removeprefix("self::")
            if index:
                yield impl.end() + method.start(), owner + "::" + method[1], "function"
            else:
                yield impl.start(), owner, "builder"
    # Local functions and trait defaults can construct a separate tree too.
    blocks = re.compile(r"\b(?:fn\s+\w+\s*\([^;{}]*?\)|trait\s+\w+|impl\s+[\w:]+\s+for\s+[\w:]+)[^;{}]*\{")
    for block in blocks.finditer(text):
        if re.match(r"impl\s+(?:[\w:]+::)?(?:Component|View|BarItem|Provider)\s+for\b", block[0]):
            continue
        body = text[block.end():block_end(text, block.end()) - 1]
        for method in tree_functions(body, resolve, methods=True):
            yield block.end() + method.start(), method[1], "function"
    # A layer's inline factory is the component. A reference to a named factory
    # is only a registration, checked where that factory is defined.
    for index, layer in enumerate(LAYER.finditer(text), 1):
        yield layer.start(), f"inline layer {index}", "function"


def absolute_target(name, module):
    """Expand a relative Rust module path before following its re-exports."""
    segments = name.removeprefix("self::").split("::")
    if segments[0] == "crate":
        return tuple(segments[1:])
    while segments and segments[0] == "super":
        module = module[:-1]
        segments.pop(0)
    return (*module, *segments)


def exported_target(sources, root, module, name):
    """The named import of a module, as spelled relative to that module."""
    folder = PurePosixPath(*root, *module)
    candidates = ([folder / "mod.rs", folder.with_suffix(".rs")] if module else
                  [folder / "lib.rs", folder / "main.rs"])
    for candidate in candidates:
        if body := sources.get(str(candidate)):
            return imports_in(production_code(body)).get(name)
    return None


def target_identity(name, imports, path, prefix, sources):
    """Normalize an impl target relative to its module, following named re-exports."""
    target = imported_path(name, imports).removeprefix("self::")
    parts = PurePosixPath(path).with_suffix("").parts if path else ()
    if "src" not in parts or "::" not in target:
        return target
    root = parts.index("src") + 1
    module = parts[root:]
    if module and module[-1] in {"mod", "main", "lib"}:
        module = module[:-1]
    home = (*module, *filter(None, prefix.split("::")))
    resolved = absolute_target(target, home)
    seen = set()
    while sources and resolved not in seen and resolved[:-1] != home:
        seen.add(resolved)
        exported = exported_target(sources, parts[:root], resolved[:-1], resolved[-1])
        if not exported:
            break
        resolved = absolute_target(exported, resolved[:-1])
    if resolved[:-1] == home:
        return resolved[-1]
    return "::".join(("crate", *resolved))


def definitions(source, widgets, path, sources=None):
    """Definitions grouped by Rust identity. An inherent builder can belong to a widget."""
    found = {}
    for prefix, offset, text in module_sources(production_code(source)):
        imports = imports_in(text)
        declared = list(declarations(text, imports))
        local = widgets | {name.split("::")[-1] for _, name, kind in declared if kind in WIDGET_TRAITS}
        # Typed parents such as HStack need not have a native type of the same
        # name. The SDK also exports non-widget data (Command, KeyCap, ...).
        parents = {imported_path(parent[1], imports) for parent in PARENT.finditer(text)}

        shadowed = set(re.findall(r"\b(?:struct|enum|union)\s+(\w+)", text))
        shadowed.difference_update(name for _, name, kind in declared if kind in WIDGET_TRAITS)

        def resolve(name):
            if name in shadowed:
                return None
            if sources and imported_path(name, imports).startswith(("super::", "self::", "crate::")):
                resolved = target_identity(name, imports, path, prefix, sources)
                if resolved.startswith("crate::heca_grid_ui::"):
                    return widget_identity(resolved[7:], {}, local, path, parents)
            return widget_identity(name, imports, local, path, parents)

        for start, name, kind in [*declared, *builders(text, resolve)]:
            line = offset + text.count("\n", 0, start) + 1
            if kind != "function":
                name = target_identity(name, imports, path, prefix, sources)
            found.setdefault(prefix + name, (line, bool(prefix)))
    return sorted((line, name, nested) for name, (line, nested) in found.items())


MAX_LINES = 800
MODULE_CHECKS = {
    "one-component-per-module": "more than one component or widget in this file ({names}) — "
    "one component per file, in its own module (`<name>/mod.rs`), imported where "
    "it is used; helpers stay in that file or in a module that defines no component",
    "file-length": "more than 800 lines — split the file by responsibility (D20)",
    "component-in-own-folder": "a component or widget defined outside its own folder — move the "
    "definition to `<name>/mod.rs` (D20)",
}


def module_findings(path, source, widgets, baseline="", *, tests=False, sources=None):
    """Report D20 for the whole module, even when the only change is a rename."""
    limit = max(MAX_LINES, len(physical_lines(baseline)))
    if len(physical_lines(source)) > limit:
        yield limit + 1, "file-length", MODULE_CHECKS["file-length"]
    if tests:
        return
    ordered = definitions(source, widgets, path, sources)
    if len(ordered) > 1:
        yield ordered[1][0], "one-component-per-module", MODULE_CHECKS["one-component-per-module"].format(
            names=", ".join(name for _, name, _ in ordered))
    # A catalog declares modules. An inline module does not have its own folder.
    file = PurePosixPath(path)
    home = file.name == "mod.rs" and file.parent.name not in {"", "src", "widgets", "components"}
    for line, _, nested in ordered:
        if not home or nested:
            yield line, "component-in-own-folder", MODULE_CHECKS["component-in-own-folder"]
            break

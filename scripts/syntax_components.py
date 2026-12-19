"""D20 detection of native widgets, views and functions that build widget trees."""

import re
from pathlib import Path
from syntax_rust import (block_end, generic_end, imported_path, imports_in, module_items, module_sources,
                         production_code, widget_identity)


TYPE_PATH = r"((?:::)?(?:\w+::)*\w+)"
VIEW_DECL = re.compile(
    r"#\[([\w:]+)(?:\(root\))?\]\s*(?:#\[[^\]]+\]\s*)*"
    r"(?:pub(?:\([\w:]+\))?\s+)?struct\s+(\w+)", re.M)
TRAIT_IMPL = re.compile(r"\bimpl\s+" + TYPE_PATH + r"\s+for\s+" + TYPE_PATH)
INHERENT_IMPL = re.compile(r"\bimpl(?:<[^>]*>)?\s+" + TYPE_PATH + r"\s*(?:<[^{};]*>)?\s*(?:where\b[^{};]*)?\{", re.M)
# Match the result of the function itself, skipping any callback parameter lists.
PARAMETERS = r"(?:[^()]|\((?:[^()]|\([^()]*\))*\))*"
RESULT = r"\s*->\s*(?:\(\s*)?(?:impl\s+)?"
BOUND = re.compile(r"([\w:']+)\s*")
PLUS = re.compile(r"\s*\+\s*")
BUILDS_A_TREE = re.compile(
    r"\bfn\s+(?:build|render)\s*\(\s*&?(?:mut\s+)?self\b" + PARAMETERS + r"\)" + RESULT
)
TREE_FN = re.compile(r"\bfn\s+(\w+)\s*(?:<[^>]*>)?\((" + PARAMETERS + r")\)" + RESULT)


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
        if trait in {"Component", "View"}:
            yield match.start(), match[2].removeprefix("self::"), trait


def widget_types(text):
    return {name.split("::")[-1] for _, _, body in module_sources(production_code(text))
            for _, name, _ in declarations(body, imports_in(body))}


ARGUMENT = re.compile(r"\b(\w+)\s*:\s*(?:&\s*(?:mut\s+)?)?(?:impl\s+)?" + TYPE_PATH)


def modifies_input(text, fn, resolve, widget):
    """A same-typed argument can also be the child of a newly built tree."""
    inputs = {var for var, arg in ARGUMENT.findall(fn[2]) if resolve(arg) == widget}
    if not inputs:
        return False
    start = text.find("{", fn.end())
    if start < 0:
        return False
    body = text[start + 1:block_end(text, start + 1) - 1].strip()
    return returns_input(body, inputs)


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


def result_widget(text, fn, resolve):
    """Resolve each top-level bound, skipping the types inside its generic arguments."""
    pos = fn.end()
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


def builders(text, resolve):
    """Accept modifiers while checking functions that construct a new root."""
    for fn in module_items(text, TREE_FN):
        widget = result_widget(text, fn, resolve)
        if widget and not modifies_input(text, fn, resolve, widget):
            yield fn.start(), fn[1], "function"
    for impl in INHERENT_IMPL.finditer(text):
        end = block_end(text, impl.end())
        if any(result_widget(text, m, resolve) for m in BUILDS_A_TREE.finditer(text, impl.end(), end)):
            yield impl.start(), impl[1].removeprefix("self::"), "builder"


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
    folder = Path(*root, *module)
    candidates = ([folder / "mod.rs", folder.with_suffix(".rs")] if module else
                  [folder / "lib.rs", folder / "main.rs"])
    for candidate in candidates:
        if body := sources.get(str(candidate)):
            return imports_in(production_code(body)).get(name)
    return None


def target_identity(name, imports, path, prefix, sources):
    """Normalize an impl target relative to its module, following named re-exports."""
    target = imported_path(name, imports).removeprefix("self::")
    parts = Path(path).with_suffix("").parts if path else ()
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
        local = widgets | {name.split("::")[-1] for _, name, _ in declared}

        def resolve(name):
            return widget_identity(name, imports, local, path)

        for start, name, kind in [*declared, *builders(text, resolve)]:
            line = offset + text.count("\n", 0, start) + 1
            if kind != "function":
                name = target_identity(name, imports, path, prefix, sources)
            found.setdefault(prefix + name, (line, kind, bool(prefix)))
    return found


def components_in(text, widgets=frozenset(), path=""):
    return sorted((line, name) for name, (line, _, _) in definitions(text, widgets, path).items())

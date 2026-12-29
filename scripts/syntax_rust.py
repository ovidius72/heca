"""Rust lexical helpers for the whole-file structural checks in syntax-check.py."""

import posixpath
import re
from pathlib import PurePosixPath


# Leave line numbers intact when discarding text that can contain braces or impl headers.
_LITERAL = re.compile(
    r'//[^\n]*|/\*|(?:br|cr|r)(\#*)".*?"\1|"(?:(?:\\.)|[^"\\])*"|'
    r"'(?:\\.|[^'\n\\])'", re.S
)
_COMMENT = re.compile(r"/\*|\*/")
_CFG = r"cfg\s*\(([^\[\]]*)\)"
_TEST_ITEM = re.compile(r"#(!?)\s*\[\s*(?:test|" + _CFG + r")\s*\]")
_TEST_CRATE = re.compile(r"#!\s*\[\s*" + _CFG + r"\s*\]")
_MODULE_HEADER = (r"((?:#\s*\[[^\]]*\]\s*)*)(?:pub(?:\([^)]*\))?\s*)?"
                  r"\bmod\s+(?:r#)?(\w+)\s*")
_EXTERNAL_MODULE = re.compile(_MODULE_HEADER + ";")
_INLINE_MODULE = re.compile(_MODULE_HEADER + r"\{")
_PATH = re.compile(r'#\s*\[\s*path\s*=\s*\]')


def _requires_test(condition, enabled=True):
    """Can this cfg outcome be excluded when compiling without cfg(test)?"""
    condition = condition.strip().rstrip(",").strip()
    if condition == "test":
        return enabled
    call = re.fullmatch(r"(all|any|not)\s*\((.*)\)", condition, re.S)
    if not call:
        return False
    if call[1] == "not":
        return _requires_test(call[2], not enabled)
    parts = []
    depth = start = 0
    for token in re.finditer(r"[(),]", call[2]):
        if token[0] == "," and not depth:
            parts.append(call[2][start:token.start()])
            start = token.end()
        else:
            depth += (token[0] == "(") - (token[0] == ")")
    parts.append(call[2][start:])
    requires = any if (call[1] == "all") == enabled else all
    return requires(_requires_test(part, enabled) for part in parts if part.strip())


def _without_literals(text):
    start = 0
    while match := _LITERAL.search(text, start):
        yield text[start:match.start()]
        end = match.end()
        if match[0] == "/*":
            depth = 1
            for token in _COMMENT.finditer(text, end):
                depth += 1 if token[0] == "/*" else -1
                if not depth:
                    end = token.end()
                    break
            else:
                end = len(text)
        yield re.sub(r"[^\n]+", lambda m: " " * len(m[0]), text[match.start():end])
        start = end
    yield text[start:]


def masked_source(source):
    """Keep offsets identical to the source when matching Rust syntax around comments."""
    return "".join(_without_literals(source))


def block_end(text, start, delimiters="{}"):
    """Where the block opened just before start closes."""
    depth = 1
    for brace in re.finditer(f"[{re.escape(delimiters)}]", text[start:]):
        depth += 1 if brace[0] == delimiters[0] else -1
        if not depth:
            return start + brace.end()
    return len(text)


def without_attributes(source):
    """Preserve documentation on both sides of a Rust attribute, including multiline ones."""
    masked = masked_source(source)
    start = 0
    parts = []
    for attribute in re.finditer(r"#\s*\[", masked):
        if attribute.start() >= start:
            parts.append(source[start:attribute.start()])
            start = block_end(masked, attribute.end(), "[]")
    parts.append(source[start:])
    return "".join(parts)


def _test_items(text):
    """Ranges of test-only items in a source with comments and literals masked."""
    start = 0
    while test := _TEST_ITEM.search(text, start):
        if test[2] is not None and not _requires_test(test[2]):
            start = test.end()
            continue
        if test[1]:
            # An inner attribute covers the enclosing module. Keep its closing
            # brace, so production siblings retain their scope and line numbers.
            end = block_end(text, test.end())
            yield test.start(), end - 1 if end < len(text) else end
            start = end
            continue
        opening = re.search(r"[;{]", text[test.end():])
        if not opening:
            break
        end = test.end() + opening.end()
        if opening[0] == "{":
            end = block_end(text, end)
        yield test.start(), end
        start = end


def is_test_file(path):
    file = PurePosixPath(path)
    return (file.name == "tests.rs" or file.name.endswith("_tests.rs")
            or bool({"tests", "benches"}.intersection(file.parts[:-1])))


def _module_unit(file):
    return file.parent if file.name == "mod.rs" else file.with_suffix("")


def _declared_path(item, source):
    attr = _PATH.search(item[1])
    if attr:
        offset = item.start()
        literal = re.search(r'"([^"]+)"', source[offset + attr.start():offset + attr.end()])
        if literal:
            return literal[1]
    return None


def _module_declarations(source, masked):
    """External modules with the enclosing inline directories Rust will use."""
    disabled = tuple(_test_items(masked))
    folders = {item.end() - 1: _declared_path(item, source) or item[2]
               for item in _INLINE_MODULE.finditer(masked)}
    for item, scope in scoped_items(masked, _EXTERNAL_MODULE, openings=folders):
        enabled = not any(start <= item.start(2) < end for start, end in disabled)
        yield scope, item[2], _declared_path(item, source), enabled


def _module_children(file, folder, declarations):
    """#[path] changes the lookup directory for this inclusion only."""
    for scope, name, explicit, enabled in declarations:
        if explicit:
            base = folder if scope else file.parent
            path = PurePosixPath(posixpath.normpath(base.joinpath(*scope, explicit)))
            yield _module_unit(path), path.parent, enabled
        else:
            unit = PurePosixPath(posixpath.normpath(folder.joinpath(*scope, name)))
            yield unit, unit, enabled


def _crate_root(file):
    """Cargo builds these source files independently of any mod declarations."""
    if file.name in {"lib.rs", "main.rs"} and file.parent.name == "src":
        return True
    folders = [file.parent]
    if file.name == "main.rs":
        folders.append(file.parent.parent)
    return any(folder.parts[-2:] == ("src", "bin") or folder.name == "examples"
               for folder in folders)


def test_modules(sources):
    """Only exempt modules absent from production in every target that declares them."""
    units, modules, guarded = {}, {}, set()
    for path, source in sources.items():
        file = PurePosixPath(path)
        unit = units[path] = _module_unit(file)
        if "mod" not in source and "#!" not in source:
            continue
        masked = masked_source(source)
        if any(not scope and _requires_test(attr[1]) for attr, scope in scoped_items(masked, _TEST_CRATE)):
            guarded.add(unit)
        if "mod" in masked:
            modules[unit] = file, list(_module_declarations(source, masked))

    # Ordinary modules look for children below their name. Crate roots and
    # explicit files look beside the file. The same file can serve both roles.
    edges = {}
    declared = set()
    for unit, (file, declarations) in modules.items():
        for folder in {unit, file.parent}:
            children = list(_module_children(file, folder, declarations))
            edges[unit, folder] = children
            declared.update(child for child, _, _ in children)

    pending = []
    for path, unit in units.items():
        file = PurePosixPath(path)
        # A fixture may itself be called main.rs or lib.rs. Its incoming
        # declaration still decides which targets compile it.
        root = _crate_root(file)
        if root or (unit not in declared and declared.isdisjoint(unit.parents)):
            folder = file.parent if root or file.stem in {"lib", "main"} else unit
            pending.append((unit, folder, not is_test_file(path)))
    visited, production, tests = set(), set(), set()
    while pending:
        unit, folder, live = pending.pop()
        live = live and unit not in guarded
        if (unit, folder, live) in visited:
            continue
        visited.add((unit, folder, live))
        (production if live else tests).add(unit)
        for child, directory, enabled in edges.get((unit, folder), ()):
            pending.append((child, directory, live and enabled))
    tests.update(guarded)
    tests.difference_update(production)
    return {path for path, unit in units.items()
            if unit not in production and (is_test_file(path) or unit in tests
                                            or not tests.isdisjoint(unit.parents))}


def production_code(source, *, keep_literals=False):
    """Strip test items for both structural checks and line rules, preserving line numbers."""
    masked = masked_source(source)
    code = _without_tests(source if keep_literals else masked, masked)
    return code if keep_literals else _without_parameters(code)


def _without_tests(text, masked):
    parts = []
    start = 0
    for at, end in _test_items(masked):
        parts.append(text[start:at])
        parts.append(" " + "\n" * text.count("\n", at, end))
        start = end
    parts.append(text[start:])
    return "".join(parts)


def _without_parameters(text):
    """Skip balanced impl and function parameters, including array lengths and function types."""
    parts = []
    start = 0
    for header in re.finditer(r"\b(impl|fn\s+\w+)\s*<", text):
        if header.start() < start:
            continue
        end = generic_end(text, header.end())
        if end is not None:
            parts.append(text[start:header.start()] + header[1] + " ")
            parts.append("\n" * text.count("\n", header.start(), end))
            start = end
    parts.append(text[start:])
    return "".join(parts)


_GENERIC_TOKEN = re.compile(r"->|[<>{}]")
_MODULE = re.compile(r"\bmod\s+(?:r#)?(\w+)\s*\{")


def generic_end(text, start):
    """End of a balanced <...> after its opening angle, ignoring arrows and const blocks."""
    depth = 1
    braces = 0
    for token in _GENERIC_TOKEN.finditer(text, start):
        if token[0] == "{":
            braces += 1
        elif token[0] == "}":
            braces -= 1
        elif not braces and token[0] != "->":
            depth += 1 if token[0] == "<" else -1
            if not depth:
                return token.end()
    return None


def scoped_items(text, pattern, *, openings=None):
    """Match file or module items with their inline module path, excluding local functions."""
    if openings is None:
        openings = {m.end() - 1: m[1] for m in _MODULE.finditer(text)}
    braces = iter(re.finditer(r"[{}]", text))
    brace = next(braces, None)
    stack = []
    for item in pattern.finditer(text):
        while brace and brace.start() < item.start():
            if brace[0] == "{":
                stack.append(openings.get(brace.start()))
            elif stack:
                stack.pop()
            brace = next(braces, None)
        if all(stack):
            yield item, tuple(stack)


def module_items(text, pattern):
    for item, _ in scoped_items(text, pattern):
        yield item


def module_sources(text, prefix="", offset=0):
    """Separate inline modules without losing line numbers or sharing their imports."""
    start = 0
    pieces = []
    for module in module_items(text, _MODULE):
        if module.start() < start:
            continue
        end = block_end(text, module.end())
        pieces.append(text[start:module.start()])
        pieces.append("\n" * text.count("\n", module.start(), end))
        yield from module_sources(text[module.end():end - 1], prefix + module[1] + "::",
                                  offset + text.count("\n", 0, module.end()))
        start = end
    pieces.append(text[start:])
    yield prefix, offset, "".join(pieces)


_USE = re.compile(r"\buse\s+([^;]+);")


def imports_in(text):
    """Resolve grouped imports and aliases declared directly in one module."""
    imports = {}
    for statement in module_items(text, _USE):
        prefix, entry = [], []
        tokens = iter(re.findall(r"\w+|[{},*]", statement[1] + ","))
        alias = None
        for token in tokens:
            if token == "{":
                prefix.append(entry)
                entry = []
            elif token in {",", "}"}:
                path = [name for group in prefix for name in group] + entry
                if entry and entry[-1] == "self":
                    path.pop()
                if path and entry and path[-1] != "*" and alias != "_":
                    imports[alias or path[-1]] = "::".join(path)
                entry, alias = [], None
                if token == "}" and prefix:
                    prefix.pop()
            elif token == "as":
                alias = next(tokens, None)
            else:
                entry.append(token)
    for alias in module_items(text, re.compile(r"\btype\s+(\w+)\s*=\s*([\w:]+)\s*;")):
        imports[alias[1]] = imported_path(alias[2], imports)
    return imports


def imported_path(name, imports):
    if name.startswith("::"):
        return name[2:]
    first, sep, rest = name.partition("::")
    return imports.get(first, first) + sep + rest


def widget_identity(spelling, imports, widgets, source, parents):
    """Use one resolution rule for arguments and results, including module aliases."""
    path = imported_path(spelling, imports)
    root, _, name = path.rpartition("::")
    crate = root.split("::")[0]
    if crate in {"self", "super", "crate"}:
        crate = source.split("/")[0].replace("-", "_")
    if root in {"heca_view::build", "build"} and (name in widgets or path in parents):
        return name
    if (crate in {"", "heca_grid_ui"} and name in widgets) or f"{crate}::{name}" in widgets:
        return name
    return None

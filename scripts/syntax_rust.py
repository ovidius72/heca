"""Rust lexical helpers for the whole-file structural checks in syntax-check.py."""

import re


# Leave line numbers intact when discarding text that can contain braces or impl headers.
_LITERAL = re.compile(
    r'//[^\n]*|/\*|(?:br|cr|r)(\#*)".*?"\1|"(?:(?:\\.)|[^"\\])*"|'
    r"'(?:\\.|[^'\n\\])'", re.S
)
_COMMENT = re.compile(r"/\*|\*/")
_TEST_ITEM = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")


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


def block_end(text, start):
    """Where the block opened just before start closes."""
    depth = 1
    for brace in re.finditer(r"[{}]", text[start:]):
        depth += 1 if brace[0] == "{" else -1
        if not depth:
            return start + brace.end()
    return len(text)


def _test_items(text):
    """Ranges of test-only items in a source with comments and literals masked."""
    start = 0
    while test := _TEST_ITEM.search(text, start):
        opening = re.search(r"[;{]", text[test.end():])
        if not opening:
            break
        end = test.end() + opening.end()
        if opening[0] == "{":
            end = block_end(text, end)
        yield test.start(), end
        start = end


def production_code(source, *, keep_literals=False):
    """Strip test items for both structural checks and line rules, preserving line numbers."""
    masked = "".join(_without_literals(source))
    text = source if keep_literals else masked
    parts = []
    start = 0
    for at, end in _test_items(masked):
        parts.append(text[start:at])
        parts.append(" " + "\n" * text.count("\n", at, end))
        start = end
    parts.append(text[start:])
    code = "".join(parts)
    return code if keep_literals else _without_parameters(code)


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
_MODULE = re.compile(r"\bmod\s+(\w+)\s*\{")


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


def module_items(text, pattern):
    """Match items at file or inline-module level, excluding methods and local functions."""
    openings = {m.end() - 1 for m in _MODULE.finditer(text)}
    braces = iter(re.finditer(r"[{}]", text))
    brace = next(braces, None)
    stack = []
    for item in pattern.finditer(text):
        while brace and brace.start() < item.start():
            if brace[0] == "{":
                stack.append(brace.start() in openings)
            elif stack:
                stack.pop()
            brace = next(braces, None)
        if all(stack):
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
    return imports


def imported_path(name, imports):
    if name.startswith("::"):
        return name[2:]
    first, sep, rest = name.partition("::")
    return imports.get(first, first) + sep + rest


def widget_identity(spelling, imports, widgets, source):
    """Use one resolution rule for arguments and results, including module aliases."""
    path = imported_path(spelling, imports)
    root, _, name = path.rpartition("::")
    crate = root.split("::")[0]
    if crate in {"self", "super", "crate"}:
        crate = source.split("/")[0].replace("-", "_")
    if (crate in {"", "heca_grid_ui"} and name in widgets) or f"{crate}::{name}" in widgets:
        return name
    return None

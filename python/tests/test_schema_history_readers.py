"""One reader of the schema history: `schema_history()` (ADR 0020 decision 2).

No code under `scripts/` or `python/` names a `history.json` manifest or the former
`schemas/index.json`, other than `scripts/schema_snapshots.py`, which reads and writes them,
and its own tests. Docstrings may name the files; string literals in code may not.
"""

from __future__ import annotations

import ast
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# The reader itself, the tests of the reader, and this test.
ALLOWED = {
    "scripts/schema_snapshots.py",
    "python/tests/test_schema_versions.py",
    "python/tests/test_schema_history_migration.py",
    "python/tests/test_schema_history_readers.py",
}
# A manifest (`history.json` as a path segment, not `schema-history.json`, the published
# file) or the former single history file.
FORBIDDEN = re.compile(r"(?:^|/)history\.json\b|schemas/index\.json|^index\.json$")


def literals(source: str) -> list[tuple[int, str]]:
    """(line, text) of every string literal of the code, docstrings left out."""
    tree = ast.parse(source)
    docstrings = {
        id(node.body[0].value)
        for node in ast.walk(tree)
        if isinstance(node, ast.Module | ast.ClassDef | ast.FunctionDef | ast.AsyncFunctionDef)
        and node.body
        and isinstance(node.body[0], ast.Expr)
        and isinstance(node.body[0].value, ast.Constant)
    }
    return [
        (node.lineno, node.value)
        for node in ast.walk(tree)
        if isinstance(node, ast.Constant)
        and isinstance(node.value, str)
        and id(node) not in docstrings
    ]


def offending(paths: list[Path], root: Path = ROOT) -> list[str]:
    found = []
    for path in paths:
        rel = path.relative_to(root).as_posix()
        if rel in ALLOWED:
            continue
        for line, text in literals(path.read_text(encoding="utf-8")):
            if FORBIDDEN.search(text):
                found.append(f"{rel}:{line}: {text!r}")
    return sorted(found, key=lambda f: (f.rsplit(":", 2)[0], int(f.split(":")[1])))


def test_no_code_reads_the_history_files_directly() -> None:
    paths = sorted([*(ROOT / "scripts").rglob("*.py"), *(ROOT / "python").rglob("*.py")])
    assert offending(paths) == [], "read the history through schema_history()"


def test_a_direct_read_is_found(tmp_path: Path) -> None:
    module = tmp_path / "scripts" / "probe.py"
    module.parent.mkdir()
    module.write_text(
        '"""Docstrings may name schemas/index.json."""\n'
        'TEXT = open("schemas/tvm.npv/history.json").read()\n'
        'LEGACY = root / "index.json"\n'
        'PUBLISHED = "schema-history.json"\n',
        encoding="utf-8",
    )
    assert offending([module], tmp_path) == [
        "scripts/probe.py:2: 'schemas/tvm.npv/history.json'",
        "scripts/probe.py:3: 'index.json'",
    ]

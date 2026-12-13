"""Shared helpers for the tests of the packages for Claude in `packaging/` (issues #229, #230).

A module with its own name, not `conftest.py`: the test modules import it, and with pytest's
default import mode every `conftest.py` of python/tests is a module named `conftest`, so
`from conftest import ...` would find the one of another folder (python/tests/scripts).
"""

from __future__ import annotations

import importlib.util
import re
from pathlib import Path
from types import ModuleType

ROOT = Path(__file__).resolve().parents[3]
PACKAGING = ROOT / "packaging"


def load_packaging(relative: str, name: str) -> ModuleType:
    """Import `packaging/<relative>` as the module `name`, without running its main."""
    spec = importlib.util.spec_from_file_location(name, PACKAGING / relative)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def cargo_version() -> str:
    """The project version read straight from Cargo.toml, independently of the packaging
    scripts that derive it."""
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'\[workspace\.package\][^\[]*?\nversion = "([^"]+)"', cargo)
    assert match, "no [workspace.package] version in Cargo.toml"
    return match.group(1)

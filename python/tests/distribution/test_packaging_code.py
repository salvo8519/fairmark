"""The code of `packaging/` passes ruff and mypy --strict.

The root lint (`just lint`) covers python/ and scripts/ only, so the packaging scripts are
checked here, with the root ruff settings and `packaging/mypy.ini`. The targets are found on
disk: every subfolder of `packaging/` that holds Python code, checked one at a time because
each has its own scripts (two `build.py` in one mypy run would clash), and every Python file
at the top of `packaging/` (`release_common.py`, `pins.py`).
"""

from __future__ import annotations

import subprocess
import sys

import pytest
from distribution_support import PACKAGING, ROOT

TARGETS = sorted(
    [
        *(d for d in PACKAGING.iterdir() if d.is_dir() and any(d.glob("*.py"))),
        *PACKAGING.glob("*.py"),
    ]
)

assert len(TARGETS) >= 4, TARGETS  # claude-desktop, claude-skill, pins.py, release_common.py


@pytest.mark.parametrize("target", TARGETS, ids=[t.name for t in TARGETS])
@pytest.mark.parametrize("tool", ["ruff-check", "ruff-format", "mypy-strict"])
def test_packaging_code_is_linted_and_typed(target: object, tool: str) -> None:
    path = str(target)
    command = {
        "ruff-check": ["ruff", "check", path],
        "ruff-format": ["ruff", "format", "--check", path],
        "mypy-strict": ["mypy", "--strict", "--config-file", str(PACKAGING / "mypy.ini"), path],
    }[tool]
    done = subprocess.run(
        [sys.executable, "-m", *command], cwd=ROOT, capture_output=True, text=True
    )
    assert done.returncode == 0, done.stdout + done.stderr

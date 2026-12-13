"""Helpers shared by the packaging scripts of ``packaging/``: the project version, the release
tag check and the reproducible zip archive.

Every package for Claude (the Claude Desktop extension, the skill for Claude and the Claude Code
plugin) installs a published Fairmark release or describes one, so everything version-dependent
derives from the single version of the project (``[workspace.package] version`` in Cargo.toml,
read by ``scripts/version.py``), and an archive is built only from the tag of that release.

Third-party dependencies are frozen in time for every package that installs Fairmark from PyPI:
uv considers only the distributions uploaded before the dependency cutoff of the release
(``packaging/release.json``, see ``dependency_cutoff``), so two people with the same package
version install the same third-party code. ``fairmark`` itself is exempted from the cutoff,
because it is uploaded after its release tag is created.

The scripts load this module by adding ``packaging/`` to ``sys.path``; it needs nothing outside
the standard library.
"""

from __future__ import annotations

import importlib.util
import io
import json
import subprocess
import tomllib
import zipfile
from datetime import UTC, datetime
from pathlib import Path
from types import ModuleType

ROOT = Path(__file__).resolve().parents[1]
RELEASE = Path(__file__).resolve().parent / "release.json"
# The package exempted from the dependency cutoff: Fairmark itself, uploaded after its tag.
CUTOFF_EXEMPT = "fairmark"

# A fixed timestamp and mode for every member keep an archive reproducible.
EPOCH = (1980, 1, 1, 0, 0, 0)
MODE = 0o644 << 16


def _version_module() -> ModuleType:
    """``scripts/version.py``, the single source of the project version."""
    spec = importlib.util.spec_from_file_location(
        "fairmark_version", ROOT / "scripts" / "version.py"
    )
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {ROOT / 'scripts' / 'version.py'}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def versions() -> tuple[str, str]:
    """The project version, as in Cargo.toml (``0.1.0-alpha.1``) and in Python form
    (``0.1.0a1``)."""
    version = _version_module()
    current: str = version.current()
    return current, version.pep440(current)


def requires_python() -> str:
    """The Python floor of the published package (``>=3.12``)."""
    with (ROOT / "pyproject.toml").open("rb") as f:
        floor: str = tomllib.load(f)["project"]["requires-python"]
    return floor


def release_problem(what: str) -> str | None:
    """Why this checkout is not the release tag of its version, or None when it is. ``what``
    says what the package takes from the release, with ``{version}`` for the Python version of
    the release, for example ``"The bundle installs fairmark {version} from PyPI"``."""
    version, python_version = versions()
    try:
        tags = subprocess.run(
            ["git", "tag", "--points-at", "HEAD"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.split()
    except (OSError, subprocess.CalledProcessError):
        return "git is not available: cannot check that HEAD is a release tag"
    if f"v{version}" in tags:
        return None
    return (
        f"HEAD is not the release tag v{version}. {what.format(version=python_version)}, "
        "which may not match this commit: build it from the tag"
    )


def tag_date(version: str) -> str | None:
    """The commit date of the release tag ``v<version>`` in UTC (RFC 3339, to the second), or
    None when the tag does not exist."""
    try:
        out = subprocess.run(
            ["git", "log", "-1", "--format=%ct", f"refs/tags/v{version}"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return None
    if not out:
        return None
    return rfc3339(datetime.fromtimestamp(int(out), UTC))


def rfc3339(moment: datetime) -> str:
    return moment.astimezone(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def new_cutoff(version: str) -> str:
    """The dependency cutoff for a new version: the commit date of its release tag when the tag
    exists, otherwise the present moment (``scripts/version.py bump`` runs in the release pull
    request, before the tag). Both precede the upload of the release to PyPI."""
    return tag_date(version) or rfc3339(datetime.now(UTC))


def dependency_cutoff() -> str:
    """The dependency cutoff of the project version, from ``packaging/release.json``. Refused
    when the file records another version: it is stale after a version bump."""
    data = json.loads(RELEASE.read_text(encoding="utf-8"))
    version, _ = versions()
    if data["version"] != version:
        raise ValueError(
            f"packaging/release.json is for version {data['version']}, the project version is "
            f"{version}: run python packaging/pins.py --write"
        )
    cutoff: str = data["exclude_newer"]
    return cutoff


def stored_zip(members: dict[str, bytes]) -> bytes:
    """A zip archive of ``members`` (path inside the archive to content): stored (no
    compression), in name order, with a fixed timestamp and mode, so the bytes depend only on
    the content of the files, not on the zlib version of the machine that builds it."""
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w", compression=zipfile.ZIP_STORED) as archive:
        for name, content in sorted(members.items()):
            info = zipfile.ZipInfo(name, date_time=EPOCH)
            info.compress_type = zipfile.ZIP_STORED
            info.external_attr = MODE
            archive.writestr(info, content)
    return buffer.getvalue()

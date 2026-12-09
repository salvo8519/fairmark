"""Keep every Fairmark package for Claude on the project version and its dependency cutoff.

    uv run --no-project python packaging/pins.py           # check, exit 1 on any drift
    uv run --no-project python packaging/pins.py --write   # rewrite every pinned value

Run it with ``--write`` after ``scripts/version.py bump``; the distribution tests fail until
every value below follows the new version. Three files carry pinned values:

- ``packaging/release.json``: the version it was written for and the dependency cutoff of that
  version (``release_common.new_cutoff``: the commit date of the release tag, or the moment of
  the write when the tag does not exist yet). The Claude Desktop bundle reads the cutoff at
  build time (``[tool.uv] exclude-newer`` of its ``pyproject.toml``).
- ``.claude-plugin/marketplace.json``, the Claude Code plugin marketplace
  (https://code.claude.com/docs/en/plugins/marketplace-reference). Its entry ``fairmark``
  points at ``./skills/fairmark``, a folder without ``plugin.json``, so the entry is the plugin
  manifest (https://code.claude.com/docs/en/plugins/manifest-reference). Pinned: the entry
  ``version`` (Cargo form, which keeps installed copies on it until it changes) and the
  arguments of the server, ``uvx`` with the cutoff and the exact ``fairmark[mcp]`` release.
- ``skills/fairmark/SKILL.md``: the release the skill installs with ``pip``.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import release_common  # noqa: E402  (packaging/release_common.py)

ROOT = release_common.ROOT
MARKETPLACE = ROOT / ".claude-plugin" / "marketplace.json"
SKILL = ROOT / "skills" / "fairmark" / "SKILL.md"
PLUGIN = "fairmark"
SERVER = "fairmark"
# The release the skill installs: pip install "fairmark==<version>".
SKILL_PIN = re.compile(r'"fairmark==[^"]*"')


def load(path: Path = MARKETPLACE) -> dict[str, Any]:
    data: dict[str, Any] = json.loads(path.read_text(encoding="utf-8"))
    return data


def dump(data: dict[str, Any]) -> str:
    return json.dumps(data, indent=2, ensure_ascii=False) + "\n"


def entry(data: dict[str, Any]) -> dict[str, Any]:
    """The marketplace entry of the Fairmark plugin."""
    found: list[dict[str, Any]] = [p for p in data["plugins"] if p["name"] == PLUGIN]
    if len(found) != 1:
        raise ValueError(f"the marketplace must list the plugin {PLUGIN!r} exactly once")
    return found[0]


def server_args(python_version: str, cutoff: str) -> list[str]:
    """The arguments of ``uvx`` that start the Fairmark server of the plugin: dependencies
    uploaded before the cutoff, Fairmark itself exempted, the exact release, and the number
    format option of the plugin."""
    return [
        "--exclude-newer",
        cutoff,
        "--exclude-newer-package",
        f"{release_common.CUTOFF_EXEMPT}=false",
        "--from",
        f"fairmark[mcp]=={python_version}",
        "fairmark-mcp",
        "--number-format",
        "${user_config.number_format}",
    ]


def synced_marketplace(data: dict[str, Any], cutoff: str) -> dict[str, Any]:
    """``data`` with the plugin version and the server arguments of the project version."""
    version, python_version = release_common.versions()
    out: dict[str, Any] = json.loads(json.dumps(data))
    entry(out)["version"] = version
    entry(out)["mcpServers"][SERVER]["args"] = server_args(python_version, cutoff)
    return out


def synced_skill(text: str) -> str:
    """``SKILL.md`` with every ``pip install`` pin on the project version."""
    _, python_version = release_common.versions()
    if not SKILL_PIN.search(text):
        raise ValueError('SKILL.md must install the release as "fairmark==<version>"')
    return SKILL_PIN.sub(f'"fairmark=={python_version}"', text)


def problems() -> list[str]:
    """Every pinned value that does not follow the project version."""
    try:
        cutoff = release_common.dependency_cutoff()
    except ValueError as err:
        return [str(err)]
    found = []
    data = load()
    if dump(data) != dump(synced_marketplace(data, cutoff)):
        want = entry(synced_marketplace(data, cutoff))
        found.append(
            f"{MARKETPLACE.relative_to(ROOT)}: the plugin must have version {want['version']!r} "
            f"and server arguments {want['mcpServers'][SERVER]['args']}"
        )
    text = SKILL.read_text(encoding="utf-8")
    if text != synced_skill(text):
        _, python_version = release_common.versions()
        found.append(
            f'{SKILL.relative_to(ROOT)}: must install "fairmark=={python_version}" everywhere'
        )
    return found


def write() -> None:
    """Rewrite every pinned value; the cutoff only when the version changed."""
    version, _ = release_common.versions()
    release = json.loads(release_common.RELEASE.read_text(encoding="utf-8"))
    if release["version"] != version:
        release = {"version": version, "exclude_newer": release_common.new_cutoff(version)}
        release_common.RELEASE.write_text(dump(release), encoding="utf-8")
    cutoff = release_common.dependency_cutoff()
    MARKETPLACE.write_text(dump(synced_marketplace(load(), cutoff)), encoding="utf-8")
    SKILL.write_text(synced_skill(SKILL.read_text(encoding="utf-8")), encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n")[0])
    parser.add_argument("--write", action="store_true", help="rewrite every pinned value")
    args = parser.parse_args(argv)
    try:
        if args.write:
            write()
            return 0
        found = problems()
    except (ValueError, KeyError) as err:
        print(f"error: {err}", file=sys.stderr)
        return 1
    for problem in found:
        print(f"error: {problem}", file=sys.stderr)
    if found:
        print("Run: python packaging/pins.py --write", file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())

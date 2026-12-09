"""Keep the Claude Code plugin of Fairmark on the project version.

    uv run --no-project python packaging/claude-code/plugin.py           # check, exit 1 on drift
    uv run --no-project python packaging/claude-code/plugin.py --write   # rewrite the version

The repository is a Claude Code plugin marketplace: ``.claude-plugin/marketplace.json`` at its
root lists one plugin, ``fairmark``, whose source is the skill folder ``skills/fairmark/``. The
folder holds no ``plugin.json``, so the marketplace entry is the plugin manifest: it declares
the Fairmark MCP server, run with ``uvx`` from the ``fairmark[mcp]`` release on PyPI, and the
number format option. Specification: https://code.claude.com/docs/en/plugins/marketplace-reference
and https://code.claude.com/docs/en/plugins/manifest-reference.

Two values derive from the single version of the project (``scripts/version.py``): the entry
``version`` (Cargo form, ``0.1.0-alpha.1``), which keeps installed copies on that version until
it changes, and the exact ``fairmark[mcp]`` pin of the server (Python form, ``0.1.0a1``). After
``scripts/version.py bump``, run this script with ``--write``; the distribution tests fail until
both values follow the new version.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import release_common  # noqa: E402  (packaging/release_common.py)

ROOT = release_common.ROOT
MARKETPLACE = ROOT / ".claude-plugin" / "marketplace.json"
PLUGIN = "fairmark"
SERVER = "fairmark"
PACKAGE = "fairmark[mcp]"


def load(path: Path = MARKETPLACE) -> dict[str, Any]:
    data: dict[str, Any] = json.loads(path.read_text(encoding="utf-8"))
    return data


def entry(data: dict[str, Any]) -> dict[str, Any]:
    """The marketplace entry of the Fairmark plugin."""
    found: list[dict[str, Any]] = [p for p in data["plugins"] if p["name"] == PLUGIN]
    if len(found) != 1:
        raise ValueError(f"{MARKETPLACE.name} must list the plugin {PLUGIN!r} exactly once")
    return found[0]


def server_args(data: dict[str, Any]) -> list[str]:
    args: list[str] = entry(data)["mcpServers"][SERVER]["args"]
    return args


def pin_index(args: list[str]) -> int:
    """The position of the ``fairmark[mcp]==<version>`` requirement in the server arguments."""
    found = [i for i, a in enumerate(args) if a.startswith(f"{PACKAGE}==")]
    if len(found) != 1:
        raise ValueError(f"the server arguments must pin {PACKAGE}==<version> exactly once")
    return found[0]


def synced(data: dict[str, Any]) -> dict[str, Any]:
    """``data`` with the plugin version and the server pin set to the project version."""
    version, python_version = release_common.versions()
    out: dict[str, Any] = json.loads(json.dumps(data))
    entry(out)["version"] = version
    args = server_args(out)
    args[pin_index(args)] = f"{PACKAGE}=={python_version}"
    return out


def dump(data: dict[str, Any]) -> str:
    return json.dumps(data, indent=2, ensure_ascii=False) + "\n"


def problems(data: dict[str, Any]) -> list[str]:
    """Every value of the plugin that does not follow the project version."""
    expected = synced(data)
    found = []
    if entry(data)["version"] != entry(expected)["version"]:
        found.append(
            f"plugin version is {entry(data)['version']!r}, "
            f"the project version is {entry(expected)['version']!r}"
        )
    args, want = server_args(data), server_args(expected)
    if args[pin_index(args)] != want[pin_index(want)]:
        found.append(
            f"server installs {args[pin_index(args)]!r}, expected {want[pin_index(want)]!r}"
        )
    return found


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n")[0])
    parser.add_argument(
        "--write", action="store_true", help="rewrite the version fields of marketplace.json"
    )
    args = parser.parse_args(argv)
    try:
        data = load()
        if args.write:
            MARKETPLACE.write_text(dump(synced(data)), encoding="utf-8")
            return 0
        found = problems(data)
    except (ValueError, KeyError) as err:
        print(f"error: {MARKETPLACE.relative_to(ROOT)}: {err}", file=sys.stderr)
        return 1
    for problem in found:
        print(f"error: {MARKETPLACE.relative_to(ROOT)}: {problem}", file=sys.stderr)
    if found:
        print("Run: python packaging/claude-code/plugin.py --write", file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())

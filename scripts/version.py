"""Single source of truth for Fairmark's version.

The version lives in one place: `[workspace.package] version` in the root Cargo.toml. The
Rust crates inherit it, the Python package derives it at build time (maturin converts
`0.1.0-alpha.1` to `0.1.0a1`), and the engine stamps it into every result.

    python scripts/version.py show
    python scripts/version.py show --python   # the same version in Python form (0.1.0a1)
    python scripts/version.py check            # CI: every place agrees (and the tag, if any)
    python scripts/version.py bump minor       # or major | patch | 1.2.0 | 1.2.0-rc.1
"""

from __future__ import annotations

import argparse
import importlib.util
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CARGO = ROOT / "Cargo.toml"
# The one grammar of release versions, `SEMVER` of `scripts/_common.py`, loaded by its path: this
# script runs under `python -I`, which keeps the scripts directory out of `sys.path`.
_common_spec = importlib.util.spec_from_file_location(
    "_fairmark_scripts_common", Path(__file__).resolve().with_name("_common.py")
)
assert _common_spec is not None and _common_spec.loader is not None
_common = importlib.util.module_from_spec(_common_spec)
_common_spec.loader.exec_module(_common)
SEMVER = _common.SEMVER


def current() -> str:
    m = re.search(
        r'\[workspace\.package\][^\[]*?\nversion = "([^"]+)"', CARGO.read_text(encoding="utf-8")
    )
    if not m:
        sys.exit("version not found in Cargo.toml [workspace.package]")
    return m.group(1)


def pep440(version: str) -> str:
    m = SEMVER.match(version)
    if not m:
        sys.exit(f"not a semantic version: {version}")
    major, minor, patch, pre = m.groups()
    base = f"{major}.{minor}.{patch}"
    if not pre:
        return base
    kind, _, num = pre.partition(".")
    short = {"alpha": "a", "beta": "b", "rc": "rc"}.get(kind)
    if short is None:
        sys.exit(f"unsupported pre-release '{pre}' (use alpha.N, beta.N or rc.N)")
    return f"{base}{short}{num or 0}"


def check() -> None:
    version = current()
    text = CARGO.read_text(encoding="utf-8")
    problems = []
    dep = re.search(r'fairmark-core = \{[^}]*version = "([^"]+)"', text)
    if not dep or dep.group(1) != version:
        problems.append("workspace dependency fairmark-core version differs from the workspace")
    lock = (ROOT / "uv.lock").read_text(encoding="utf-8")
    m = re.search(r'\[\[package\]\]\nname = "fairmark"\nversion = "([^"]+)"', lock)
    if m and m.group(1) != pep440(version):
        problems.append(
            f"uv.lock has fairmark {m.group(1)}, expected {pep440(version)}: run uv lock"
        )
    ref = os.environ.get("GITHUB_REF", "")
    if ref.startswith("refs/tags/v") and ref.removeprefix("refs/tags/v") != version:
        problems.append(f"tag {ref} does not match version {version}")
    if problems:
        sys.exit("Version inconsistencies:\n  " + "\n  ".join(problems))
    print(f"Version {version} (Python {pep440(version)}) is consistent.")


def bump(spec: str) -> None:
    old = current()
    m = SEMVER.match(old)
    assert m
    major, minor, patch = (int(x) for x in m.groups()[:3])
    new = {
        "major": f"{major + 1}.0.0",
        "minor": f"{major}.{minor + 1}.0",
        "patch": f"{major}.{minor}.{patch + 1}",
    }.get(spec, spec)
    pep440(new)  # validates
    text = CARGO.read_text(encoding="utf-8").replace(f'version = "{old}"', f'version = "{new}"')
    CARGO.write_text(text, encoding="utf-8")
    subprocess.run(["uv", "lock", "--quiet"], cwd=ROOT, check=True)
    subprocess.run(["cargo", "update", "--workspace", "--quiet"], cwd=ROOT, check=True)
    # Schema versions added since the previous release are published by this one (ADR 0009).
    subprocess.run(
        [sys.executable, "scripts/schema_snapshots.py", "--stamp-release", new],
        cwd=ROOT,
        check=True,
    )
    # The README of the package indexes links the release tag of the new version (#476).
    subprocess.run([sys.executable, "scripts/package_readme.py", "write"], cwd=ROOT, check=True)
    print(f"{old} -> {new} (Python {pep440(new)})")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["show", "check", "bump"])
    parser.add_argument("spec", nargs="?")
    parser.add_argument("--python", action="store_true", help="show: the Python (PEP 440) form")
    args = parser.parse_args()
    if args.command == "show":
        print(pep440(current()) if args.python else current())
    elif args.command == "check":
        check()
    else:
        if not args.spec:
            sys.exit("bump needs major | minor | patch | X.Y.Z[-pre.N]")
        bump(args.spec)


if __name__ == "__main__":
    main()

"""Extract the text of one release for the GitHub Release page.

    python scripts/release_notes.py 0.2.0 > body.md
    python scripts/release_notes.py 0.2.0 --translations > translations.md

Combines the functional notes for that version (RELEASE_NOTES.md, built by towncrier) with a
link per language to its translated notes at the tag (RELEASE_NOTES.<lang>.md, ADR 0011) and a
link to the technical changelog (CHANGELOG.md, built by git-cliff). With `--translations` it
prints the section of every translation instead, for the review in the release pull request.

Standard library only: the Release workflow runs it with the runner's Python, without the
project's environment. The languages are those with `i18n/<lang>.towncrier.toml`.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REPOSITORY = "https://github.com/salvo8519/fairmark"
NAME = re.compile(r"^name:\s*(.+?)\s*$", re.M)


def section(text: str, version: str) -> str:
    pattern = re.compile(rf"^## Fairmark {re.escape(version)}\b.*?(?=^## |\Z)", re.M | re.S)
    m = pattern.search(text)
    return m.group(0).split("\n", 1)[1].strip() if m else ""


def languages() -> dict[str, str]:
    """Code and name of every language with release notes, read without a YAML parser: the
    name is the top-level `name:` of `i18n/<lang>.yaml`, the code when it has none."""
    out = {}
    for config in sorted((ROOT / "i18n").glob("*.towncrier.toml")):
        lang = config.name.split(".")[0]
        edition = ROOT / "i18n" / f"{lang}.yaml"
        m = NAME.search(edition.read_text(encoding="utf-8")) if edition.exists() else None
        out[lang] = m.group(1).strip("\"'") if m else lang
    return out


def translations(version: str) -> str:
    """The section of `version` in every translation, under the name of its language."""
    parts = []
    for lang, name in languages().items():
        filename = f"RELEASE_NOTES.{lang}.md"
        notes = section((ROOT / filename).read_text(encoding="utf-8"), version)
        if not notes:
            sys.exit(f"No release notes for {version} in {filename}: run towncrier build.")
        parts.append(f"### {name} ({filename})\n\n{notes}")
    return "\n\n".join(parts)


def main() -> None:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n", 1)[0])
    parser.add_argument("version")
    parser.add_argument("--translations", action="store_true")
    args = parser.parse_args()
    version = args.version.removeprefix("v")
    if args.translations:
        print(translations(version))
        return
    notes = section((ROOT / "RELEASE_NOTES.md").read_text(encoding="utf-8"), version)
    if not notes:
        sys.exit(f"No release notes for {version} in RELEASE_NOTES.md: run towncrier build.")
    print(notes)
    print("\n---\n")
    for lang, name in languages().items():
        filename = f"RELEASE_NOTES.{lang}.md"
        print(f"{name}: [{filename}]({REPOSITORY}/blob/v{version}/{filename}).\n")
    print(
        f"Technical changes: [CHANGELOG.md]({REPOSITORY}/blob/v{version}/CHANGELOG.md). "
        "Documentation: https://salvo8519.github.io/fairmark/"
    )


if __name__ == "__main__":
    main()

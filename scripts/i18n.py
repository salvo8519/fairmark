"""Track translations of the documentation and root documents against their English source.

Every translated file starts with front matter naming its source and the hash of the source
it was translated from:

    ---
    source: getting-started/quickstart.md
    source_hash: 3f9a1c0b7d2e
    ---

    uv run python scripts/i18n.py status            # table: translated, stale, missing
    uv run python scripts/i18n.py check             # fail on stale/missing required pages
    uv run python scripts/i18n.py stamp docs/it/getting-started/quickstart.md
                                                    # after (re)translating a page
    uv run python scripts/i18n.py todo              # stale and missing pages, one per line

Translations of root documents (README.<lang>.md, DISCLAIMER.<lang>.md) carry the same data in
an HTML comment on the first line, because GitHub would render front matter:

    <!-- i18n source: README.md source_hash: 3f9a1c0b7d2e -->

Release note fragments are paired by file name instead (ADR 0011): every English fragment in
`changes/` needs a translation with the same name in the directory of each language that
declares release notes (`i18n/<lang>.towncrier.toml`, for example `changes/it/`), and no
translation may be left without its English fragment. Fragments live only until the next
release, so they carry no hash and are never stamped.
"""

from __future__ import annotations

import argparse
import fnmatch
import hashlib
import re
import sys
import tomllib
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
EN = ROOT / "docs" / "en"
FRONT = re.compile(r"\A---\n(.*?)\n---\n", re.DOTALL)
# Documents at the repository root translated as <NAME>.<lang>.md, tracked with a comment line.
ROOT_DOCUMENTS = ("README.md", "DISCLAIMER.md")
COMMENT = re.compile(r"\A<!-- i18n source: (\S+) source_hash: (\S+) -->\n")


# Generated blocks (README methods table) are produced in every language by the generator,
# so they do not make a translation stale.
GENERATED = re.compile(rb"<!-- generated:[a-z]+:start.*?<!-- generated:[a-z]+:end -->", re.S)


def digest(path: Path) -> str:
    return hashlib.sha256(GENERATED.sub(b"", path.read_bytes())).hexdigest()[:12]


def meta(path: Path) -> dict[str, str]:
    text = path.read_text(encoding="utf-8")
    c = COMMENT.match(text)
    if c:
        return {"source": c.group(1), "source_hash": c.group(2)}
    m = FRONT.match(text)
    data = yaml.safe_load(m.group(1)) if m else {}
    return data if isinstance(data, dict) else {}


def languages() -> dict[str, dict[str, list[str]]]:
    """The configuration of each language edition: `i18n/<lang>.yaml`. Other files of `i18n/`
    are content keyed by language (the glossary, `codes.<lang>.yaml` of the code tables)."""
    return {
        p.stem: yaml.safe_load(p.read_text(encoding="utf-8"))
        for p in sorted((ROOT / "i18n").glob("*.yaml"))
        if p.stem != "glossary" and "." not in p.stem
    }


def towncrier_settings(config: Path) -> dict[str, object]:
    """The `[tool.towncrier]` table of a towncrier configuration file."""
    data = tomllib.loads(config.read_text(encoding="utf-8"))
    settings: dict[str, object] = data["tool"]["towncrier"]
    return settings


def release_note_languages() -> dict[str, Path]:
    """Languages with translated release notes: `i18n/<lang>.towncrier.toml` (ADR 0011)."""
    return {p.name.split(".")[0]: p for p in sorted((ROOT / "i18n").glob("*.towncrier.toml"))}


def fragment_names(directory: Path) -> set[str]:
    """Release note fragments of one directory: its Markdown files except the README, which
    towncrier ignores too. Subdirectories (the translations) are not fragments."""
    if not directory.is_dir():
        return set()
    return {
        p.name
        for p in directory.iterdir()
        if p.is_file() and p.suffix == ".md" and p.name.lower() != "readme.md"
    }


# Text that acts on GitHub when it reaches the body of the release pull request: a mention
# notifies someone, a closing keyword closes an issue when the pull request merges.
ACTIVE_TEXT = re.compile(
    r"(?<![\w`])@[A-Za-z0-9][A-Za-z0-9-]*|\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s+#\d+",
    re.IGNORECASE,
)


def active_text(text: str) -> set[str]:
    """Mentions and closing keywords of `text`, normalised for comparison."""
    return {" ".join(m.lower().split()) for m in ACTIVE_TEXT.findall(text)}


def fragment_rows() -> list[tuple[str, str, str, bool]]:
    """(lang, translation path, state, required) for every release note fragment.

    `missing`: an English fragment has no translation with its name. `orphan`: a translation
    has no English fragment (renamed or removed). `unsafe`: a translation adds a mention or a
    closing keyword that its English fragment does not have, which would notify someone or
    close an issue from the body of the release pull request. Each fails `check`.
    """
    english = towncrier_settings(ROOT / "pyproject.toml")
    sources = fragment_names(ROOT / str(english["directory"]))
    rows = []
    for lang, config in release_note_languages().items():
        directory = ROOT / str(towncrier_settings(config)["directory"])
        translations = fragment_names(directory)
        for name in sorted(sources | translations):
            if name not in translations:
                state = "missing"
            elif name not in sources:
                state = "orphan"
            elif active_text((directory / name).read_text(encoding="utf-8")) - active_text(
                (ROOT / str(english["directory"]) / name).read_text(encoding="utf-8")
            ):
                state = "unsafe"
            else:
                state = "translated"
            rel = (directory / name).relative_to(ROOT).as_posix()
            rows.append((lang, rel, state, True))
    return rows


def pairs(lang: str, cfg: dict[str, list[str]]) -> list[tuple[str, Path, Path, bool]]:
    """(name, source, translation, required) for every page that should be translated."""
    out = []
    for src in sorted(EN.rglob("*.md")):
        rel = src.relative_to(EN).as_posix()
        required = any(fnmatch.fnmatch(rel, p) for p in cfg.get("required", []))
        if any(fnmatch.fnmatch(rel, p) for p in cfg.get("generated", [])):
            continue
        # A page listed as required is translated even inside an English-only section.
        if not required and any(fnmatch.fnmatch(rel, p) for p in cfg.get("english_only", [])):
            continue
        out.append((rel, src, ROOT / "docs" / lang / rel, required))
    for name in ROOT_DOCUMENTS:
        stem = name.removesuffix(".md")
        out.append((name, ROOT / name, ROOT / f"{stem}.{lang}.md", True))
    return out


def evaluate() -> list[tuple[str, str, str, bool]]:
    rows = []
    for lang, cfg in languages().items():
        for rel, src, dst, required in pairs(lang, cfg):
            if not dst.exists():
                state = "missing"
            elif meta(dst).get("source_hash") != digest(src):
                state = "stale"
            else:
                state = "translated"
            rows.append((lang, rel, state, required))
    return rows + fragment_rows()


def stamp(path: Path) -> None:
    path = path.resolve()
    text = path.read_text(encoding="utf-8")
    if path.parent == ROOT and path.name in ROOT_DOCUMENTS:
        sys.exit(f"{path.name} is an English source: stamp its translation instead.")
    root_source = next(
        (
            n
            for n in ROOT_DOCUMENTS
            if path.parent == ROOT and re.fullmatch(rf"{n[:-3]}\.[a-z]{{2}}\.md", path.name)
        ),
        None,
    )
    if root_source:
        body = COMMENT.sub("", text, count=1)
        line = f"<!-- i18n source: {root_source} source_hash: {digest(ROOT / root_source)} -->\n"
        path.write_text(line + body, encoding="utf-8")
        print(f"Stamped {path.relative_to(ROOT)} against {root_source}.")
        return
    if not path.is_relative_to(ROOT / "docs"):
        sys.exit(
            f"{path.name} is not a documentation page or a root document: release note "
            "fragments are paired by file name and are not stamped."
        )
    lang = path.relative_to(ROOT / "docs").parts[0]
    rel = path.relative_to(ROOT / "docs" / lang).as_posix()
    src = EN / rel
    data = meta(path)
    body = FRONT.sub("", text, count=1)
    data.update({"source": rel, "source_hash": digest(src)})
    path.write_text(
        "---\n"
        + yaml.safe_dump(data, sort_keys=False, allow_unicode=True)
        + "---\n"
        + body.lstrip("\n"),
        encoding="utf-8",
    )
    print(f"Stamped {path.relative_to(ROOT)} against {rel} ({data['source_hash']}).")


def catalogue_problems() -> list[str]:
    """The gaps of every translation of the code catalogue (`i18n/codes.<lang>.yaml`, SPEC-0014
    R17), read through the built engine by `scripts/codes_reference.py`."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    try:
        import codes_reference
    except ImportError as err:
        return [f"cannot read the code catalogue: {err}"]
    try:
        entries = codes_reference.catalogue()
    except ImportError:
        return ["the engine is not built: run `uv sync` to check the code catalogue translations"]
    return [
        problem
        for lang in codes_reference.LANGUAGES
        if lang != "en"
        for problem in codes_reference.translation_problems(lang, entries)
    ]


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["status", "check", "stamp", "todo"])
    parser.add_argument("files", nargs="*", type=Path)
    args = parser.parse_args()

    if args.command == "stamp":
        for f in args.files:
            stamp(f)
        return
    rows = evaluate()
    if args.command == "todo":
        for lang, rel, state, _ in rows:
            if state != "translated":
                print(f"{lang}\t{state}\t{rel}")
        return
    if args.command == "status":
        for lang, rel, state, required in rows:
            print(f"{lang}  {state:<10} {'required' if required else 'optional':<8}  {rel}")
        done = sum(r[2] == "translated" for r in rows)
        print(f"\n{done}/{len(rows)} pages and release note fragments translated and current.")
        return
    problems = [r for r in rows if r[3] and r[2] != "translated"]
    codes = catalogue_problems()
    if problems:
        print("Translations out of date or missing (English is the source):")
        for lang, rel, state, _ in problems:
            print(f"  {lang}: {state:<8} {rel}")
        print(
            "Run the translate skill. Pages: then uv run python scripts/i18n.py stamp <file>. "
            "Release note fragments (changes/<lang>/): write the missing file with the name of "
            "its English fragment, or remove an orphan; fragments are not stamped."
        )
    if codes:
        print("Translations of the code catalogue out of date or missing:")
        for problem in codes:
            print(f"  {problem}")
    if problems or codes:
        sys.exit(1)
    print("All required translations are current.")


if __name__ == "__main__":
    main()

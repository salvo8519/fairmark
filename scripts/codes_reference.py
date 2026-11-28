"""Generate the tables of error and warning codes from the catalogue of the engine (SPEC-0014 R17).

The catalogue table of the core (`crates/fairmark-core/src/codes.rs`, read through
`fairmark.codes()`) is the only source of the "Codes" table of `reference/errors.md` and of the
"Catalogue" table of `reference/warnings.md`, in every language edition. Each table sits between
generated-region markers; the prose of both pages stays hand-written. The English tables take
`meaning` and `fix` from the catalogue; another edition takes them from `i18n/codes.<lang>.yaml`,
keyed by code (decision 14), and its other cells (codes, reasons, methods, pointer roots,
versions) from the catalogue. The "Message pattern" column of the former warning table is not
generated: a message is guidance, not contract (decision P7).

    python scripts/codes_reference.py            # write the tables (run by `just generate`)
    python scripts/codes_reference.py --check    # fail if stale (`just check-generated`)

    python scripts/codes_reference.py --stamp FM-E008 FM-W013   # after translating them

`translation_problems(lang)` reports the codes missing from `i18n/codes.<lang>.yaml`, the codes
it lists that the catalogue does not hold, and the codes translated from an older English text:
each entry keeps in `source` the hash of the English `meaning` and `fix` it was translated from,
as a translated page keeps the hash of its English page. `--check`, the writer and
`scripts/i18n.py check` fail on them, so an edition is never generated with a gap or a stale
text. `--stamp CODE...` records the current hash once the translation of those codes is updated.
"""

from __future__ import annotations

import argparse
import hashlib
import sys
from collections.abc import Mapping, Sequence
from pathlib import Path
from typing import Any

import yaml

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"
I18N = ROOT / "i18n"
NAME = "codes"
START = f"<!-- generated:{NAME}:start (scripts/codes_reference.py) -->"
END = f"<!-- generated:{NAME}:end -->"
# The page of each kind, relative to the documentation root of a language.
PAGES = {"error": "reference/errors.md", "warning": "reference/warnings.md"}
# The columns of each kind, in order (plan of SPEC-0014, "Generated tables").
COLUMNS = {
    "error": ("code", "meaning", "reasons", "methods", "fix", "added_in"),
    "warning": ("code", "meaning", "methods", "pointer_root", "fix", "added_in"),
}
LABELS: dict[str, dict[str, str]] = {
    "en": {
        "code": "Code",
        "meaning": "Meaning",
        "reasons": "Reasons",
        "methods": "Methods",
        "pointer_root": "Pointer root",
        "fix": "Fix",
        "added_in": "Added in",
        "every": "every method",
        "no_method": "no method",
    },
    "it": {
        "code": "Codice",
        "meaning": "Significato",
        "reasons": "Motivi",
        "methods": "Metodi",
        "pointer_root": "Radice del pointer",
        "fix": "Correzione",
        "added_in": "Aggiunto in",
        "every": "tutti i metodi",
        "no_method": "nessun metodo",
    },
}
LANGUAGES = tuple(LABELS)


def catalogue() -> list[dict[str, Any]]:
    """The entries of the catalogue, in its order (errors first, by code)."""
    import fairmark as fm  # needs the built engine

    entries: list[dict[str, Any]] = fm.codes()["entries"]
    return entries


def translation_file(lang: str) -> Path:
    return I18N / f"{NAME}.{lang}.yaml"


def translations(lang: str) -> dict[str, dict[str, str]]:
    """code -> {meaning, fix} of an edition other than English; empty when the file is absent."""
    path = translation_file(lang)
    if not path.exists():
        return {}
    data = yaml.safe_load(path.read_text(encoding="utf-8")) or {}
    if not isinstance(data, dict):
        raise SystemExit(f"{path.relative_to(ROOT)}: expected a mapping keyed by code")
    return data


def source_hash(entry: Mapping[str, Any]) -> str:
    """The hash of the English `meaning` and `fix` of an entry, which its translation records."""
    text = f"{entry['meaning']}\n{entry['fix']}"
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:12]


def translation_problems(
    lang: str, entries: Sequence[Mapping[str, Any]] | None = None
) -> list[str]:
    """What `i18n/codes.<lang>.yaml` lacks or holds beyond the catalogue."""
    entries = catalogue() if entries is None else entries
    data = translations(lang)
    rel = translation_file(lang).relative_to(ROOT).as_posix()
    known = [e["code"] for e in entries]
    problems = [f"{rel}: no entry for {code}" for code in known if code not in data]
    problems += [f"{rel}: {code} is not in the catalogue" for code in data if code not in known]
    for code in known:
        texts = data.get(code)
        if code not in data:
            continue
        for field in ("meaning", "fix"):
            if not isinstance(texts, dict) or not str(texts.get(field) or "").strip():
                problems.append(f"{rel}: {code} has no `{field}`")
    for entry in entries:
        texts = data.get(entry["code"])
        if isinstance(texts, dict) and texts.get("source") != source_hash(entry):
            problems.append(
                f"{rel}: {entry['code']} is translated from an older English text; update it, "
                f"then: python scripts/codes_reference.py --stamp {entry['code']}"
            )
    return problems


def stamp(codes: Sequence[str], lang: str = "it") -> int:
    """Record in `i18n/codes.<lang>.yaml` the hash of the current English text of `codes`."""
    entries = {e["code"]: e for e in catalogue()}
    path = translation_file(lang)
    text = path.read_text(encoding="utf-8")
    header = "".join(line for line in text.splitlines(keepends=True) if line.startswith("#"))
    data = translations(lang)
    for code in codes:
        if code not in entries or code not in data:
            print(f"{code}: not in the catalogue or not translated in {path.name}")
            return 1
        data[code]["source"] = source_hash(entries[code])
    body = yaml.safe_dump(data, allow_unicode=True, sort_keys=False, width=100)
    path.write_text(header + body, encoding="utf-8", newline="\n")
    print(f"Stamped {', '.join(codes)} in {path.relative_to(ROOT).as_posix()}")
    return 0


def literal(text: str) -> str:
    return f"`{text}`"


def cell(text: str) -> str:
    """A table cell: one line, a pipe escaped."""
    return " ".join(text.split()).replace("|", "\\|")


def value(entry: Mapping[str, Any], column: str, lang: str, local: Mapping[str, Any]) -> str:
    labels = LABELS[lang]
    if column == "code":
        return literal(entry["code"])
    if column in ("meaning", "fix"):
        return str(entry[column] if lang == "en" else local[entry["code"]][column])
    if column == "reasons":
        return ", ".join(literal(r) for r in entry["reasons"]) or literal("null")
    if column == "methods":
        methods = entry["methods"]
        if methods == "every":
            return labels["every"]
        return ", ".join(literal(m) for m in methods) or labels["no_method"]
    if column == "pointer_root":
        root = entry["pointer_root"]
        return literal(root if root is not None else "null")
    if column == "added_in":
        return str(entry["added_in"])
    raise ValueError(f"unknown column {column}")


def table(entries: Sequence[Mapping[str, Any]], kind: str, lang: str) -> str:
    """The generated region of the page of `kind` in `lang`, markers included."""
    columns = COLUMNS[kind]
    local = {} if lang == "en" else translations(lang)
    lines = [
        START,
        "| " + " | ".join(LABELS[lang][c] for c in columns) + " |",
        "| " + " | ".join("---" for _ in columns) + " |",
    ]
    for entry in entries:
        if entry["kind"] != kind:
            continue
        lines.append("| " + " | ".join(cell(value(entry, c, lang, local)) for c in columns) + " |")
    lines.append(END)
    return "\n".join(lines)


def replace_region(text: str, region: str, page: str) -> str:
    """`text` with its generated region replaced; exactly one pair of markers is required."""
    start, end = text.count(START), text.count(END)
    if start != 1 or end != 1:
        raise SystemExit(
            f"{page}: expected one generated region `{START}` ... `{END}`, found {start} and {end}"
        )
    before, rest = text.split(START, 1)
    _, after = rest.split(END, 1)
    return before + region + after


def pages(entries: Sequence[Mapping[str, Any]]) -> dict[Path, str]:
    """path -> expected text of every generated page, in every edition."""
    out = {}
    for lang in LANGUAGES:
        for kind, rel in PAGES.items():
            path = DOCS / lang / rel
            text = path.read_text(encoding="utf-8")
            out[path] = replace_region(
                text, table(entries, kind, lang), path.relative_to(ROOT).as_posix()
            )
    return out


def stale(entries: Sequence[Mapping[str, Any]] | None = None) -> list[str]:
    """The pages whose generated table differs from the catalogue, and translation gaps."""
    entries = catalogue() if entries is None else entries
    problems = [
        p for lang in LANGUAGES if lang != "en" for p in translation_problems(lang, entries)
    ]
    if problems:
        return problems
    return [
        f"{path.relative_to(ROOT).as_posix()}: generated table of codes is stale"
        for path, text in pages(entries).items()
        if path.read_text(encoding="utf-8") != text
    ]


def check() -> int:
    problems = stale()
    if problems:
        print("Tables of codes out of date:\n  " + "\n  ".join(problems))
        print("Run: uv run just generate")
        return 1
    print("Tables of codes match the catalogue.")
    return 0


def write() -> int:
    entries = catalogue()
    problems = [
        p for lang in LANGUAGES if lang != "en" for p in translation_problems(lang, entries)
    ]
    if problems:
        print("Translations of the catalogue incomplete:\n  " + "\n  ".join(problems))
        return 1
    for path, text in pages(entries).items():
        if path.read_text(encoding="utf-8") != text:
            path.write_text(text, encoding="utf-8", newline="\n")
            print(f"Wrote {path.relative_to(ROOT).as_posix()}")
    return 0


def main() -> None:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("--check", action="store_true", help="fail if a table is stale")
    parser.add_argument(
        "--stamp", nargs="+", metavar="CODE", help="record the English text the codes translate"
    )
    args = parser.parse_args()
    if args.stamp:
        sys.exit(stamp(args.stamp))
    sys.exit(check() if args.check else write())


if __name__ == "__main__":
    main()

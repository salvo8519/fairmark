"""Keep documentation in sync with the code, deterministically.

Two checks, used by `just`, pre-commit, CI and the Claude Code Stop hook:

  coverage   every method in the registry has a methodology page, a nav entry, a row in
             the methods index, golden cases and a Python helper
  impact     files changed in a way that needs documentation (core method, error codes, CLI,
             MCP, function calling) come with a matching documentation change

    python scripts/docs_sync.py coverage
    python scripts/docs_sync.py impact --base origin/main     # CI, pull requests
    python scripts/docs_sync.py impact --staged               # pre-commit
    python scripts/docs_sync.py impact --worktree --hook      # Claude Code Stop hook

`impact` uses only the standard library so that hooks run without the project environment.
Escape hatch for genuinely docs-neutral changes: the PR label `no-docs-needed`, or a commit
trailer `Docs-impact: none` on the latest commit.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

from _common import ROOT, git

# (changed path pattern, documentation that must change with it, reason)
RULES: list[tuple[str, str, str]] = [
    (
        r"^crates/fairmark-core/src/error\.rs$",
        r"^docs/en/reference/errors\.md$",
        "error codes changed: update docs/en/reference/errors.md",
    ),
    (
        r"^crates/fairmark-core/src/(codes|diagnostics)\.rs$",
        r"^(docs/en/reference/(errors|warnings)\.md|i18n/codes\.[a-z]+\.yaml)$",
        "code catalogue changed: regenerate its tables (uv run just generate) and update "
        "i18n/codes.it.yaml",
    ),
    (
        r"^crates/fairmark-core/src/(?P<area>[a-z_]+)(?:\.rs|/.*\.rs)$",
        r"^docs/en/methods/{area}-.*\.md$",
        "method area '{area}' changed: update its methodology page(s) in docs/en/methods/",
    ),
    (
        r"^crates/fairmark-core/src/(explain|registry|types)\.rs$",
        r"^docs/en/(concepts|reference)/",
        "engine contract changed: update docs/en/concepts/ or docs/en/reference/",
    ),
    (
        r"^crates/fairmark-core/src/(present_value|wide)(\.rs|/.*\.rs)$",
        r"^docs/en/concepts/determinism\.md$",
        "present value function or wide arithmetic changed: update "
        "docs/en/concepts/determinism.md (Precision of computed values)",
    ),
    (
        r"^crates/fairmark-cli/src/",
        r"^docs/en/guides/cli\.md$",
        "CLI changed: update docs/en/guides/cli.md",
    ),
    (
        r"^python/fairmark/mcp_server\.py$",
        r"^docs/en/guides/mcp\.md$",
        "MCP server changed: update docs/en/guides/mcp.md",
    ),
    (
        r"^python/fairmark/tools\.py$",
        r"^docs/en/guides/function-calling\.md$",
        "function calling changed: update docs/en/guides/function-calling.md",
    ),
]
# Shared engine modules, not method themes. `solver` (Brent's method) is documented on the
# pages of the methods that use it, such as docs/en/methods/analysis-goal-seek.md; `frequency`
# (the named frequencies of SPEC-0010 R20) on the pages of the methods whose inputs use them;
# `not_computed` (the shared entry of outputs not computed, ADR 0014 G2) on the pages of the
# methods that list them; `diagnostics` (the diagnostics block and the warning codes, SPEC-0012)
# in docs/en/reference/warnings.md and docs/en/concepts/audit-trail.md; `reading` (the reading of
# an input and its number grammar, ADR 0014 G7) in docs/en/reference/errors.md; `codes` (the
# catalogue of error and warning codes, SPEC-0014) in docs/en/reference/errors.md and warnings.md;
# `schema` (the one generator of the method schemas, SPEC-0014 R6 and R7) in the generated
# docs/en/reference/methods.md and the schema snapshots; `decimal_text` (the canonical text of the
# decimals of a result, ADR 0019) in docs/en/concepts/audit-trail.md; `present_value` (the one
# present value function) and `wide` (the exact wide integers it computes with), the building
# blocks of ADR 0019, in docs/en/concepts/determinism.md ("Precision of computed values"), which
# the rule of RULES above requires when either changes.
NON_METHOD_FILES = {
    "error", "explain", "registry", "types", "lib", "num", "method", "solver", "frequency",
    "not_computed", "diagnostics", "reading", "codes", "number_format", "schema", "decimal_text",
    "present_value", "wide",
}  # fmt: skip


def git_lines(*args: str) -> list[str]:
    """The non-empty lines of the output of `git <args>`, run in the repository."""
    return [line for line in git(*args, cwd=ROOT).splitlines() if line]


def changed_files(args: argparse.Namespace) -> list[str]:
    if args.staged:
        return git_lines("diff", "--name-only", "--cached")
    if args.worktree:
        return sorted(
            set(git_lines("diff", "--name-only", "HEAD"))
            | set(git_lines("ls-files", "--others", "--exclude-standard"))
        )
    return sorted(set(git_lines("diff", "--name-only", f"{args.base}...HEAD")))


def impact(args: argparse.Namespace) -> int:
    if not args.worktree and not args.staged:
        # --no-merges: in pull-request CI, HEAD is the merge commit GitHub creates, which carries
        # no trailers; the waiver belongs to the latest commit of the branch itself.
        trailer = git_lines(
            "log", "-1", "--no-merges", "--format=%(trailers:key=Docs-impact,valueonly)"
        )
        if any(t.strip().lower() == "none" for t in trailer):
            print("Docs impact waived by 'Docs-impact: none' trailer.")
            return 0
    files = changed_files(args)
    missing: list[str] = []
    for pattern, docs, reason in RULES:
        for f in files:
            m = re.match(pattern, f)
            if not m:
                continue
            area = m.groupdict().get("area")
            if area in NON_METHOD_FILES:
                continue
            docs_re = docs.format(area=area) if area else docs
            if not any(re.match(docs_re, d) for d in files):
                msg = reason.format(area=area) if area else reason
                if msg not in missing:
                    missing.append(msg)
    if not missing:
        print("Docs impact check passed.")
        return 0
    stream = sys.stderr if args.hook else sys.stdout
    print("Documentation is out of sync with the code:", file=stream)
    for msg in missing:
        print(f"  - {msg}", file=stream)
    if args.hook:
        print("Delegate to the docs-writer agent, then run `uv run just generate`.", file=stream)
        return 2
    print("Fix it, or label the PR `no-docs-needed` if the change is genuinely docs-neutral.")
    return 1


# Forward-looking statements in public pages go stale silently: what comes next lives only in
# the generated roadmap page (scripts/roadmap.py). Project pages (vision, roadmap) are exempt.
FUTURE = re.compile(
    r"\bplanned\b|coming next|will be (?:added|available|supported)|\bM[0-6]\b"
    r"|in programma|prossimamente|sarà disponibile|\bpianificat[oaie]\b",
    re.IGNORECASE,
)
METHOD_ID = re.compile(
    r"`((?:dates|rates|tvm|loans|coc|dcf|tv|statements|ratios|analysis|series)\.[a-z_]+)`"
)
GENERATED = re.compile(r"<!-- generated:[a-z]+:start.*?<!-- generated:[a-z]+:end -->", re.S)
# ADR 0018 decision 4: pages claim alignment with practice, never compliance with the law.
# Fairmark computes, the analyst signs.
COMPLIANCE = re.compile(
    r"\bcompliant with (?:the |\w+ )?(?:law|laws|regulation|regulations)\b|\blegally compliant\b"
    r"|\bcertif(?:y|ies|ied|ication)\b"
    r"|\bconform[ei] (?:alla|alle) (?:legge|leggi|normativa|normative)\b|\ba norma di legge\b"
    r"|\bcertific(?:a|ano|ato|ata|ati|ate|azione)\b",
    re.IGNORECASE,
)
# ADR 0018 decision 2: the `Sources` section of a public page is one line of principal
# references with a link to the full list in the spec, and never shows an unverified item.
# `Verified against` is evidence, not a list of references, and is not limited.
SOURCES_HEADING = re.compile(r"^#{2,6} (?:Sources|Fonti)\s*$")
SPEC_SOURCES_LINK = re.compile(r"specs/\d{4}-[a-z0-9-]+/spec\.md#sources\b")
UNVERIFIED = re.compile(r"to verify|da verificare", re.IGNORECASE)
LIST_ITEM = re.compile(r"^\s*(?:[-*+]|\d+[.)])\s")


def sources_problems(rel: str, lines: list[str]) -> list[str]:
    """The `Sources` sections of one page that break the one-line rule of ADR 0018."""
    problems = []
    for start, heading in enumerate(lines):
        if not SOURCES_HEADING.match(heading):
            continue
        body: list[tuple[int, str]] = []
        for number in range(start + 1, len(lines)):
            if lines[number].startswith("#"):
                break
            if lines[number].strip():
                body.append((number + 1, lines[number]))
        where = f"{rel}:{start + 1}"
        if len(body) != 1:
            problems.append(f"{where}: a Sources section is one line ({len(body)} found)")
            continue
        number, line = body[0]
        if LIST_ITEM.match(line):
            problems.append(f"{rel}:{number}: a Sources section is a line of text, not a list")
        if not SPEC_SOURCES_LINK.search(line):
            problems.append(
                f"{rel}:{number}: a Sources section links the full list in "
                "specs/NNNN-*/spec.md#sources"
            )
        if UNVERIFIED.search(line):
            problems.append(f"{rel}:{number}: an unverified source stays in the spec")
    return problems


# A decimal in an output shown by a Python snippet: digits, one point, digits, not attached to a
# letter, an underscore, another point or a decimal comma (a version `0.1.0`, `v1.50` and the
# Italian text `1.000,5` are not decimals). A truncated value (`0.0154...`, `1421.48…`) counts.
SHOWN_DECIMAL = re.compile(r"(?<![\w.])(?<!\d,)\d+\.\d+(?!\w|,\d|\.\d)")
PYTHON_FENCE = re.compile(r"^\s*```python\s*$")
FENCE_END = re.compile(r"^\s*```\s*$")


def shown_output_problems(rel: str, lines: list[str]) -> list[str]:
    """The decimals outside the canonical text in the outputs a Python snippet of a page shows.

    A snippet shows what the engine returns in two places: the comment of a line that prints
    (`print(r.npv)  # 906.25`) and a comment line that lists a printed row by its pointer
    (`# /wacc -536.74`). The engine writes every decimal in one canonical text (ADR 0019): no
    trailing zeros, no point for a whole number. A shown output with `906.250000` or `71.00`
    is a text no result holds. Nothing else is read: an input may be written `"0.10"`, and a
    comment of explanation may hold an amount in the Italian format (`120.000`).
    """
    problems = []
    inside = False
    for number, line in enumerate(lines, 1):
        if not inside:
            inside = bool(PYTHON_FENCE.match(line))
            continue
        if FENCE_END.match(line):
            inside = False
            continue
        code, mark, comment = line.partition("#")
        shows_output = "print(" in code or (not code.strip() and comment.startswith(" /"))
        if not mark or not shows_output:
            continue
        for decimal in SHOWN_DECIMAL.findall(comment):
            if decimal.endswith("0"):
                problems.append(
                    f"{rel}:{number}: the shown output holds {decimal}: the engine writes a "
                    "decimal without trailing zeros (ADR 0019); show the text the result holds"
                )
    return problems


def public_pages() -> list[Path]:
    pages = [ROOT / "README.md", ROOT / "README.it.md"]
    for lang in ("en", "it"):
        for page in sorted((ROOT / "docs" / lang).rglob("*.md")):
            rel = page.relative_to(ROOT / "docs" / lang).as_posix()
            if not rel.startswith("project/") and rel != "reference/methods.md":
                pages.append(page)
    return pages


def claims() -> int:
    """Public pages state only what exists: no plans in prose, no unknown method ids."""
    import fairmark as fm  # needs the project environment

    known = {m["id"] for m in fm.methods()}
    problems = []
    for page in public_pages():
        text = GENERATED.sub("", page.read_text(encoding="utf-8"))
        rel = page.relative_to(ROOT).as_posix()
        lines = text.splitlines()
        for number, line in enumerate(lines, 1):
            if FUTURE.search(line):
                problems.append(f"{rel}:{number}: plans belong to the roadmap: {line.strip()}")
            for mid in METHOD_ID.findall(line):
                if mid not in known:
                    problems.append(f"{rel}:{number}: `{mid}` is not a registered method")
            if found := COMPLIANCE.search(line):
                problems.append(
                    f"{rel}:{number}: '{found.group(0)}': claim alignment with practice, "
                    "never compliance with the law (ADR 0018)"
                )
        problems.extend(sources_problems(rel, lines))
        problems.extend(shown_output_problems(rel, lines))
    if problems:
        print("Public pages claim what is not so:\n  " + "\n  ".join(problems))
        print(
            "Plans belong to the roadmap (docs/en/project/roadmap.md); sources and wording "
            "follow ADR 0018 (docs/en/project/adr/0018-sources-policy.md)."
        )
        return 1
    print(f"Public pages describe only existing methods ({len(public_pages())} pages).")
    return 0


# The line of a methodology page that states the method version, by language edition.
VERSION_LINE = {
    "en": re.compile(r"^Method version: (\S+?)\.(?:\s|$)", re.M),
    "it": re.compile(r"^Versione del metodo: (\S+?)\.(?:\s|$)", re.M),
}


def method_page(mid: str) -> str:
    return f"methods/{mid.replace('.', '-').replace('_', '-')}.md"


def version_problems(root: Path, versions: dict[str, str]) -> list[str]:
    """Every methodology page, in each edition, states the current version of its method once.

    The version is written by hand in prose; this keeps it in step with the registry, so that a
    version bump cannot leave a page describing the previous version (SPEC-0014 R30)."""
    problems = []
    for mid, version in versions.items():
        for lang, pattern in VERSION_LINE.items():
            page = root / "docs" / lang / method_page(mid)
            if not page.exists():
                continue  # a missing page is reported by coverage or by i18n.py
            stated = pattern.findall(page.read_text(encoding="utf-8"))
            if stated != [version]:
                shown = ", ".join(stated) or "none"
                problems.append(
                    f"{mid}: docs/{lang}/{method_page(mid)} states version {shown}, "
                    f"the registry has {version}"
                )
    return problems


def coverage() -> int:
    import fairmark as fm  # needs the project environment

    nav = (ROOT / "zensical.toml").read_text(encoding="utf-8")
    index = (ROOT / "docs/en/methods/index.md").read_text(encoding="utf-8")
    problems = []
    for m in fm.methods():
        mid = m["id"]
        slug = mid.replace(".", "-").replace("_", "-")
        area, name = mid.split(".", 1)
        page = f"methods/{slug}.md"
        if not (ROOT / "docs/en" / page).exists():
            problems.append(f"{mid}: missing methodology page docs/en/{page}")
        if f'"{page}"' not in nav:
            problems.append(f"{mid}: page not in zensical.toml nav")
        if f"{slug}.md" not in index:
            problems.append(f"{mid}: not listed in docs/en/methods/index.md")
        if not list((ROOT / "tests/golden" / mid).glob("*.yaml")):
            problems.append(f"{mid}: no golden cases in tests/golden/{mid}/")
        helper = ROOT / "python/fairmark" / f"{area}.py"
        if not helper.exists() or not re.search(
            rf"^def {name}\(", helper.read_text(encoding="utf-8"), re.M
        ):
            problems.append(f"{mid}: no Python helper `{name}` in python/fairmark/{area}.py")
    problems += version_problems(ROOT, {m["id"]: str(m["version"]) for m in fm.methods()})
    if problems:
        print("Documentation coverage gaps:")
        print("\n".join(f"  - {p}" for p in problems))
        return 1
    print(f"Docs coverage passed for {len(fm.methods())} methods.")
    return 0


def main() -> None:
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("coverage")
    sub.add_parser("claims")
    p = sub.add_parser("impact")
    group = p.add_mutually_exclusive_group(required=True)
    group.add_argument("--base")
    group.add_argument("--staged", action="store_true")
    group.add_argument("--worktree", action="store_true")
    p.add_argument("--hook", action="store_true", help="exit 2 with stderr (Claude Code hook)")
    args = parser.parse_args()
    if args.cmd == "claims":
        sys.exit(claims())
    sys.exit(coverage() if args.cmd == "coverage" else impact(args))


if __name__ == "__main__":
    main()

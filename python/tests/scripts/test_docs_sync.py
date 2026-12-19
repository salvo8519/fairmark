"""scripts/docs_sync.py: code changes without their documentation fail; claims and coverage."""

from __future__ import annotations

import argparse
from pathlib import Path

import pytest
from conftest import git, load_script, write

docs_sync = load_script("docs_sync")


def impact(monkeypatch: pytest.MonkeyPatch, repo: Path, *, hook: bool = False) -> int:
    monkeypatch.setattr(docs_sync, "ROOT", repo)
    args = argparse.Namespace(base="main", staged=False, worktree=False, hook=hook)
    return int(docs_sync.impact(args))


@pytest.fixture
def branch(repo: Path) -> Path:
    write(repo, {"README.md": "x\n"})
    git(repo, "add", ".")
    git(repo, "commit", "-q", "-m", "base")
    git(repo, "switch", "-q", "-c", "work")
    return repo


def commit(repo: Path, files: dict[str, str], message: str = "change") -> None:
    write(repo, files)
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", message)


def test_mcp_change_without_its_guide_fails(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    commit(branch, {"python/fairmark/mcp_server.py": "x = 1\n"})
    assert impact(monkeypatch, branch) == 1
    assert "update docs/en/guides/mcp.md" in capsys.readouterr().out


def test_a_method_area_needs_its_methodology_page(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    commit(branch, {"crates/fairmark-core/src/tvm.rs": "// x\n"})
    assert impact(monkeypatch, branch) == 1
    assert "method area 'tvm' changed" in capsys.readouterr().out
    commit(branch, {"docs/en/methods/tvm-npv.md": "# NPV\n"})
    assert impact(monkeypatch, branch) == 0


@pytest.mark.parametrize(
    "source",
    [
        "crates/fairmark-core/src/present_value.rs",
        "crates/fairmark-core/src/present_value/arithmetic.rs",
        "crates/fairmark-core/src/wide.rs",
    ],
)
def test_a_building_block_needs_the_determinism_page(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str], source: str
) -> None:
    """Code review T19 (N3): `present_value` and `wide` are exempt from the method-area rule
    and documented in docs/en/concepts/determinism.md, which a change to either requires."""
    commit(branch, {source: "// x\n"})
    assert impact(monkeypatch, branch) == 1
    out = capsys.readouterr().out
    assert "update docs/en/concepts/determinism.md" in out
    assert "method area" not in out
    commit(branch, {"docs/en/concepts/determinism.md": "# Determinism\n"})
    assert impact(monkeypatch, branch) == 0


def test_the_trailer_waives_the_check(branch: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    commit(
        branch,
        {"python/fairmark/mcp_server.py": "x = 1\n"},
        "chore(mcp): rename\n\nDocs-impact: none",
    )
    assert impact(monkeypatch, branch) == 0


def test_the_hook_mode_exits_2_on_stderr(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    commit(branch, {"crates/fairmark-cli/src/main.rs": "// x\n"})
    assert impact(monkeypatch, branch, hook=True) == 2
    assert "docs-writer" in capsys.readouterr().err


def test_claims_reject_plans_and_unknown_methods(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    write(
        tmp_path,
        {
            "README.md": "Uses `tvm.npv`.\n",
            "README.it.md": "Usa `tvm.npv`.\n",
            "docs/en/guides/a.md": "This is planned for later. See `tvm.nope`.\n",
            "docs/en/project/vision.md": "Planned: everything.\n",
        },
    )
    monkeypatch.setattr(docs_sync, "ROOT", tmp_path)
    assert docs_sync.claims() == 1
    out = capsys.readouterr().out
    assert "docs/en/guides/a.md:1: plans belong to the roadmap" in out
    assert "`tvm.nope` is not a registered method" in out
    assert "vision.md" not in out


def registry_counts() -> dict[str, int]:
    import fairmark as fm

    states = [m["status"] for m in fm.methods()]
    return {
        "total": len(states),
        "available": states.count("available"),
        "preview": states.count("preview"),
    }


def test_claims_hold_counts_of_methods_to_the_registry() -> None:
    counts = registry_counts()
    right = (
        f"{counts['total']} methods, {counts['available']} available and "
        f"{counts['preview']} in preview."
    )
    assert docs_sync.status_problems("a.md", [right], counts, set()) == []
    italian = f"{counts['total']} metodi, {counts['available']} disponibili."
    assert docs_sync.status_problems("a.md", [italian], counts, set()) == []
    wrong = f"{counts['total'] + 1} methods, {counts['preview'] + 1} in anteprima."
    problems = docs_sync.status_problems("a.md", [wrong], counts, set())
    assert len(problems) == 2
    assert "the registry has" in problems[0]


def test_claims_hold_the_current_release_to_cargo_toml() -> None:
    versions = {"0.2.0-alpha.1", "0.2.0a1"}
    ok = [
        "The current alpha release on PyPI and crates.io is 0.2.0-alpha.1.",
        'pip install "fairmark==0.2.0a1" from PyPI',
        "On the way to 0.3.0; PyPI has the alpha.",  # a target, not a pre-release
        "Version 0.1.0-alpha.1 published the first contracts.",  # history, no index named
    ]
    assert docs_sync.status_problems("a.md", ok, {}, versions) == []
    stale = ["The current alpha release on PyPI is 0.1.0-alpha.1."]
    (problem,) = docs_sync.status_problems("a.md", stale, {}, versions)
    assert "names release 0.1.0-alpha.1" in problem


def test_claims_reject_a_dropped_task_described_as_planned(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lines = [
        "Excel export is planned ([#27](https://github.com/o/r/issues/27)).",
        "Monte Carlo is on the roadmap (#88).",
        "Excel export (#27) was dropped.",
        "Il nodo n8n è nella roadmap (#27).",
    ]
    problems = docs_sync.dropped_problems("a.md", lines, {27})
    assert problems == [
        "a.md:1: #27 is dropped in roadmap/roadmap.yaml, not planned",
        "a.md:4: #27 is dropped in roadmap/roadmap.yaml, not planned",
    ]
    # Project pages are checked too, not only the public pages.
    write(
        tmp_path,
        {
            "README.md": "x\n",
            "README.it.md": "x\n",
            "docs/en/project/vision.md": "Excel export is planned (#27).\n",
        },
    )
    monkeypatch.setattr(docs_sync, "ROOT", tmp_path)
    monkeypatch.setattr(docs_sync, "dropped_tasks", lambda: {27})
    assert docs_sync.claims() == 1
    assert "docs/en/project/vision.md:1: #27 is dropped" in capsys.readouterr().out


SPEC = "[SPEC-0010](https://example.org/specs/0010-timeline-and-series/spec.md#sources)"


@pytest.mark.parametrize(
    ("body", "problem"),
    [
        (f"IFRS 13; Damodaran. The full list is in {SPEC}.\n", None),
        (f"IFRS 13.\n\nDamodaran. {SPEC}.\n", "a Sources section is one line (2 found)"),
        ("\n", "a Sources section is one line (0 found)"),
        (f"- IFRS 13. {SPEC}.\n", "a Sources section is a line of text, not a list"),
        ("IFRS 13; Damodaran.\n", "links the full list in specs/NNNN-*/spec.md#sources"),
        (f"IFRS 13 (to verify). {SPEC}.\n", "an unverified source stays in the spec"),
    ],
)
def test_claims_hold_the_sources_section_to_one_line(
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    body: str,
    problem: str | None,
) -> None:
    page = "## Verified against\n\n- one\n- two\n\n## Sources\n\n" + body + "\n## Next\n\n- a\n"
    write(
        tmp_path,
        {"README.md": "x\n", "README.it.md": "x\n", "docs/it/methods/a.md": page},
    )
    monkeypatch.setattr(docs_sync, "ROOT", tmp_path)
    if problem is None:
        assert docs_sync.claims() == 0
    else:
        assert docs_sync.claims() == 1
        assert problem in capsys.readouterr().out


@pytest.mark.parametrize(
    "line",
    [
        "The result is compliant with the law.",
        "Fairmark certifies the value.",
        "Un valore certificato.",
        "Il calcolo è conforme alla normativa.",
    ],
)
def test_claims_reject_compliance_with_the_law(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, line: str
) -> None:
    write(tmp_path, {"README.md": "x\n", "README.it.md": "x\n", "docs/en/guides/a.md": line})
    monkeypatch.setattr(docs_sync, "ROOT", tmp_path)
    assert docs_sync.claims() == 1


def test_claims_allow_alignment_with_practice(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    text = "Aligned with practice; follows IVS 105. The compliant side of a covenant.\n"
    write(tmp_path, {"README.md": text, "README.it.md": "x\n"})
    monkeypatch.setattr(docs_sync, "ROOT", tmp_path)
    assert docs_sync.claims() == 0


def test_claims_reject_a_shown_output_outside_the_canonical_text(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    def problems(*code: str) -> list[str]:
        lines = ["Text 906.250000 outside a snippet.", "```python", *code, "```"]
        return docs_sync.shown_output_problems("docs/en/methods/a.md", lines)

    # What the engine returns is shown in its canonical text (ADR 0019).
    assert problems("print(r.npv)  # 906.25", "print(n)  # 96, then 0.05 and 1421.48...") == []
    assert len(problems("print(r.npv)  # 906.250000")) == 1
    assert len(problems("print(r.flow)  # 274 - 30 * 0.76 + 20 = 271.20; 286.24")) == 1
    assert len(problems("print(a, b)  # tv.exit_multiple 3075.0", "print(g)  # 0.040, 0.10")) == 3
    # A printed row listed by its pointer.
    assert len(problems("# /net_financial_position/gross_debt -100.000")) == 1
    assert problems("# /wacc -536.7420151241019796250302455") == []
    # Not an output: an input in code, a comment of explanation, an amount in the Italian
    # format, a version, an identifier.
    assert (
        problems('r = fm.tvm.npv("0.10", [1])  # the rate, 0.10', "# 120.000 in 8 trimestri") == []
    )
    assert problems("print(v)  # 1.000,50 in the Italian format; version 0.1.0; v1.50") == []
    # Outside a Python snippet nothing is read.
    lines = ["```json", '{"rate": "0.10"}  # 0.10', "```", "print(x)  # 1.50"]
    assert docs_sync.shown_output_problems("a.md", lines) == []
    write(
        tmp_path,
        {
            "README.md": "x\n",
            "README.it.md": "x\n",
            "docs/en/guides/a.md": "```python\nprint(r.npv)  # 906.250000\n```\n",
        },
    )
    monkeypatch.setattr(docs_sync, "ROOT", tmp_path)
    assert docs_sync.claims() == 1


def test_claims_of_the_repository_pass() -> None:
    assert docs_sync.claims() == 0


def test_coverage_of_the_repository_passes() -> None:
    assert docs_sync.coverage() == 0


def test_every_method_page_states_the_current_version(tmp_path: Path) -> None:
    write(
        tmp_path,
        {
            "docs/en/methods/tvm-npv.md": "# NPV\n\nMethod version: 3. Version 3 changes ...\n",
            "docs/it/methods/tvm-npv.md": "# VAN\n\nVersione del metodo: 2. La versione 2 ...\n",
            "docs/en/methods/tvm-irr.md": "# IRR\n\nNo version line.\n",
            "docs/en/methods/rates-convert.md": "Method version: 1.\nMethod version: 1.\n",
        },
    )
    versions = {"tvm.npv": "3", "tvm.irr": "4", "rates.convert": "1", "tvm.mirr": "2"}
    assert docs_sync.version_problems(tmp_path, versions) == [
        "tvm.npv: docs/it/methods/tvm-npv.md states version 2, the registry has 3",
        "tvm.irr: docs/en/methods/tvm-irr.md states version none, the registry has 4",
        "rates.convert: docs/en/methods/rates-convert.md states version 1, 1, the registry has 1",
    ]


def test_a_theme_must_belong_to_a_registered_method() -> None:
    """ADR 0017 decision 6: the README lists themes, each the theme of an existing method."""
    lines = ["| `tvm.*` | Time value of money |", "| `real.*` | Real assets |"]
    assert docs_sync.theme_problems("README.md", lines, {"tvm", "dcf"}) == [
        "README.md:2: `real.*` is not a theme of any method"
    ]


def test_a_new_method_needs_no_shared_contract_page(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """ADR 0020: a pull request that adds a method (one line in registry.rs) documents it on its
    methodology page and in its own schema folder, never in a page shared by every method."""
    commit(
        branch,
        {
            "crates/fairmark-core/src/registry.rs": "// tvm::Duration\n",
            "crates/fairmark-core/src/tvm.rs": "// x\n",
            "docs/en/methods/tvm-duration.md": "# Duration\n",
            "schemas/tvm.duration/history.json": "{}\n",
        },
    )
    assert impact(monkeypatch, branch) == 0, capsys.readouterr().out


def test_a_registry_change_alone_still_needs_its_documentation(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    commit(branch, {"crates/fairmark-core/src/registry.rs": "// x\n"})
    assert impact(monkeypatch, branch) == 1
    assert "registry changed" in capsys.readouterr().out

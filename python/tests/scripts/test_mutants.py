"""Mutation testing tooling: exclusions file, per-module summary and the pull-request gate."""

from __future__ import annotations

import importlib.util
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any

import pytest

ROOT = Path(__file__).resolve().parents[3]
_spec = importlib.util.spec_from_file_location("mutants", ROOT / "scripts/mutants.py")
assert _spec and _spec.loader
mt = importlib.util.module_from_spec(_spec)
sys.modules["mutants"] = mt  # dataclasses resolve types through sys.modules
_spec.loader.exec_module(mt)

RATES = "crates/fairmark-core/src/rates.rs"
REAL_EXCLUSIONS = mt.EXCLUSIONS
REAL_CODEOWNERS = mt.CODEOWNERS


@pytest.fixture(autouse=True)
def hermetic(tmp_path_factory: pytest.TempPathFactory, monkeypatch: pytest.MonkeyPatch) -> None:
    """Tests read their own CODEOWNERS (owners x and salvo8519) and an empty exclusions file,
    not the committed ones, whose state depends on reviews in progress."""
    d = tmp_path_factory.mktemp("repo")
    (d / "CODEOWNERS").write_text("/crates/ @x @salvo8519\n", encoding="utf-8")
    (d / "equivalent.toml").write_text("", encoding="utf-8")
    monkeypatch.setattr(mt, "CODEOWNERS", d / "CODEOWNERS")
    monkeypatch.setattr(mt, "EXCLUSIONS", d / "equivalent.toml")


def outcome(file: str, line: int, function: str, mutation: str, summary: str) -> dict[str, Any]:
    return {
        "scenario": {
            "Mutant": {
                "name": f"{file}:{line}:5: {mutation}",
                "package": "fairmark-core",
                "file": file,
                "function": {"function_name": function, "return_type": "", "span": {}},
                "span": {"start": {"line": line, "column": 5}, "end": {"line": line, "column": 9}},
                "replacement": "",
                "genre": "BinaryOperator",
            }
        },
        "summary": summary,
    }


def write_run(directory: Path, outcomes: list[dict[str, Any]], baseline: str = "Success") -> Path:
    out = directory / "mutants.out"
    out.mkdir(parents=True)
    data = {"outcomes": [{"scenario": "Baseline", "summary": baseline}, *outcomes]}
    (out / "outcomes.json").write_text(json.dumps(data), encoding="utf-8")
    return out


def exclusions(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, body: str) -> None:
    path = tmp_path / "equivalent.toml"
    path.write_text(body, encoding="utf-8")
    monkeypatch.setattr(mt, "EXCLUSIONS", path)


def test_module_names() -> None:
    assert mt.module_of("crates/fairmark-core/src/dcf/engine.rs") == "dcf/engine"
    assert mt.module_of("crates/fairmark-core/src/tv/mod.rs") == "tv"
    assert mt.module_of("crates/fairmark-core/src/tvm.rs") == "tvm"


def test_committed_exclusions_file_is_valid(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(mt, "CODEOWNERS", REAL_CODEOWNERS)
    entries, problems = mt.load_exclusions(REAL_EXCLUSIONS)
    assert problems == []
    assert all(e.reason and e.reviewer for e in entries)


def test_entry_needs_reason_reviewer_and_one_function(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    exclusions(
        tmp_path,
        monkeypatch,
        f'[[equivalent]]\nfile = "{RATES}"\nmutation = "replace + with - in f"\nreason = ""\n',
    )
    _, problems = mt.load_exclusions()
    assert any(
        all(key in p for key in ("function", "line", "reason", "reviewer")) for p in problems
    )


def test_entry_outside_the_core_is_rejected(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    exclusions(
        tmp_path,
        monkeypatch,
        '[[equivalent]]\nfile = "crates/fairmark-cli/src/main.rs"\nfunction = "main"\n'
        'mutation = "replace main with ()"\nline = 1\nreason = "r"\nreviewer = "x"\n',
    )
    _, problems = mt.load_exclusions()
    assert any("under crates/fairmark-core/src/" in p for p in problems)


@pytest.mark.parametrize(
    ("reviewer", "valid"),
    [
        ("salvo8519", True),
        ("x", True),
        ("a-b-1", False),  # a valid login, but not a maintainer
        ("pending", False),
        ("coordinator review pending", False),
        ("pending: maintainer", False),
        ("@salvo8519", False),
        ("", False),
    ],
)
def test_reviewer_must_be_a_github_login(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, reviewer: str, valid: bool
) -> None:
    exclusions(
        tmp_path,
        monkeypatch,
        f'[[equivalent]]\nfile = "{RATES}"\nfunction = "f"\n'
        f'mutation = "replace + with - in f"\nline = 1\nreason = "r"\nreviewer = "{reviewer}"\n',
    )
    _, problems = mt.load_exclusions()
    rejected = any(
        "reviewer must be the GitHub login" in p or "missing or empty" in p for p in problems
    )
    assert rejected is not valid


def test_maintainers_are_the_owners_in_codeowners(tmp_path: Path) -> None:
    assert "salvo8519" in mt.maintainers(REAL_CODEOWNERS)
    path = tmp_path / "CODEOWNERS"
    path.write_text(
        "# Owners\n/src/  @alice @org/team  # @mallory in a comment\n/docs/ @bob\n",
        encoding="utf-8",
    )
    assert mt.maintainers(path) == {"alice", "bob"}


def test_gate_fails_on_missed_and_passes_when_recorded_as_equivalent(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    missed = "replace <= with < in f"
    run = write_run(
        tmp_path / "run",
        [
            outcome(RATES, 10, "f", missed, "MissedMutant"),
            outcome(RATES, 12, "f", "replace + with - in f", "CaughtMutant"),
            outcome(RATES, 14, "g", "replace g -> u32 with 0", "Unviable"),
        ],
    )
    exclusions(tmp_path, monkeypatch, "equivalent = []\n")
    assert mt.main(["summary", str(run), "--gate"]) == 1
    text = capsys.readouterr().out
    assert "| rates | 3 | 1 | 1 | 0 | 1 | 0 | 0 |" in text
    assert f"{RATES}:10: {missed}" in text

    exclusions(
        tmp_path,
        monkeypatch,
        f'[[equivalent]]\nfile = "{RATES}"\nfunction = "f"\nmutation = "{missed}"\n'
        'line = 10\nreason = "both branches return the same value at the boundary"\n'
        'reviewer = "x"\n',
    )
    assert mt.main(["summary", str(run), "--gate"]) == 0
    assert "| rates | 3 | 1 | 0 | 1 | 1 | 0 | 0 |" in capsys.readouterr().out


def test_entry_pinned_to_a_line_matches_only_that_line(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    mutation = "replace + with - in f"
    run = write_run(
        tmp_path / "run",
        [
            outcome(RATES, 10, "f", mutation, "MissedMutant"),
            outcome(RATES, 20, "f", mutation, "MissedMutant"),
        ],
    )
    exclusions(
        tmp_path,
        monkeypatch,
        f'[[equivalent]]\nfile = "{RATES}"\nfunction = "f"\nmutation = "{mutation}"\n'
        'line = 10\nreason = "r"\nreviewer = "x"\n',
    )
    assert mt.main(["summary", str(run), "--gate"]) == 1


def entry(function: str, mutation: str, line: int = 10) -> str:
    return (
        f'[[equivalent]]\nfile = "{RATES}"\nfunction = "{function}"\nmutation = "{mutation}"\n'
        f'line = {line}\nreason = "r"\nreviewer = "x"\n'
    )


def test_stale_entry_is_reported_when_its_mutant_is_caught(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    mutation = "replace <= with < in f"
    run = write_run(tmp_path / "run", [outcome(RATES, 10, "f", mutation, "CaughtMutant")])
    exclusions(tmp_path, monkeypatch, entry("f", mutation))
    assert mt.main(["summary", str(run), "--full"]) == 0
    text = capsys.readouterr().out
    assert "match no missed mutant" in text
    assert mutation in text.split("match no missed mutant", 1)[1]


def test_entry_still_equivalent_is_not_stale(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    mutation = "replace <= with < in f"
    run = write_run(tmp_path / "run", [outcome(RATES, 10, "f", mutation, "MissedMutant")])
    exclusions(tmp_path, monkeypatch, entry("f", mutation))
    assert mt.main(["summary", str(run), "--full", "--gate"]) == 0
    assert "match no missed mutant" not in capsys.readouterr().out


@pytest.mark.parametrize(
    ("function", "mutation", "accepted"),
    [
        ("f", "replace <= with < in f", True),
        ("Outputs::note", "delete match arm Basis::Gross in Outputs::note", True),
        ("f", "replace f -> Result<Decimal> with Ok(Default::default())", True),
        ("f", "replace f with ()", True),
        ("f", "replace <= with < in g", False),
        ("f", "replace <= with < in ff", False),
        ("f", "replace g -> u32 with 0", False),
    ],
)
def test_mutation_must_belong_to_its_function(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, function: str, mutation: str, accepted: bool
) -> None:
    exclusions(tmp_path, monkeypatch, entry(function, mutation))
    _, problems = mt.load_exclusions()
    assert (problems == []) is accepted, problems


def test_line_is_required_and_duplicates_are_rejected(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    no_line = f'[[equivalent]]\nfile = "{RATES}"\nfunction = "f"\n'
    no_line += 'mutation = "replace + with - in f"\nreason = "r"\nreviewer = "x"\n'
    exclusions(tmp_path, monkeypatch, no_line)
    _, problems = mt.load_exclusions()
    assert any("line" in p for p in problems)

    twice = entry("f", "replace + with - in f") + entry("f", "replace + with - in f")
    exclusions(tmp_path, monkeypatch, twice)
    _, problems = mt.load_exclusions()
    assert any("duplicate" in p for p in problems)


def test_shards_are_merged_and_a_failing_baseline_fails(tmp_path: Path) -> None:
    a = write_run(tmp_path / "a", [outcome(RATES, 1, "f", "replace a", "CaughtMutant")])
    b = write_run(tmp_path / "b", [outcome(RATES, 2, "f", "replace b", "Timeout")])
    assert mt.main(["summary", str(a), str(b)]) == 0
    broken = write_run(tmp_path / "c", [], baseline="Failure")
    assert mt.main(["summary", str(a), str(broken)]) == 1


def test_missing_outcomes(tmp_path: Path) -> None:
    assert mt.main(["summary", str(tmp_path), "--gate", "--allow-empty"]) == 0
    with pytest.raises(SystemExit, match="did not complete"):
        mt.main(["summary", str(tmp_path)])


# ---------------------------------------------------------------- budget, rotation, coverage
# Issue #368: runs fit a time budget, the weekly slices cover the core, and an incomplete run
# fails explicitly.


def name(n: int) -> str:
    return f"{RATES}:{n}:5: replace a"


def test_committed_budget_file_is_valid() -> None:
    assert mt.budget_problems() == []
    assert mt.main(["check-slices"]) == 0


def budget_file(tmp_path: Path, slices: str) -> Path:
    path = tmp_path / "budget.toml"
    path.write_text(
        "[estimate]\nseconds_per_mutant = 30\nbaseline_minutes = 3\nsetup_minutes = 10\n"
        "headroom_percent = 0\n"
        "[pr]\nrun_minutes = 30\nmax_shards = 8\n[weekly]\nrun_minutes = 45\nmax_shards = 4\n"
        + slices,
        encoding="utf-8",
    )
    return path


def test_every_source_file_is_in_exactly_one_slice(tmp_path: Path) -> None:
    src = tmp_path / "src"
    (src / "tv").mkdir(parents=True)
    for f in ("lib.rs", "tvm.rs", "tv/gordon.rs"):
        (src / f).write_text("", encoding="utf-8")
    ok = budget_file(
        tmp_path,
        '[[slice]]\nname = "a"\nfiles = ["lib.rs", "tvm.rs"]\n'
        '[[slice]]\nname = "b"\nfiles = ["tv/*.rs"]\nparts = 2\n',
    )
    assert mt.budget_problems(ok, src) == []
    assert [s.label for s in mt.load_slices(ok)] == ["a", "b (part 1 of 2)", "b (part 2 of 2)"]
    gap = budget_file(tmp_path, '[[slice]]\nname = "a"\nfiles = ["lib.rs", "tv/*.rs"]\n')
    assert any("tvm.rs is in no slice" in p for p in mt.budget_problems(gap, src))
    twice = budget_file(
        tmp_path,
        '[[slice]]\nname = "a"\nfiles = ["*.rs", "tv/*.rs"]\n'
        '[[slice]]\nname = "b"\nfiles = ["tvm.rs"]\n',
    )
    assert any("tvm.rs is in more than one slice" in p for p in mt.budget_problems(twice, src))
    nothing = budget_file(tmp_path, '[[slice]]\nname = "a"\nfiles = ["*.rs", "tv/*.rs", "x.rs"]\n')
    assert any("x.rs matches no source file" in p for p in mt.budget_problems(nothing, src))


def test_mutants_per_shard_and_job_limit_follow_the_budget() -> None:
    b = mt.Budget(
        seconds_per_mutant=30, baseline_minutes=3, setup_minutes=10, run_minutes=45, max_shards=4
    )
    assert b.per_shard == 84  # (45 - 3) * 60 / 30
    assert b.timeout_minutes == 55


def test_headroom_reserves_time_for_slow_runners() -> None:
    """Issue #504: shards filled to the mean time per mutant overran on slow runners (#496 and
    #497). The plan divides by the time per mutant raised by `headroom_percent`, in integers."""
    b = mt.Budget(30, 3, 10, 45, 4, headroom_percent=50)
    assert b.per_shard == 56  # floor((45 - 3) x 60 x 100 / (30 x 150))
    committed = mt.load_budget("pr")
    # Issue #544: floor((30 - 4) x 60 x 100 / (70 x 175)) = 12: 186 s of baseline and 12 mutants
    # at 115 s, the slowest runner measured (shard 10 of the nightly run 51314900802), take
    # 1566 s of the 1800 s of a shard.
    assert (committed.headroom_percent, committed.per_shard) == (75, 12)
    assert 186 + committed.per_shard * 115 <= 30 * 60 - 120


@pytest.mark.parametrize("value", ["-1", "101", "true", '"35"'])
def test_headroom_is_a_percentage(tmp_path: Path, value: str) -> None:
    src = tmp_path / "src"
    src.mkdir()
    (src / "lib.rs").write_text("", encoding="utf-8")
    path = tmp_path / "budget.toml"
    path.write_text(
        "[estimate]\nseconds_per_mutant = 30\nbaseline_minutes = 3\nsetup_minutes = 10\n"
        f"headroom_percent = {value}\n[pr]\nrun_minutes = 30\nmax_shards = 8\n"
        '[weekly]\nrun_minutes = 45\nmax_shards = 4\n[[slice]]\nname = "a"\nfiles = ["lib.rs"]\n',
        encoding="utf-8",
    )
    assert mt.budget_problems(path, src) == [
        "[estimate] headroom_percent must be an integer from 0 to 100"
    ]


@pytest.mark.parametrize(("m", "shards"), [(1, 1), (1, 4), (3, 1), (3, 2), (4, 3)])
def test_shard_of_a_part_is_round_robin_within_the_part(m: int, shards: int) -> None:
    """Shard j of S of part k of m selects exactly round-robin shard j of S of part k."""
    items = list(range(47))
    for k in range(m):
        part_items = [i for i in items if i % m == k]
        for j in range(shards):
            a, n = (
                int(x) for x in mt.shard_arg(j, shards, f"{k}/{m}" if m > 1 else None).split("/")
            )
            got = [i for i in items if i % n == a]
            want = [x for t, x in enumerate(part_items) if t % shards == j]
            assert got == want


def test_plan_sizes_the_shards_and_refuses_more_than_the_budget(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    listed = tmp_path / "all.txt"
    listed.write_text("".join(name(i) + "\n" for i in range(100)), encoding="utf-8")
    out = tmp_path / "out"
    assert (
        mt.main(
            [
                "plan",
                "--kind",
                "weekly",
                "--list",
                str(listed),
                "--part",
                "1/3",
                "--github-output",
                str(out),
                "--shards-file",
                str(tmp_path / "s.txt"),
            ]
        )
        == 0
    )
    plan = json.loads(capsys.readouterr().out)
    # floor((60 - 4) x 60 x 100 / (70 x 175)) = 27 mutants a shard with the budget of
    # tests/mutants/budget.toml, so 100 mutants need 4 shards: shard j of part 1 of 3 is shard
    # 3 j + 1 of 12.
    assert (plan["mutants"], plan["shards"], plan["per_shard"]) == (100, 4, 27)
    assert [m["shard"] for m in plan["matrix"]] == ["1/12", "4/12", "7/12", "10/12"]
    assert "shards=4" in out.read_text(encoding="utf-8")
    assert (tmp_path / "s.txt").read_text(encoding="utf-8") == "0 1/12\n1 4/12\n2 7/12\n3 10/12\n"
    # 163 mutants need 7 shards of 27, one more than the 6 of the weekly budget.
    listed.write_text("".join(name(i) + "\n" for i in range(163)), encoding="utf-8")
    assert mt.main(["plan", "--kind", "weekly", "--list", str(listed)]) == 1
    assert "Split this slice" in capsys.readouterr().err
    empty = tmp_path / "none.txt"
    empty.write_text("", encoding="utf-8")
    assert mt.main(["plan", "--kind", "pr", "--list", str(empty)]) == 0
    assert json.loads(capsys.readouterr().out)["shards"] == 0


# ADR 0021 D3 and its amendment of 2026-12-21: the advisory run of a pull request takes 30-minute
# shards up to 6, then 60-minute shards up to 6 (162 mutants); above that it tests the first 6
# of the 60-minute shards and leaves the rest to the nightly run, never silently. Budget of
# tests/mutants/budget.toml (issue #544): 12 mutants a 30-minute shard, 27 a 60-minute shard.


@pytest.mark.parametrize(
    ("mutants", "shards", "run_minutes"),
    [
        (0, 0, 30),
        (1, 1, 30),
        (72, 6, 30),  # 6 shards of 12: the last count of 30-minute shards
        (73, 3, 60),  # 7 shards of 12 would exceed 6: 3 shards of 27
        (135, 5, 60),  # 5 shards of 27
        (162, 6, 60),  # 6 shards of 27: the capacity of the advisory run
    ],
)
def test_pr_plan_scales_to_long_shards_before_it_fails(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    mutants: int,
    shards: int,
    run_minutes: int,
) -> None:
    listed = tmp_path / "all.txt"
    listed.write_text("".join(name(i) + "\n" for i in range(mutants)), encoding="utf-8")
    out = tmp_path / "out"
    assert (
        mt.main(["plan", "--kind", "pr", "--list", str(listed), "--github-output", str(out)]) == 0
    )
    plan = json.loads(capsys.readouterr().out)
    assert (plan["mutants"], plan["shards"], plan["run_minutes"]) == (mutants, shards, run_minutes)
    assert plan["timeout_minutes"] == run_minutes + 10
    assert plan["per_shard"] == (12 if run_minutes == 30 else 27)
    written = out.read_text(encoding="utf-8")
    assert f"run_minutes={run_minutes}\n" in written
    assert f"timeout_minutes={run_minutes + 10}\n" in written


def test_pr_plan_above_the_capacity_tests_a_part_and_says_so(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """Pull request #496 (232 mutants): 9 round-robin shards of at most 27 would be needed; the
    advisory run takes the first 6 (156 mutants) and leaves 76 to the nightly run."""
    listed = tmp_path / "all.txt"
    listed.write_text("".join(name(i) + "\n" for i in range(232)), encoding="utf-8")
    out = tmp_path / "out"
    args = ["plan", "--kind", "pr", "--list", str(listed), "--github-output", str(out)]
    assert mt.main([*args, "--shards-file", str(tmp_path / "s.txt")]) == 0
    captured = capsys.readouterr()
    plan = json.loads(captured.out)
    assert (plan["mutants"], plan["shards"], plan["run_minutes"], plan["per_shard"]) == (
        232,
        6,
        60,
        27,
    )
    assert (plan["tested"], plan["untested"]) == (156, 76)
    assert [m["shard"] for m in plan["matrix"]] == [f"{j}/9" for j in range(6)]
    assert "untested=76\n" in out.read_text(encoding="utf-8")
    assert (
        "Partial run: 232 mutants need 9 shards of 27 (60 minutes each), more than the 6 of the "
        "pr budget; this run tests 156 in 6 shards, and the 76 others are left to the nightly run "
        "on main."
    ) in captured.err
    # A shard of the partial run holds at most 27 mutants (round-robin over 9).
    sizes = [232 // 9 + (1 if j < 232 % 9 else 0) for j in range(6)]
    assert max(sizes) <= 27 and sum(sizes) == 156


def test_nightly_plan_above_its_capacity_asks_to_split(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    listed = tmp_path / "all.txt"
    listed.write_text("".join(name(i) + "\n" for i in range(433)), encoding="utf-8")
    assert mt.main(["plan", "--kind", "nightly", "--list", str(listed)]) == 1
    err = capsys.readouterr().err
    assert "433 mutants need 17 shards of 27 mutants (60 minutes each)" in err
    assert "more than the 16 of the nightly budget (432 mutants, tests/mutants/budget.toml)" in err
    assert "first commit after the covered range" in err


def test_shard_plan_prefers_the_short_run() -> None:
    b = mt.Budget(
        seconds_per_mutant=30,
        baseline_minutes=3,
        setup_minutes=10,
        run_minutes=30,
        max_shards=2,
        long_run_minutes=60,
    )
    # (30 - 3) x 60 / 30 = 54 mutants a short shard; (60 - 3) x 60 / 30 = 114 a long one.
    assert mt.shard_plan(108, b) == (b, 2)
    long = mt.shard_plan(109, b)
    assert long is not None and long[1] == 1 and long[0].run_minutes == 60
    assert mt.shard_plan(228, b) is not None
    assert mt.shard_plan(229, b) is None
    weekly = mt.Budget(30, 3, 10, 30, 2)
    assert mt.shard_plan(109, weekly) is None  # no long run: the weekly budget never scales


def test_long_run_minutes_is_for_pull_requests_and_longer_than_the_run(tmp_path: Path) -> None:
    src = tmp_path / "src"
    src.mkdir()
    (src / "lib.rs").write_text("", encoding="utf-8")
    slices = '[[slice]]\nname = "a"\nfiles = ["lib.rs"]\n'

    def problems(pr: str, weekly: str = "run_minutes = 45\nmax_shards = 4\n") -> list[str]:
        path = tmp_path / "budget.toml"
        path.write_text(
            "[estimate]\nseconds_per_mutant = 30\nbaseline_minutes = 3\nsetup_minutes = 10\n"
            "headroom_percent = 0\n"
            f"[pr]\n{pr}[weekly]\n{weekly}{slices}",
            encoding="utf-8",
        )
        found: list[str] = mt.budget_problems(path, src)
        return found

    assert problems("run_minutes = 30\nlong_run_minutes = 60\nmax_shards = 16\n") == []
    assert problems("run_minutes = 30\nmax_shards = 16\n") == []
    assert problems("run_minutes = 30\nlong_run_minutes = 30\nmax_shards = 16\n") == [
        "[pr] long_run_minutes must exceed run_minutes"
    ]
    assert problems(
        "run_minutes = 30\nmax_shards = 16\n",
        "run_minutes = 45\nlong_run_minutes = 60\nmax_shards = 4\n",
    ) == ["[weekly]: unknown keys ['long_run_minutes']"]


def test_committed_budgets_of_pull_requests_and_nightly_runs() -> None:
    pr = mt.load_budget("pr")
    assert (pr.run_minutes, pr.long_run_minutes, pr.max_shards, pr.partial) == (30, 60, 6, True)
    assert mt.shard_plan(162, pr) is not None and mt.shard_plan(163, pr) is None
    nightly = mt.load_budget("nightly")
    assert (nightly.run_minutes, nightly.long_run_minutes, nightly.max_shards) == (30, 60, 16)
    assert nightly.partial is False
    assert mt.shard_plan(432, nightly) is not None and mt.shard_plan(433, nightly) is None


def test_partial_is_for_pull_requests_only(tmp_path: Path) -> None:
    src = tmp_path / "src"
    src.mkdir()
    (src / "lib.rs").write_text("", encoding="utf-8")
    path = tmp_path / "budget.toml"
    path.write_text(
        "[estimate]\nseconds_per_mutant = 30\nbaseline_minutes = 3\nsetup_minutes = 10\n"
        "headroom_percent = 0\n[pr]\nrun_minutes = 30\nmax_shards = 6\npartial = 1\n"
        "[nightly]\nrun_minutes = 30\nmax_shards = 16\npartial = true\n"
        '[weekly]\nrun_minutes = 45\nmax_shards = 4\n[[slice]]\nname = "a"\nfiles = ["lib.rs"]\n',
        encoding="utf-8",
    )
    assert mt.budget_problems(path, src) == [
        "[pr] partial must be true or false",
        "[nightly]: unknown keys ['partial']",
    ]


# ADR 0021 D2, amended on 2026-12-21 and 2026-12-27: the gate job keeps its name (the ruleset
# requires it) but no longer waits for the mutation run, which is advisory on pull requests; the
# nightly run on main and the release gate enforce mutation testing. The gate succeeds on every
# pull request and its summary says whether it saw a draft. Its script is inline bash in ci.yml;
# the test runs that exact script.


def gate_job() -> dict[str, Any]:
    import yaml

    ci = yaml.safe_load((ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8"))
    job: dict[str, Any] = ci["jobs"]["mutants-gate"]
    return job


def run_gate(draft: str, summary: Path) -> subprocess.CompletedProcess[str]:
    (step,) = gate_job()["steps"]
    env = {**os.environ, "DRAFT": draft, "GITHUB_STEP_SUMMARY": str(summary)}
    return subprocess.run(
        ["bash", "-e", "-c", step["run"]], env=env, capture_output=True, text=True, check=False
    )


def test_gate_job_does_not_wait_for_the_mutation_run() -> None:
    job = gate_job()
    assert job["name"] == "Mutation testing · gate"
    assert job["if"] == "github.event_name == 'pull_request'"
    assert "needs" not in job  # the pull request gate stays within minutes
    (step,) = job["steps"]  # no checkout: nothing of the pull request runs in the gate
    assert "uses" not in step
    assert step["env"] == {"DRAFT": "${{ github.event.pull_request.draft }}"}


# The gate runs on ubuntu-latest. On Windows `bash` may be the WSL launcher without a
# distribution, which fails instead of running the script: the Linux jobs test it.
@pytest.mark.skipif(
    os.name != "posix" or shutil.which("bash") is None, reason="the gate script is POSIX bash"
)
@pytest.mark.parametrize(
    ("draft", "words"),
    [
        ("true", ["Draft: mutation run starts when marked ready"]),
        ("false", ["Ready.", "advisory", "nightly"]),
        ("", ["Draft: mutation run starts when marked ready"]),  # unknown: never "Ready"
    ],
)
def test_gate_succeeds_and_says_what_it_saw(tmp_path: Path, draft: str, words: list[str]) -> None:
    summary = tmp_path / "summary.md"
    done = run_gate(draft, summary)
    assert done.returncode == 0, done
    text = summary.read_text(encoding="utf-8")
    assert text == done.stdout
    for word in words:
        assert word in text


# ADR 0021 D6: the summary writes result.json, which `release.py ready` reads.


def test_summary_writes_the_result_of_a_weekly_slice(tmp_path: Path) -> None:
    run = write_run(
        tmp_path / "s0",
        [
            outcome(RATES, 10, "f", "replace + with - in f", "CaughtMutant"),
            outcome(RATES, 11, "f", "replace < with <= in f", "MissedMutant"),
            outcome(RATES, 12, "f", "replace f -> u32 with 0", "Unviable"),
        ],
    )
    result = tmp_path / "result.json"
    args = ["summary", str(run), "--json", str(result), "--slice-index", "4"]
    args += ["--slice-label", "dates", "--commit", "abc1234", "--coverage", "complete"]
    args += ["--slice-files", "crates/fairmark-core/src/dates.rs"]
    assert mt.main(args) == 0
    data = json.loads(result.read_text(encoding="utf-8"))
    assert data == {
        "version": 1,
        "kind": "weekly",
        "base": "",
        "slice_index": 4,
        "slice_label": "dates",
        "files": ["crates/fairmark-core/src/dates.rs"],
        "commit": "abc1234",
        "coverage_complete": True,
        "untested": 0,
        "deferred_commits": 0,
        "baseline_ok": True,
        "counts": {
            "caught": 1,
            "missed": 1,
            "equivalent": 0,
            "unviable": 1,
            "timeout": 0,
            "failure": 0,
        },
        "unexplained": [f"{RATES}:11: replace < with <= in f"],
    }


def test_summary_writes_the_result_of_a_nightly_run(tmp_path: Path) -> None:
    """ADR 0021 amendment of 2026-12-21: the nightly run on main records the range it tested."""
    run = write_run(
        tmp_path / "s0", [outcome(RATES, 10, "f", "replace + with - in f", "CaughtMutant")]
    )
    result = tmp_path / "result.json"
    args = ["summary", str(run), "--json", str(result), "--kind", "nightly", "--base", "a" * 40]
    args += ["--slice-label", "nightly", "--commit", "b" * 40, "--slice-files", RATES]
    assert mt.main(args) == 0
    data = json.loads(result.read_text(encoding="utf-8"))
    assert (data["kind"], data["base"], data["commit"]) == ("nightly", "a" * 40, "b" * 40)
    assert (data["slice_label"], data["files"], data["unexplained"]) == ("nightly", [RATES], [])


@pytest.mark.parametrize(("mutants", "shards"), [(12, 1), (192, 16), (193, 8), (432, 16)])
def test_nightly_plan_keeps_the_full_scaling(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], mutants: int, shards: int
) -> None:
    listed = tmp_path / "all.txt"
    listed.write_text("".join(name(i) + "\n" for i in range(mutants)), encoding="utf-8")
    assert mt.main(["plan", "--kind", "nightly", "--list", str(listed)]) == 0
    assert json.loads(capsys.readouterr().out)["shards"] == shards
    listed.write_text("".join(name(i) + "\n" for i in range(433)), encoding="utf-8")
    assert mt.main(["plan", "--kind", "nightly", "--list", str(listed)]) == 1
    assert "first commit after the covered range" in capsys.readouterr().err


def test_summary_of_a_partial_run_says_what_was_not_tested(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    run = write_run(
        tmp_path / "s0", [outcome(RATES, 10, "f", "replace + with - in f", "CaughtMutant")]
    )
    result = tmp_path / "result.json"
    args = [
        "summary",
        str(run),
        "--gate",
        "--untested",
        "33",
        "--json",
        str(result),
        "--kind",
        "pr",
    ]
    assert mt.main(args) == 0  # the tested part is clean: the advisory check passes
    out = capsys.readouterr().out
    assert "### Coverage partial" in out
    assert "33 mutants of the changed lines were not tested in this run" in out
    assert "The nightly run on main tests them" in out
    data = json.loads(result.read_text(encoding="utf-8"))
    assert data["coverage_complete"] is False and data["untested"] == 33


def test_summary_json_records_incomplete_coverage(tmp_path: Path) -> None:
    run = write_run(tmp_path / "s0", [])
    result = tmp_path / "result.json"
    assert mt.main(["summary", str(run), "--json", str(result), "--coverage", "incomplete"]) == 0
    data = json.loads(result.read_text(encoding="utf-8"))
    assert data["coverage_complete"] is False
    assert data["slice_index"] is None and data["slice_label"] == ""


# Issue #485: every weekly slice fits its shards, checked in `just lint` from committed counts.


def core_sources(tmp_path: Path) -> Path:
    """A source tree of the core: a.rs, b.rs and tv/c.rs."""
    src = tmp_path / "src"
    (src / "tv").mkdir(parents=True)
    for f in ("a.rs", "b.rs", "tv/c.rs"):
        (src / f).write_text(f"// {f}\n", encoding="utf-8")
    return src


def listing(**per_file: int) -> list[str]:
    """Names of `cargo mutants --list`: `a=3` gives three mutants of a.rs (tv_c for tv/c.rs)."""
    return [
        f"{mt.CORE_SRC}{f.replace('_', '/')}.rs:{i + 1}:5: replace x"
        for f, n in per_file.items()
        for i in range(n)
    ]


def test_counts_come_from_the_listing_with_every_file(tmp_path: Path) -> None:
    src = core_sources(tmp_path)
    counts = mt.count_mutants(listing(a=3, tv_c=2), src)
    assert {f.removeprefix(mt.CORE_SRC): n for f, n in counts.items()} == {
        "a.rs": 3,
        "b.rs": 0,  # a file without mutants still has a count
        "tv/c.rs": 2,
    }
    with pytest.raises(SystemExit, match="outside the source files"):
        mt.count_mutants(listing(z=1), src)


def test_a_slice_or_part_that_does_not_fit_its_weekly_shards_is_named(tmp_path: Path) -> None:
    """Weekly budget of `budget_file`: floor((45 - 3) x 60 / 30) = 84 mutants a shard, 4 shards,
    so at most 336 mutants a slice or a part."""
    src = core_sources(tmp_path)
    path = budget_file(
        tmp_path,
        '[[slice]]\nname = "small"\nfiles = ["a.rs"]\n'
        '[[slice]]\nname = "wide"\nfiles = ["b.rs", "tv/*.rs"]\nparts = 2\n',
    )
    budget = mt.load_budget("weekly", path)

    def fits(**per_file: int) -> list[Any]:
        return mt.slice_fits(mt.count_mutants(listing(**per_file), src), path, src)

    ok = fits(a=336, b=600, tv_c=73)  # the wide slice: parts of 337 and 336 mutants
    assert [(f.slice.label, f.mutants, f.shards) for f in ok] == [
        ("small", 336, 4),
        ("wide (part 1 of 2)", 337, 5),
        ("wide (part 2 of 2)", 336, 4),
    ]
    problems = mt.fit_problems(ok, budget)
    assert problems == [
        "slice 'wide (part 1 of 2)': 337 mutants need 5 shards of 84 (45 minutes each at 30 s "
        "a mutant), more than the 4 of the weekly budget (336 mutants): raise its parts or move "
        "files to another slice"
    ]
    assert mt.fit_problems(fits(a=336, b=600, tv_c=72), budget) == []
    assert len(mt.fit_problems(fits(a=337, b=0, tv_c=0), budget)) == 1


def test_a_slice_above_its_fill_share_warns_and_still_fits(tmp_path: Path) -> None:
    """`fill_percent` of [weekly]: with 90, a slice of the budget of `budget_file` (336 mutants)
    above 302 mutants is reported as a warning, not a problem: a pull request that adds a few
    lines to one of its files is not stopped; it fails only above 336."""
    src = core_sources(tmp_path)
    path = budget_file(tmp_path, '[[slice]]\nname = "all"\nfiles = ["*.rs", "tv/*.rs"]\n')
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace("max_shards = 4\n", "max_shards = 4\nfill_percent = 90\n"))
    budget = mt.load_budget("weekly", path)
    assert budget.fill_percent == 90

    def fits(n: int) -> list[Any]:
        return mt.slice_fits(mt.count_mutants(listing(a=n), src), path, src)

    assert mt.fill_warnings(fits(302), budget) == []
    assert mt.fill_warnings(fits(303), budget) == [
        "slice 'all': 303 mutants, more than 302 (90 % of the 336 of the weekly budget): it "
        "still fits, but has little room to grow; raise its parts or move files to another slice"
    ]
    assert mt.fit_problems(fits(336), budget) == []
    assert mt.fill_warnings(fits(337), budget) == []  # a problem, not a warning
    assert len(mt.fit_problems(fits(337), budget)) == 1
    assert mt.budget_problems(path, src) == []
    bad = path.read_text(encoding="utf-8").replace("fill_percent = 90", "fill_percent = 120")
    path.write_text(bad, encoding="utf-8")
    assert "[weekly] fill_percent must be an integer from 50 to 100" in mt.budget_problems(
        path, src
    )
    assert mt.load_budget("weekly", budget_file(tmp_path, "")).fill_percent == 100


@pytest.fixture
def slices_core(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A budget with one slice of the whole core in two parts (336 mutants a part at most)."""
    src = core_sources(tmp_path)
    path = budget_file(
        tmp_path, '[[slice]]\nname = "core"\nfiles = ["*.rs", "tv/*.rs"]\nparts = 2\n'
    )
    monkeypatch.setattr(mt, "BUDGET", path)
    monkeypatch.setattr(mt, "SRC", src)
    return tmp_path


def test_check_slices_fails_on_a_slice_that_does_not_fit_the_listed_mutants(
    slices_core: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    listed = slices_core / "list.txt"
    listed.write_text("\n".join(listing(a=300, b=300, tv_c=72)) + "\n", encoding="utf-8")
    assert mt.main(["check-slices", "--list", str(listed), "--table"]) == 0
    out = capsys.readouterr().out
    assert "| core (part 1 of 2) | 336 | 4 |" in out
    assert "every slice fits 4 shards of 84 mutants" in out
    listed.write_text("\n".join(listing(a=300, b=300, tv_c=73)) + "\n", encoding="utf-8")
    assert mt.main(["check-slices", "--list", str(listed)]) == 1
    err = capsys.readouterr().err
    assert "slice 'core (part 1 of 2)': 337 mutants need 5 shards of 84" in err


def test_without_cargo_mutants_only_the_coverage_is_checked_unless_required(
    slices_core: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setattr(mt.shutil, "which", lambda _: None)

    def no_listing() -> list[str]:
        raise AssertionError("cargo-mutants must not run")

    monkeypatch.setattr(mt, "list_mutants", no_listing)
    assert mt.main(["check-slices"]) == 0
    out = capsys.readouterr().out.strip()
    assert out.startswith("cargo-mutants is not installed: the slices cover the core")
    assert len(out.splitlines()) == 1
    assert mt.main(["check-slices", "--require-cargo-mutants"]) == 1
    assert "cargo-mutants is not installed" in capsys.readouterr().err
    # The coverage of the slices is still checked without cargo-mutants.
    (slices_core / "src" / "d").mkdir()
    (slices_core / "src" / "d" / "e.rs").write_text("", encoding="utf-8")
    assert mt.main(["check-slices"]) == 1
    assert "d/e.rs is in no slice" in capsys.readouterr().err


def test_another_cargo_mutants_version_is_noted_or_refused_when_required(
    slices_core: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setattr(mt, "cargo_mutants_version", lambda: "0.0.1")
    monkeypatch.setattr(mt, "list_mutants", lambda: [])
    assert mt.main(["check-slices", "--require-cargo-mutants"]) == 1
    err = capsys.readouterr().err
    assert (
        f"cargo-mutants 0.0.1 is installed, but the pinned version is {mt.CARGO_MUTANTS_VERSION}"
        in err
    )
    assert mt.main(["check-slices"]) == 0
    assert capsys.readouterr().out.startswith("Note: cargo-mutants 0.0.1 is installed")


def test_the_slice_of_a_week_rotates_through_the_cycle() -> None:
    n = len(mt.load_slices())
    monday = mt.dt.date(2026, 11, 23)
    first = mt.week_number(monday)
    assert mt.week_number(monday + mt.dt.timedelta(days=6)) == first  # Sunday, same week
    assert mt.week_number(monday + mt.dt.timedelta(days=7)) == first + 1
    assert mt.week_number(mt.EPOCH_MONDAY) == 0
    seen = {(mt.week_number(monday + mt.dt.timedelta(weeks=w))) % n for w in range(n)}
    assert seen == set(range(n))


def test_a_shard_that_stops_early_lists_its_untested_mutants(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    expected = tmp_path / "shard-0.txt"
    expected.write_text("".join(name(i) + "\n" for i in (1, 2, 3)), encoding="utf-8")
    out = write_run(tmp_path / "run", [outcome(RATES, 1, "f", "replace a", "CaughtMutant")])
    args = ["coverage", str(expected), str(out), "--run-minutes", "45"]
    assert mt.main([*args, "--exit-status", "124"]) == 1
    text = capsys.readouterr().out
    assert "Mutation coverage incomplete" in text
    assert "the time budget of 45 minutes was reached" in text
    assert f"- `{name(2)}`" in text and f"- `{name(3)}`" in text and name(1) + "`" not in text
    status = json.loads((out / mt.STATUS_FILE).read_text(encoding="utf-8"))
    assert (status["expected"], status["tested"]) == (3, 1)
    expected.write_text(name(1) + "\n", encoding="utf-8")
    assert mt.main([*args, "--exit-status", "0"]) == 0


def run_jobs(tmp_path: Path, jobs: list[tuple[int, str, str]]) -> Path:
    path = tmp_path / "jobs.json"
    data = {
        "jobs": [
            {"id": i, "name": f"Mutation testing · weekly slice / {n}", "conclusion": c}
            for i, n, c in jobs
        ]
    }
    path.write_text(json.dumps(data), encoding="utf-8")
    return path


def test_completeness_tells_a_lost_runner_from_a_timeout(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    plan = tmp_path / "plan"
    plan.mkdir()
    (plan / "plan.json").write_text(json.dumps({"mutants": 4, "shards": 4}), encoding="utf-8")
    for shard in range(4):
        (plan / f"shard-{shard}.txt").write_text(name(shard) + "\n", encoding="utf-8")
    shards = tmp_path / "shards"
    # Shard 0 complete; shard 1 lost its runner; shard 2 hit the job limit; shard 3 stopped at
    # its time budget and wrote its status.
    # One artifact is extracted into shards/ directly, several into shards/<artifact>/.
    done = write_run(shards / "shard-0", [outcome(RATES, 0, "f", "replace a", "CaughtMutant")])
    (done / mt.STATUS_FILE).write_text(json.dumps({"reason": "complete"}), encoding="utf-8")
    stopped = shards / "mutants-shard-3" / "shard-3" / "mutants.out"
    stopped.mkdir(parents=True)
    reason = "timeout: the time budget of 45 minutes was reached"
    (stopped / mt.STATUS_FILE).write_text(json.dumps({"reason": reason}), encoding="utf-8")
    jobs = run_jobs(
        tmp_path,
        [
            (10, "Shard 0 of 4", "success"),
            (11, "Shard 1 of 4", "failure"),
            (12, "Shard 2 of 4", "cancelled"),
            (13, "Shard 3 of 4", "failure"),
        ],
    )
    logs = tmp_path / "logs"
    logs.mkdir()
    # The texts of run 44972766259: the log of shard 4 (runner lost) and the annotations of
    # shard 0 (job time limit; its conclusion is "cancelled" and its log does not say why).
    (logs / "11.log").write_text(
        "2026-11-22T02:22:34.4004959Z ##[error]The runner has received a shutdown signal. "
        "This can happen when the runner service is stopped, or a manually started runner is "
        "canceled.\n2026-11-22T02:22:34.9627137Z ##[error]The operation was canceled.\n",
        encoding="utf-8",
    )
    (logs / "12.log").write_text(
        "2026-11-22T03:13:31.0000000Z ##[error]The operation was canceled.\n", encoding="utf-8"
    )
    pages = [
        [
            {"annotation_level": "failure", "message": "The operation was canceled."},
            {
                "annotation_level": "failure",
                "message": "The job has exceeded the maximum execution time of 1h30m0s",
            },
            {"annotation_level": "warning", "message": " replace < with <= in f"},
        ]
    ]
    (logs / "12.annotations.json").write_text(json.dumps(pages), encoding="utf-8")
    assert mt.main(["failed-jobs", str(jobs)]) == 0
    assert capsys.readouterr().out.split() == ["11", "12", "13"]
    argv = [
        "completeness",
        "--plan",
        str(plan),
        "--shards",
        str(shards),
        "--jobs",
        str(jobs),
        "--logs",
        str(logs),
    ]
    assert mt.main(argv) == 1
    text = capsys.readouterr().out
    assert "| 0 | 1 | 1 | complete |" in text
    assert "| 1 | 1 | 0 | infrastructure: the runner was lost" in text
    assert "| 2 | 1 | 0 | timeout: the job time limit was reached |" in text
    assert f"| 3 | 1 | 0 | {reason} |" in text
    assert f"- `{name(1)}`" in text and f"- `{name(0)}`" not in text
    assert "Mutation coverage incomplete" in text


def test_summary_reports_the_mean_time_per_mutant(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    caught = outcome(RATES, 1, "f", "replace a", "CaughtMutant")
    caught["phase_results"] = [
        {"phase": "Build", "duration": 12.0},
        {"phase": "Test", "duration": 20.0},
    ]
    out = write_run(tmp_path / "run", [caught])
    assert mt.main(["summary", str(out)]) == 0
    assert (
        "Mean time per mutant: 32 s (build 12 s, test 20 s) over 1 mutants"
        in capsys.readouterr().out
    )


def test_stale_entries_are_checked_only_in_the_files_given(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    exclusions(
        tmp_path,
        monkeypatch,
        f'[[equivalent]]\nfile = "{RATES}"\nfunction = "f"\nmutation = "replace a in f"\n'
        'line = 1\nreason = "r"\nreviewer = "salvo8519"\n',
    )
    out = write_run(tmp_path / "run", [outcome(RATES, 1, "f", "replace a in f", "CaughtMutant")])
    assert mt.main(["summary", str(out), "--stale-in", "crates/fairmark-core/src/tvm.rs"]) == 0
    assert "match no missed mutant" not in capsys.readouterr().out
    assert mt.main(["summary", str(out), "--stale-in", RATES]) == 0
    assert "match no missed mutant" in capsys.readouterr().out


def test_colour_codes_of_a_listing_are_ignored(tmp_path: Path) -> None:
    """With CARGO_TERM_COLOR=always, `cargo mutants --list` colours the names; outcomes.json
    does not (first pull-request run of #368)."""
    coloured = f"{RATES}:1:5: replace \x1b[38;5;13mf\x1b[0m a\n"
    expected = tmp_path / "shard-0.txt"
    expected.write_text(coloured, encoding="utf-8")
    assert mt.listed_names(expected) == [f"{RATES}:1:5: replace f a"]
    out = write_run(tmp_path / "run", [outcome(RATES, 1, "f", "replace f a", "CaughtMutant")])
    args = ["coverage", str(expected), str(out), "--exit-status", "0", "--run-minutes", "30"]
    assert mt.main(args) == 0


def test_an_output_with_a_line_break_is_refused(tmp_path: Path) -> None:
    """Security review of #414, L1: a line break would inject another $GITHUB_OUTPUT line."""
    out = tmp_path / "out"
    for values in ({"title": "a\nshards=99"}, {"title": "a\rb"}, {"x\ny": "1"}):
        with pytest.raises(SystemExit, match="line break"):
            mt.github_output(str(out), values)
    assert not out.exists()
    mt.github_output(str(out), {"title": "slice 1 of 15: tvm", "matrix": [{"index": 0}]})
    assert out.read_text(encoding="utf-8") == ('title=slice 1 of 15: tvm\nmatrix=[{"index": 0}]\n')


def test_a_slice_name_with_control_characters_is_refused(tmp_path: Path) -> None:
    src = tmp_path / "src"
    src.mkdir()
    (src / "lib.rs").write_text("", encoding="utf-8")
    for name in ("a\\nshards=99", "a\\tb", "a\\u007fb"):
        path = budget_file(tmp_path, f'[[slice]]\nname = "{name}"\nfiles = ["lib.rs"]\n')
        problems = mt.budget_problems(path, src)
        assert any("control characters" in p for p in problems), (name, problems)
    ok = budget_file(tmp_path, '[[slice]]\nname = "a b"\nfiles = ["lib.rs"]\n')
    assert mt.budget_problems(ok, src) == []


def test_a_cancelled_job_is_a_timeout_only_with_the_time_limit_marker() -> None:
    job = {"id": 1, "conclusion": "cancelled"}
    limit = "The job has exceeded the maximum execution time of 1h30m0s"
    assert mt.job_reason(job, limit) == "timeout: the job time limit was reached"
    assert mt.job_reason(job, "The operation was canceled.") == "cancelled: the run was cancelled"
    assert mt.job_reason(None, "").startswith("no result")


def test_a_shard_killed_after_its_budget_is_a_timeout(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """Code review of #414, S2: `timeout --kill-after=2m` exits 137 when cargo-mutants did
    not stop on SIGINT; that is a timeout, not a tool failure."""
    expected = tmp_path / "shard-0.txt"
    expected.write_text(name(1) + "\n", encoding="utf-8")
    out = tmp_path / "out"
    args = ["coverage", str(expected), str(out), "--run-minutes", "45", "--exit-status", "137"]
    assert mt.main([*args, "--elapsed-ms", str(47 * 60_000 + 5)]) == 1
    text = capsys.readouterr().out
    assert (
        "timeout: the time budget of 45 minutes was reached and cargo-mutants ended by SIGKILL "
        "(exit status 137) after 2820 s: it did not stop within 2 minutes of the budget"
    ) in text
    assert mt.stop_reason(1, 45).startswith("tool failure")


def test_status_137_reports_only_the_observed_time() -> None:
    """Issue #544: in the nightly run 51314900802 shard 10 ended with status 137 0.03 s after its
    30-minute budget, and the reason said that cargo-mutants did not stop within 2 minutes.
    Status 137 says only that SIGKILL ended it; the reason states the measured time."""
    assert mt.stop_reason(137, 30, 30 * 60_000 + 30) == (
        "timeout: the time budget of 30 minutes was reached and cargo-mutants ended by SIGKILL "
        "(exit status 137) after 1800 s"
    )
    # 1 ms short of the 2 minutes of --kill-after: no claim that it did not stop.
    assert "did not stop" not in mt.stop_reason(137, 30, 32 * 60_000 - 1)
    assert mt.stop_reason(137, 30, 32 * 60_000).endswith(
        "after 1920 s: it did not stop within 2 minutes of the budget"
    )
    assert mt.stop_reason(137, 30, 30 * 60_000 - 1) == (
        "killed: cargo-mutants ended by SIGKILL (exit status 137) after 1799 s, before the time "
        "budget of 30 minutes"
    )
    assert mt.stop_reason(137, 30) == (
        "killed: cargo-mutants ended by SIGKILL (exit status 137); the elapsed time was not "
        "measured, so whether the time budget of 30 minutes was reached is unknown"
    )
    assert "within" not in mt.stop_reason(137, 30)


def test_the_shard_step_passes_its_elapsed_time_to_coverage() -> None:
    """Issue #544: the shard job measures the command it stops and gives the time to the
    coverage step, which otherwise could not say whether the budget was reached."""
    text = (ROOT / ".github/workflows/mutants-run.yml").read_text(encoding="utf-8")
    assert 'echo "elapsed_ms=$(( $(date +%s%3N) - start ))" >> "$GITHUB_OUTPUT"' in text
    assert "ELAPSED_MS: ${{ steps.run.outputs.elapsed_ms }}" in text
    assert '--elapsed-ms "$ELAPSED_MS"' in text


def test_jobs_are_read_from_every_page(tmp_path: Path) -> None:
    """Code review of #414, N6: `gh api --paginate --slurp` writes a list of pages."""
    path = tmp_path / "jobs.json"
    pages = [
        {"jobs": [{"id": 1, "name": "x / Shard 0 of 2", "conclusion": "success"}]},
        {"jobs": [{"id": 2, "name": "x / Shard 1 of 2", "conclusion": "failure"}]},
    ]
    path.write_text(json.dumps(pages), encoding="utf-8")
    assert sorted(mt.shard_jobs(path, 2)) == [0, 1]
    path.write_text(json.dumps(pages[1]), encoding="utf-8")
    assert sorted(mt.shard_jobs(path)) == [1]


# ADR 0021, amendment of 2026-12-21, after the security review of #513: the base of the nightly
# run is the end of the covered chain (scripts/mutation_results.py), the one definition shared
# with Prepare release and release.py.

mr = mt.mr


def git_repo(tmp_path: Path) -> tuple[Path, list[str]]:
    """A repository with six commits c0..c5; c1, c3 and c5 change the core; c2 is tagged."""
    repo = tmp_path / "repo"
    (repo / "crates/fairmark-core/src").mkdir(parents=True)

    def git(*args: str) -> str:
        return subprocess.run(
            ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false",
             "-c", "tag.gpgsign=false", *args],
            cwd=repo, capture_output=True, text=True, check=True,
        ).stdout.strip()  # fmt: skip

    git("init", "-q", "-b", "main")
    shas = []
    core = "crates/fairmark-core/src/a.rs"
    for i, path in enumerate(["README.md", core, "README.md", core, "README.md", core]):
        (repo / path).write_text(f"{i}\n", encoding="utf-8")
        git("add", "-A")
        git("commit", "-q", "-m", f"c{i}")
        shas.append(git("rev-parse", "HEAD"))
        if i == 2:
            git("tag", "v0.1.0")
    return repo, shas


def nightly(base: str, head: str, conclusion: str = "success", label: str = "nightly") -> Any:
    data = {
        "version": 1, "kind": "nightly", "base": base, "commit": head, "slice_label": label,
        "files": [], "coverage_complete": True, "baseline_ok": True, "unexplained": [],
    }  # fmt: skip
    run = {"conclusion": conclusion, "html_url": "u", "head_sha": head}
    return mr.NightlyRun(run, mr.when("2026-12-20T03:47:00Z"), data, "")


def test_the_nightly_base_is_the_end_of_the_covered_chain(tmp_path: Path) -> None:
    repo, c = git_repo(tmp_path)
    values = mt.nightly_base_values(repo, [], "", "")
    assert values == {
        "base": c[2], "head": c[5], "label": "nightly", "needed": "true", "covered_to": c[2],
    }  # fmt: skip
    # A clean run c2..c3 extends the chain; the next base is its end.
    assert mt.nightly_base_values(repo, [nightly(c[2], c[3])], "", "")["base"] == c[3]
    # A failed run, or a run whose base is not in the chain, never moves the base.
    assert mt.nightly_base_values(repo, [nightly(c[2], c[3], "failure")], "", "")["base"] == c[2]
    assert mt.nightly_base_values(repo, [nightly(c[3], c[5])], "", "")["base"] == c[2]
    # Nothing changed in the core after the end of the chain: nothing to run.
    assert mt.nightly_base_values(repo, [nightly(c[2], c[5])], "", "")["needed"] == "false"


def test_a_manual_range_has_its_own_label_and_is_checked(tmp_path: Path) -> None:
    repo, c = git_repo(tmp_path)
    values = mt.nightly_base_values(repo, [], "v0.1.0", c[3])
    assert (values["base"], values["head"]) == (c[2], c[3])
    assert values["label"] == f"nightly manual {c[2][:7]}..{c[3][:7]}"
    for base, head in (("--all", ""), ("nope", ""), (c[4], c[3])):
        with pytest.raises(mt.NightlyBaseError):
            mt.nightly_base_values(repo, [], base, head)


@pytest.mark.parametrize(
    ("counts", "capacity", "index"),
    [
        ([50, 120, 300, 700], 608, 2),
        ([50, 120, 300, 600], 608, 3),
        ([700, 800], 608, 0),  # the first commit alone does not fit: the plan says so
        ([10], 608, 0),
    ],
)
def test_the_nightly_head_is_the_furthest_commit_within_the_budget(
    counts: list[int], capacity: int, index: int
) -> None:
    commits = [f"c{i}" for i in range(len(counts))]
    calls: list[str] = []

    def count(commit: str) -> int:
        calls.append(commit)
        return counts[commits.index(commit)]

    assert mt.choose_head(commits, count, capacity) == (index, counts[index])
    assert len(calls) <= 1 + len(commits).bit_length() + 1  # a binary search, not a scan


def test_nightly_head_moves_the_checkout_and_declares_the_rest(tmp_path: Path) -> None:
    repo, c = git_repo(tmp_path)
    diff = repo / "core.diff"
    sizes = {c[3]: 100, c[4]: 100, c[5]: 700}
    values = mt.nightly_head(repo, c[2], 608, lambda commit: sizes[commit], diff)
    assert values == {
        "head": c[4], "requested": c[5], "deferred_commits": "1", "mutants": "100",
        "files": "crates/fairmark-core/src/a.rs",
    }  # fmt: skip
    head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True, text=True)
    assert head.stdout.strip() == c[4]
    assert "+3" in diff.read_text(encoding="utf-8")  # the diff c2..c4 (c3 wrote 3)
    assert mt.nightly_head(repo, c[2], 608, lambda commit: 10, diff)["deferred_commits"] == "0"


def test_summary_declares_the_commits_left_to_the_next_nightly_run(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    run = write_run(tmp_path / "s0", [])
    result = tmp_path / "result.json"
    args = ["summary", str(run), "--allow-empty", "--json", str(result), "--kind", "nightly"]
    args += ["--base", "a" * 40, "--commit", "b" * 40, "--deferred-commits", "3"]
    assert mt.main([*args, "--deferred-to", "c" * 40]) == 0
    out = capsys.readouterr().out
    assert "### Coverage partial" in out
    assert "3 later commits up to ccccccc are left to the next nightly run" in out
    data = json.loads(result.read_text(encoding="utf-8"))
    assert data["coverage_complete"] is True and data["deferred_commits"] == 3


# CodeQL on #513 (cache poisoning): a run that tests a head other than the commit of the run
# checks out only a commit verified as an ancestor of origin/main, by the code of the run, before
# any of the head's code runs; and the mutation workflow writes no cache.


def test_verify_head_accepts_only_commits_of_main(tmp_path: Path) -> None:
    repo, c = git_repo(tmp_path)
    subprocess.run(["git", "update-ref", "refs/remotes/origin/main", c[4]], cwd=repo, check=True)
    assert mt.verify_head(repo, c[3], "origin/main") == c[3]
    assert mt.verify_head(repo, c[3][:10], "origin/main") == c[3]  # resolved to the full SHA
    for bad in (c[5], "--all", "nope", ""):  # c5 is not on origin/main (c4)
        with pytest.raises(mt.NightlyBaseError):
            mt.verify_head(repo, bad, "origin/main")


def test_verify_head_checks_out_only_after_the_verification(tmp_path: Path) -> None:
    repo, c = git_repo(tmp_path)
    subprocess.run(["git", "update-ref", "refs/remotes/origin/main", c[4]], cwd=repo, check=True)
    out = repo / "out.txt"
    args = ["verify-head", "--repo-dir", str(repo), "--github-output", str(out), "--checkout"]
    assert mt.main([*args, "--head", c[5]]) == 1  # fails closed, nothing checked out
    head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True, text=True)
    assert head.stdout.strip() == c[5]  # still the commit of the run
    assert mt.main([*args, "--head", c[3]]) == 0
    head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True, text=True)
    assert head.stdout.strip() == c[3]
    assert f"head={c[3]}\n" in out.read_text(encoding="utf-8")


def test_the_mutation_run_writes_no_cache_and_checks_out_no_input() -> None:
    import yaml

    workflow = yaml.safe_load((ROOT / ".github/workflows/mutants-run.yml").read_text("utf-8"))
    for job_id, job in workflow["jobs"].items():
        for step in job.get("steps", []):
            uses = str(step.get("uses", ""))
            assert not uses.startswith(("actions/cache", "Swatinem/rust-cache")), (job_id, uses)
            if uses.startswith("astral-sh/setup-uv"):
                assert step.get("with", {}).get("enable-cache") is False, job_id
            if uses.startswith("actions/checkout"):
                assert "ref" not in step.get("with", {}), (job_id, "checkout of a ref")

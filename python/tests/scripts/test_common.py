"""scripts/_common.py: the helpers shared by the process scripts (issue #406).

Imported by name, as the scripts import it: a second copy of the module would carry a second
`GhApiError` class, which the scripts would not catch.
"""

from __future__ import annotations

import json
import os
import stat
import subprocess
import sys
from pathlib import Path

import _common
import pytest
from conftest import git

# ---- ROOT, git, repository slug


def test_root_is_the_repository() -> None:
    assert (_common.ROOT / "scripts" / "_common.py").is_file()
    assert _common.ROADMAP == _common.ROOT / "roadmap" / "roadmap.yaml"


def test_git_returns_the_output_and_raises_on_failure(repo: Path) -> None:
    assert _common.git("rev-parse", "--is-inside-work-tree", cwd=repo) == "true\n"
    with pytest.raises(subprocess.CalledProcessError) as failure:
        _common.git("rev-parse", "--verify", "no-such-ref", cwd=repo)
    assert failure.value.returncode != 0
    assert failure.value.stderr  # git's message travels with the error


def test_git_runs_in_the_current_directory_by_default(repo: Path) -> None:
    assert Path(_common.git("rev-parse", "--show-toplevel").strip()).resolve() == repo.resolve()


@pytest.mark.parametrize(
    ("url", "slug"),
    [
        ("git@github.com:salvo8519/fairmark.git", "salvo8519/fairmark"),
        ("https://github.com/salvo8519/fairmark", "salvo8519/fairmark"),
        ("https://github.com/salvo8519/fairmark.git\n", "salvo8519/fairmark"),
        ("https://github.com/acme/tool/", "acme/tool"),
        ("ssh://git@github.com/acme/tool.git", "acme/tool"),
        ("/srv/git/tool.git", None),
        ("https://gitlab.com/acme/tool.git", None),
        ("", None),
    ],
)
def test_repo_slug(url: str, slug: str | None) -> None:
    assert _common.repo_slug(url) == slug


def test_origin_repo(repo: Path) -> None:
    with pytest.raises(subprocess.CalledProcessError):
        _common.origin_repo(repo)  # no origin
    git(repo, "remote", "add", "origin", "git@github.com:acme/tool.git")
    assert _common.origin_repo(repo) == "acme/tool"
    git(repo, "remote", "set-url", "origin", "/srv/git/tool.git")
    with pytest.raises(ValueError, match="not a GitHub repository"):
        _common.origin_repo(repo)


# ---- gh api, through a stand-in `gh` on PATH that records its arguments and standard input


@pytest.fixture
def fake_gh(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A `gh` that writes its call to calls.jsonl; answer.txt is its output, status.txt its
    exit status; on failure it prints the answer on standard error."""
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    script = bin_dir / "gh"
    script.write_text(
        f"""#!{sys.executable}
import json, sys
from pathlib import Path
d = Path({str(tmp_path)!r})
with (d / "calls.jsonl").open("a", encoding="utf-8") as f:
    f.write(json.dumps({{"argv": sys.argv[1:], "stdin": sys.stdin.read()}}) + "\\n")
answer = (d / "answer.txt").read_text(encoding="utf-8")
status = int((d / "status.txt").read_text(encoding="utf-8"))
(sys.stdout if status == 0 else sys.stderr).write(answer)
sys.exit(status)
""",
        encoding="utf-8",
    )
    script.chmod(script.stat().st_mode | stat.S_IEXEC)
    monkeypatch.setenv("PATH", f"{bin_dir}{os.pathsep}{os.environ['PATH']}")
    answer(tmp_path, "")
    return tmp_path


def answer(d: Path, text: str, status: int = 0) -> None:
    (d / "answer.txt").write_text(text, encoding="utf-8")
    (d / "status.txt").write_text(str(status), encoding="utf-8")


def calls(d: Path) -> list[dict[str, object]]:
    lines = (d / "calls.jsonl").read_text(encoding="utf-8").splitlines()
    return [json.loads(line) for line in lines]


def test_gh_api_get_decodes_json(fake_gh: Path) -> None:
    answer(fake_gh, '{"number": 7}')
    assert _common.gh_api("repos/o/r/issues/7") == {"number": 7}
    assert calls(fake_gh)[-1] == {"argv": ["api", "repos/o/r/issues/7"], "stdin": ""}


def test_gh_api_empty_answer_is_none(fake_gh: Path) -> None:
    answer(fake_gh, "\n")
    assert _common.gh_api("repos/o/r/pulls/1/update-branch", "PUT") is None
    assert calls(fake_gh)[-1]["argv"] == ["api", "-X", "PUT", "repos/o/r/pulls/1/update-branch"]


def test_gh_api_sends_fields_and_payload(fake_gh: Path) -> None:
    answer(fake_gh, "{}")
    _common.gh_api("repos/o/r/pulls/1/update-branch", "PUT", fields={"expected_head_sha": "abc"})
    assert calls(fake_gh)[-1]["argv"] == [
        "api",
        "-X",
        "PUT",
        "repos/o/r/pulls/1/update-branch",
        "-f",
        "expected_head_sha=abc",
    ]
    _common.gh_api("repos/o/r/issues", "POST", payload={"title": "t", "labels": ["a"]})
    last = calls(fake_gh)[-1]
    assert last["argv"] == ["api", "-X", "POST", "repos/o/r/issues", "--input", "-"]
    assert json.loads(str(last["stdin"])) == {"title": "t", "labels": ["a"]}


def test_gh_api_get_with_fields_stays_a_get(fake_gh: Path) -> None:
    """`gh api` turns a call with fields into a POST unless the method is explicit."""
    answer(fake_gh, "[]")
    _common.gh_api("repos/o/r/issues", fields={"state": "open"})
    assert calls(fake_gh)[-1]["argv"][:4] == ["api", "-X", "GET", "repos/o/r/issues"]


def test_gh_api_failure_raises_one_error_type(fake_gh: Path) -> None:
    answer(fake_gh, "gh: Not Found (HTTP 404)\nmore detail\n", status=1)
    with pytest.raises(_common.GhApiError) as failure:
        _common.gh_api("repos/o/r/issues/9")
    err = failure.value
    assert str(err) == "gh api repos/o/r/issues/9 failed: gh: Not Found (HTTP 404)\nmore detail"
    assert err.reason == "gh: Not Found (HTTP 404)"
    assert err.returncode == 1
    assert isinstance(err, RuntimeError)
    with pytest.raises(_common.GhApiError, match=r"^gh api -X PATCH repos/o/r/issues/9 failed"):
        _common.gh_api("repos/o/r/issues/9", "PATCH", payload={"state": "closed"})


def test_gh_api_error_without_a_message() -> None:
    assert _common.GhApiError(["x"], 1, "").reason == "no reason given"


def test_gh_pages_reads_every_page() -> None:
    """More than 100 issues are open: the second page is read too (#399)."""
    pages = {1: list(range(100)), 2: list(range(100, 130))}
    seen: list[str] = []

    def fetch(path: str) -> list[int]:
        seen.append(path)
        return pages.get(int(path.rsplit("page=", 1)[1]), [])

    items = _common.gh_pages("repos/o/r/issues?state=open", fetch)
    assert len(items) == 130
    assert seen[0] == "repos/o/r/issues?state=open&per_page=100&page=1"
    assert len(seen) == 2


def test_gh_pages_stops_on_an_empty_or_failed_page() -> None:
    seen: list[str] = []

    def fetch(path: str) -> None:
        seen.append(path)

    assert _common.gh_pages("repos/o/r/labels", fetch) == []
    assert seen == ["repos/o/r/labels?per_page=100&page=1"]


def test_gh_pages_reads_through_gh_api_by_default(fake_gh: Path) -> None:
    answer(fake_gh, '[{"name": "bug"}]')
    assert _common.gh_pages("repos/o/r/labels") == [{"name": "bug"}]
    assert calls(fake_gh)[-1]["argv"] == ["api", "repos/o/r/labels?per_page=100&page=1"]


# ---- Other scripts and the roadmap


def write_script(root: Path, name: str, body: str) -> None:
    (root / "scripts").mkdir(parents=True, exist_ok=True)
    (root / "scripts" / f"{name}.py").write_text(body, encoding="utf-8")


def test_load_script_registers_and_reuses_the_same_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    name = "fm_test_helper_module"
    monkeypatch.delitem(sys.modules, name, raising=False)
    write_script(
        tmp_path,
        name,
        "import sys\nfrom dataclasses import dataclass\n"
        "COUNT = [0]\nCOUNT[0] += 1\n\n@dataclass\nclass Item:\n    x: int\n",
    )
    first = _common.load_script(name, tmp_path)
    assert sys.modules[name] is first  # registered: the dataclass above needs it
    assert first.Item(1).x == 1
    assert _common.load_script(name, tmp_path) is first
    assert first.COUNT == [1]  # not run twice


def test_load_script_from_another_root_is_not_confused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    name = "fm_test_helper_other"
    monkeypatch.delitem(sys.modules, name, raising=False)
    write_script(tmp_path / "a", name, "WHERE = 'a'\n")
    write_script(tmp_path / "b", name, "WHERE = 'b'\n")
    assert _common.load_script(name, tmp_path / "a").WHERE == "a"
    assert _common.load_script(name, tmp_path / "b").WHERE == "b"


def test_load_script_failure_leaves_nothing_registered(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    name = "fm_test_helper_broken"
    monkeypatch.delitem(sys.modules, name, raising=False)
    write_script(tmp_path, name, "import fm_no_such_module_anywhere\n")
    with pytest.raises(ImportError):
        _common.load_script(name, tmp_path)
    assert name not in sys.modules
    with pytest.raises(ModuleNotFoundError):
        _common.load_script("fm_missing", tmp_path)


def test_load_script_of_this_repository() -> None:
    assert _common.load_script("conventions").__file__ == str(
        _common.ROOT / "scripts" / "conventions.py"
    )


def test_load_roadmap(tmp_path: Path) -> None:
    assert "milestones" in _common.load_roadmap()
    path = tmp_path / "roadmap.yaml"
    path.write_text("milestones: []\n", encoding="utf-8")
    assert _common.load_roadmap(path) == {"milestones": []}
    path.write_text("- a list\n", encoding="utf-8")
    with pytest.raises(SystemExit) as stop:
        _common.load_roadmap(path)
    assert stop.value.code == f"{path.as_posix()}: not a mapping"

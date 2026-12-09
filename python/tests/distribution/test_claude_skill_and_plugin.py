"""The Fairmark skill for Claude and the Claude Code plugin (issue #230).

- The skill ``skills/fairmark/`` follows the Agent Skills format and the limits of Claude, and
  ``packaging/claude-skill/build.py`` packs it as the zip file that Claude accepts.
- ``.claude-plugin/marketplace.json`` makes the repository a Claude Code plugin marketplace
  with one plugin, ``fairmark``: the skill folder plus the Fairmark MCP server. Its version and
  the release its server installs follow the project version, and the server it declares starts
  and lists every Fairmark tool.

Claude Code starts the server with ``uvx --from fairmark[mcp]==<version> fairmark-mcp
<options>``, which installs the pinned release from PyPI. The tests start the same server
module with the same options under the interpreter of the test environment instead, so they
check the code of this commit and need no network. When the ``claude`` command is installed,
``claude plugin validate --strict`` checks the marketplace as well.
"""

from __future__ import annotations

import importlib.util
import json
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path
from typing import Any

import anyio
import pytest

import fairmark
from fairmark import tools

ROOT = Path(__file__).resolve().parents[3]
PACKAGING = ROOT / "packaging"
SKILL = ROOT / "skills" / "fairmark"
MARKETPLACE = ROOT / ".claude-plugin" / "marketplace.json"


def _load(path: Path, name: str) -> Any:
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


skill_build = _load(PACKAGING / "claude-skill" / "build.py", "claude_skill_build")
plugin = _load(PACKAGING / "claude-code" / "plugin.py", "claude_code_plugin")


# The skill -------------------------------------------------------------------------------


def test_skill_front_matter_follows_agent_skills_and_claude_limits() -> None:
    skill_build.validate(SKILL)  # raises on any problem
    fields = skill_build.front_matter(SKILL)
    assert set(fields) == {"name", "description"}
    assert fields["name"] == "fairmark" == SKILL.name
    assert len(fields["description"]) <= 200


def test_skill_validation_reports_every_problem(tmp_path: Path) -> None:
    bad = tmp_path / "fairmark"
    bad.mkdir()
    (bad / "SKILL.md").write_text(
        "---\nname: Fair--Mark\ndescription: " + "x" * 201 + "\n---\n# Body\n", encoding="utf-8"
    )
    with pytest.raises(ValueError) as err:
        skill_build.validate(bad)
    message = str(err.value)
    assert "lowercase letters" in message
    assert "differs from the folder name" in message
    assert "201 characters" in message


def test_skill_front_matter_must_be_one_line_per_field(tmp_path: Path) -> None:
    bad = tmp_path / "fairmark"
    bad.mkdir()
    (bad / "SKILL.md").write_text(
        "---\nname: fairmark\ndescription: >\n  folded\n---\n", encoding="utf-8"
    )
    with pytest.raises(ValueError, match="one line"):
        skill_build.validate(bad)


def test_skill_body_stays_within_the_recommended_size() -> None:
    """The Agent Skills specification recommends a SKILL.md under 500 lines."""
    assert len((SKILL / "SKILL.md").read_text(encoding="utf-8").splitlines()) < 500


def test_skill_names_only_tools_and_functions_that_exist() -> None:
    """Every MCP tool name (``fairmark_<area>_<method>``) and every Python function
    (``fm.<name>``) that the skill names exists, so the model is never sent to a missing one."""
    text = (SKILL / "SKILL.md").read_text(encoding="utf-8")
    tool_names = {d["name"] for d in tools.definitions()}
    named_tools = set(re.findall(r"\bfairmark_[a-z_]+[a-z]\b", text))
    assert named_tools, "the skill names no MCP tool"
    assert named_tools <= tool_names, named_tools - tool_names
    functions = set(re.findall(r"\bfm\.([a-z_]+)\(", text))
    assert functions, "the skill names no Python function"
    assert all(hasattr(fairmark, f) for f in functions), functions


def test_skill_archive_has_the_skill_folder_at_its_root(tmp_path: Path) -> None:
    path = skill_build.build(tmp_path)
    version, _ = skill_build.release_common.versions()
    assert path.name == f"fairmark-skill-{version}.zip"
    with zipfile.ZipFile(path) as archive:
        assert archive.namelist() == ["fairmark/SKILL.md"]
        assert archive.read("fairmark/SKILL.md") == (SKILL / "SKILL.md").read_bytes()
        assert {i.compress_type for i in archive.infolist()} == {zipfile.ZIP_STORED}
        assert {i.date_time for i in archive.infolist()} == {(1980, 1, 1, 0, 0, 0)}


def test_skill_archive_is_reproducible(tmp_path: Path) -> None:
    first = skill_build.build(tmp_path / "a")
    assert first.read_bytes() == skill_build.build(tmp_path / "b").read_bytes()


def test_skill_build_refuses_a_commit_that_is_not_the_release_tag(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setattr(skill_build, "release_problem", lambda: "HEAD is not the release tag v9")
    assert skill_build.main(["--out", str(tmp_path)]) == 1
    assert "--allow-untagged" in capsys.readouterr().err
    assert not list(tmp_path.iterdir())

    assert skill_build.main(["--out", str(tmp_path), "--allow-untagged"]) == 0
    assert "warning: HEAD is not the release tag v9" in capsys.readouterr().err
    assert [p.suffix for p in tmp_path.iterdir()] == [".zip"]


def test_skill_build_accepts_the_release_tag(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setattr(skill_build, "release_problem", lambda: None)
    assert skill_build.main(["--out", str(tmp_path)]) == 0
    assert capsys.readouterr().err == ""


# The Claude Code plugin ---------------------------------------------------------------------


def _marketplace() -> dict[str, Any]:
    data: dict[str, Any] = json.loads(MARKETPLACE.read_text(encoding="utf-8"))
    return data


def test_marketplace_lists_the_skill_folder_as_the_plugin() -> None:
    data = _marketplace()
    assert data["name"] == "fairmark"
    assert data["owner"]["name"]
    assert data["description"]
    entry = plugin.entry(data)
    # A relative source starts with ./ and resolves from the marketplace root.
    assert entry["source"] == "./skills/fairmark"
    root = ROOT / entry["source"]
    assert (root / "SKILL.md").is_file()
    # No plugin.json: the marketplace entry is the manifest, so its mcpServers and userConfig
    # apply, and the folder stays a plain Agent Skills folder for Claude.
    assert not (root / ".claude-plugin").exists()
    assert sorted(p.name for p in root.iterdir()) == ["SKILL.md"]


def test_marketplace_file_is_written_in_its_canonical_form() -> None:
    """``plugin.py --write`` rewrites the file without other changes."""
    assert MARKETPLACE.read_text(encoding="utf-8") == plugin.dump(_marketplace())


def test_plugin_follows_the_project_version() -> None:
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'\[workspace\.package\][^\[]*?\nversion = "([^"]+)"', cargo)
    assert match
    entry = plugin.entry(_marketplace())
    assert entry["version"] == match.group(1)
    _, python_version = plugin.release_common.versions()
    assert f"fairmark[mcp]=={python_version}" in entry["mcpServers"]["fairmark"]["args"]
    assert plugin.problems(_marketplace()) == []
    assert plugin.main([]) == 0


def test_plugin_check_reports_a_version_drift(capsys: pytest.CaptureFixture[str]) -> None:
    data = _marketplace()
    entry = plugin.entry(data)
    entry["version"] = "9.9.9"
    args = entry["mcpServers"]["fairmark"]["args"]
    args[plugin.pin_index(args)] = "fairmark[mcp]==9.9.9"
    found = plugin.problems(data)
    assert len(found) == 2
    assert "'9.9.9'" in found[0] and "fairmark[mcp]==9.9.9" in found[1]
    assert plugin.problems(plugin.synced(data)) == []


def _declared_command(**user_config: str) -> list[str]:
    """The server command with ``${user_config.<key>}`` substituted as Claude Code does: the
    value saved for the option, or its default."""
    entry = plugin.entry(_marketplace())
    values = {k: str(v["default"]) for k, v in entry["userConfig"].items()} | user_config
    server = entry["mcpServers"]["fairmark"]

    def substitute(arg: str) -> str:
        return re.sub(r"\$\{user_config\.(\w+)\}", lambda m: values[m.group(1)], arg)

    return [server["command"], *(substitute(a) for a in server["args"])]


def test_every_option_the_server_reads_is_declared() -> None:
    entry = plugin.entry(_marketplace())
    referenced = set(re.findall(r"\$\{user_config\.(\w+)\}", json.dumps(entry["mcpServers"])))
    assert referenced == set(entry["userConfig"])
    for option in entry["userConfig"].values():
        assert {"type", "title", "description"} <= set(option)


@pytest.mark.parametrize("number_format", ["standard", "it"])
def test_declared_server_starts_and_lists_every_tool(number_format: str) -> None:
    from mcp import Client, StdioServerParameters

    _, python_version = plugin.release_common.versions()
    command = _declared_command(number_format=number_format)
    # uvx --from fairmark[mcp]==<version> fairmark-mcp <options>
    assert command[:4] == ["uvx", "--from", f"fairmark[mcp]=={python_version}", "fairmark-mcp"]
    options = command[4:]
    assert options == ["--number-format", number_format]

    params = StdioServerParameters(
        command=sys.executable,
        args=["-c", "from fairmark.mcp_server import main; main()", *options],
    )

    async def listed() -> list[Any]:
        async with Client(params) as client:
            return list((await client.list_tools()).tools)

    names = [t.name for t in anyio.run(listed)]
    expected = [d["name"] for d in tools.definitions(number_format=number_format)]
    assert sorted(names) == sorted(expected)
    assert "fairmark_codes" in names


@pytest.mark.skipif(shutil.which("claude") is None, reason="the claude command is not installed")
def test_claude_code_validates_the_marketplace() -> None:
    done = subprocess.run(
        ["claude", "plugin", "validate", "--strict", str(ROOT)],
        capture_output=True,
        text=True,
        timeout=120,
    )
    assert done.returncode == 0, done.stdout + done.stderr
    assert "Validation passed" in done.stdout


# Code quality of the packaging scripts ----------------------------------------------------


@pytest.mark.parametrize("directory", ["claude-skill", "claude-code"])
@pytest.mark.parametrize("tool", ["ruff-check", "ruff-format", "mypy-strict"])
def test_packaging_code_is_linted_and_typed(directory: str, tool: str) -> None:
    """The root lint (`just lint`) covers python/ and scripts/ only: the packaging scripts are
    checked here, with the root ruff settings and mypy --strict (packaging/mypy.ini), which also
    checks the shared packaging/release_common.py they import."""
    target = str(PACKAGING / directory)
    command = {
        "ruff-check": ["ruff", "check", target, str(PACKAGING / "release_common.py")],
        "ruff-format": ["ruff", "format", "--check", target, str(PACKAGING / "release_common.py")],
        "mypy-strict": ["mypy", "--strict", "--config-file", str(PACKAGING / "mypy.ini"), target],
    }[tool]
    done = subprocess.run(
        [sys.executable, "-m", *command], cwd=ROOT, capture_output=True, text=True
    )
    assert done.returncode == 0, done.stdout + done.stderr

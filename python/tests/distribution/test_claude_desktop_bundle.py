"""The Claude Desktop extension (issue #229): the MCP Bundle built by
``packaging/claude-desktop/build.py`` has a valid manifest, follows the project version, and the
server it declares starts and lists every Fairmark tool.

Claude Desktop starts the server with ``uv run --directory <bundle> src/server.py <options>``,
which installs the pinned ``fairmark`` release from PyPI. The tests start the same entry point
with the same options under the interpreter of the test environment instead, so they check the
code of this commit and need no network.
"""

from __future__ import annotations

import json
import re
import sys
import tomllib
import zipfile
from pathlib import Path
from typing import Any

import anyio
import pytest
from distribution_support import cargo_version, load_packaging

from fairmark import tools

ROOT = Path(__file__).resolve().parents[3]

build: Any = load_packaging("claude-desktop/build.py", "claude_desktop_build")


@pytest.fixture(scope="module")
def bundle(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """The built ``.mcpb``, extracted as Claude Desktop extracts it."""
    out = tmp_path_factory.mktemp("mcpb")
    path = build.build(out)
    target = out / "extracted"
    with zipfile.ZipFile(path) as archive:
        archive.extractall(target)
    return target


def _manifest(bundle: Path) -> dict[str, Any]:
    data: dict[str, Any] = json.loads((bundle / "manifest.json").read_text(encoding="utf-8"))
    return data


def test_manifest_is_valid_against_the_official_schema(bundle: Path) -> None:
    manifest = _manifest(bundle)
    build.validate(manifest)  # raises on any schema error
    assert manifest["manifest_version"] == "0.4"
    assert manifest["server"]["type"] == "uv"
    assert (bundle / manifest["server"]["entry_point"]).is_file()
    assert (bundle / manifest["icon"]).is_file()


def test_validation_reports_a_wrong_manifest() -> None:
    manifest = build.manifest()
    del manifest["version"]
    manifest["server"]["type"] = "docker"
    with pytest.raises(ValueError, match=r"/server/type") as err:
        build.validate(manifest)
    assert "'version' is a required property" in str(err.value)


def test_bundle_follows_the_project_version(bundle: Path) -> None:
    assert _manifest(bundle)["version"] == cargo_version()

    with (bundle / "pyproject.toml").open("rb") as f:
        bundle_pyproject = tomllib.load(f)
    project = bundle_pyproject["project"]
    with (ROOT / "pyproject.toml").open("rb") as f:
        floor = tomllib.load(f)["project"]["requires-python"]
    _, python_version = build.versions()
    assert project["dependencies"] == [f"fairmark[mcp]=={python_version}"]
    assert project["requires-python"] == floor
    # Dependencies frozen at the cutoff of the release; Fairmark itself exempted.
    assert bundle_pyproject["tool"]["uv"] == {
        "exclude-newer": build.release_common.dependency_cutoff(),
        "exclude-newer-package": {"fairmark": False},
    }
    assert _manifest(bundle)["compatibility"]["runtimes"]["python"] == floor


def test_bundle_ships_no_python_packages_and_is_reproducible(tmp_path: Path) -> None:
    first = build.build(tmp_path / "a")
    assert first.read_bytes() == build.build(tmp_path / "b").read_bytes()
    with zipfile.ZipFile(first) as archive:
        assert sorted(archive.namelist()) == [
            "icon.png",
            "manifest.json",
            "pyproject.toml",
            "src/server.py",
        ]


def _declared_command(bundle: Path, **user_config: str) -> list[str]:
    """The command of ``mcp_config`` with the variables substituted as Claude Desktop does:
    ``${__dirname}`` is the bundle directory, ``${user_config.<key>}`` the value entered at
    installation or the default."""
    manifest = _manifest(bundle)
    values = {k: str(v["default"]) for k, v in manifest["user_config"].items()} | user_config
    config = manifest["server"]["mcp_config"]

    def substitute(arg: str) -> str:
        arg = arg.replace("${__dirname}", str(bundle))
        return re.sub(r"\$\{user_config\.(\w+)\}", lambda m: values[m.group(1)], arg)

    return [config["command"], *(substitute(a) for a in config["args"])]


@pytest.mark.parametrize("number_format", ["standard", "it"])
def test_declared_server_starts_and_lists_every_tool(bundle: Path, number_format: str) -> None:
    from mcp import Client, StdioServerParameters

    command = _declared_command(bundle, number_format=number_format)
    entry = _manifest(bundle)["server"]["entry_point"]
    # uv run --directory <bundle> <entry point> <options>
    assert command[:5] == ["uv", "run", "--directory", str(bundle), entry]
    options = command[5:]
    assert options == ["--number-format", number_format]

    params = StdioServerParameters(
        command=sys.executable, args=[str(bundle / entry), *options], cwd=str(bundle)
    )

    async def listed() -> list[Any]:
        async with Client(params) as client:
            return list((await client.list_tools()).tools)

    names = [t.name for t in anyio.run(listed)]
    expected = [d["name"] for d in tools.definitions(number_format=number_format)]
    assert sorted(names) == sorted(expected)
    assert "fairmark_codes" in names


def test_bundle_archive_is_stored_without_compression(tmp_path: Path) -> None:
    with zipfile.ZipFile(build.build(tmp_path)) as archive:
        assert {i.compress_type for i in archive.infolist()} == {zipfile.ZIP_STORED}
        assert {i.date_time for i in archive.infolist()} == {(1980, 1, 1, 0, 0, 0)}


def test_build_refuses_a_commit_that_is_not_the_release_tag(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setattr(build, "release_problem", lambda: "HEAD is not the release tag v9")
    assert build.main(["--out", str(tmp_path)]) == 1
    assert "--allow-untagged" in capsys.readouterr().err
    assert not list(tmp_path.iterdir())

    assert build.main(["--out", str(tmp_path), "--allow-untagged"]) == 0
    assert "warning: HEAD is not the release tag v9" in capsys.readouterr().err
    assert [p.suffix for p in tmp_path.iterdir()] == [".mcpb"]


def test_build_accepts_the_release_tag(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setattr(build, "release_problem", lambda: None)
    assert build.main(["--out", str(tmp_path)]) == 0
    assert capsys.readouterr().err == ""

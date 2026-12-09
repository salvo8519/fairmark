"""Release notes in every maintained language (ADR 0011, issue #163).

The English towncrier configuration in `pyproject.toml` must ignore the translated fragments in
`changes/<lang>/` when it builds and when it checks a pull request, and each language declared
in `i18n/<lang>.towncrier.toml` builds its own `RELEASE_NOTES.<lang>.md` from its directory.
"""

from __future__ import annotations

import os
import subprocess
import sys
import tomllib
from pathlib import Path

import pytest
import tomli_w
from conftest import git, load_script, write

ROOT = Path(__file__).resolve().parents[3]
i18n = load_script("i18n")

ENGLISH = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))["tool"]["towncrier"]
LANGUAGES = i18n.release_note_languages()


def towncrier(cwd: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-m", "towncrier", *args],
        cwd=cwd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
        # towncrier writes in the locale encoding, cp1252 on Windows: ask Python for UTF-8.
        env={**os.environ, "PYTHONUTF8": "1"},
    )


@pytest.fixture
def project(repo: Path) -> Path:
    """A repository with the real towncrier configurations and a committed `main`."""
    (repo / "pyproject.toml").write_text(
        tomli_w.dumps({"tool": {"towncrier": ENGLISH}}), encoding="utf-8"
    )
    for lang, config in LANGUAGES.items():
        write(repo, {f"i18n/{config.name}": config.read_text(encoding="utf-8")})
        write(repo, {f"RELEASE_NOTES.{lang}.md": "# Note\n\n<!-- release notes start -->\n"})
    write(repo, {"changes/README.md": "# Fragments\n", "RELEASE_NOTES.md": "# Notes\n"})
    git(repo, "add", "-A")
    git(repo, "commit", "-q", "-m", "base")
    git(repo, "switch", "-q", "-c", "feature")
    return repo


def test_italian_release_notes_are_declared() -> None:
    assert "it" in LANGUAGES
    assert LANGUAGES["it"] == ROOT / "i18n" / "it.towncrier.toml"


def test_every_language_directory_is_ignored_by_the_english_configuration() -> None:
    ignored = set(ENGLISH.get("ignore", []))
    for lang, config in LANGUAGES.items():
        directory = Path(i18n.towncrier_settings(config)["directory"])
        assert directory.parent == Path(ENGLISH["directory"]), config
        assert directory.name == lang
        assert lang in ignored, f"add {lang!r} to ignore in [tool.towncrier] of pyproject.toml"


def test_translations_keep_the_english_format() -> None:
    for config in LANGUAGES.values():
        settings = i18n.towncrier_settings(config)
        for key in ("title_format", "issue_format", "start_string", "underlines", "wrap"):
            assert settings[key] == ENGLISH[key], key
        assert [t["directory"] for t in settings["type"]] == [
            t["directory"] for t in ENGLISH["type"]
        ]
        assert settings["filename"] == f"RELEASE_NOTES.{config.name.split('.')[0]}.md"


def test_english_check_ignores_a_translation_alone(project: Path) -> None:
    """A translated fragment is not an English fragment: the CI check still asks for one."""
    write(project, {"changes/it/7.fix.md": "Corretto.\n"})
    git(project, "add", "-A")
    git(project, "commit", "-q", "-m", "translation only")
    result = towncrier(project, "check", "--compare-with", "main")
    assert "Invalid news fragment name" not in result.stdout + result.stderr
    assert result.returncode == 1, result.stdout + result.stderr
    assert "No new newsfragments" in result.stdout


def test_english_check_passes_with_both_fragments(project: Path) -> None:
    write(project, {"changes/7.fix.md": "Fixed.\n", "changes/it/7.fix.md": "Corretto.\n"})
    git(project, "add", "-A")
    git(project, "commit", "-q", "-m", "fragment and translation")
    result = towncrier(project, "check", "--compare-with", "main")
    assert result.returncode == 0, result.stdout + result.stderr


def test_each_language_builds_only_its_own_fragments(project: Path) -> None:
    write(project, {"changes/7.fix.md": "Fixed.\n", "changes/it/7.fix.md": "Corretto.\n"})
    english = towncrier(project, "build", "--draft", "--version", "1.0.0")
    assert english.returncode == 0, english.stderr
    assert "Fixed." in english.stdout and "Corretto." not in english.stdout
    italian = towncrier(
        project,
        "build",
        "--draft",
        "--version",
        "1.0.0",
        "--config",
        "i18n/it.towncrier.toml",
        "--dir",
        ".",
    )
    assert italian.returncode == 0, italian.stderr
    assert "Corretto." in italian.stdout and "Fixed." not in italian.stdout
    assert "### Correzioni" in italian.stdout
    assert "## Fairmark 1.0.0 — " in italian.stdout

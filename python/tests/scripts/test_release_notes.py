"""scripts/release_notes.py: the text of one release, with the changelog link."""

from __future__ import annotations

import re
import sys
from pathlib import Path

import pytest
from conftest import load_script

release_notes = load_script("release_notes")
NOTES = """# Release notes

## Fairmark 0.2.0 (2026-12-01)

### Features

- Second.

## Fairmark 0.1.0 (2026-11-20)

- First.
"""


def test_section_returns_one_release_only() -> None:
    assert release_notes.section(NOTES, "0.2.0") == "### Features\n\n- Second."
    assert release_notes.section(NOTES, "0.1.0") == "- First."
    assert release_notes.section(NOTES, "0.3.0") == ""


def test_main_prints_the_notes_and_the_changelog_of_the_tag(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    (tmp_path / "RELEASE_NOTES.md").write_text(NOTES, encoding="utf-8")
    monkeypatch.setattr(release_notes, "ROOT", tmp_path)
    monkeypatch.setattr(sys, "argv", ["release_notes.py", "v0.1.0"])
    release_notes.main()
    out = capsys.readouterr().out
    assert out.startswith("- First.") and "/blob/v0.1.0/CHANGELOG.md" in out


def test_main_fails_without_notes(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    (tmp_path / "RELEASE_NOTES.md").write_text(NOTES, encoding="utf-8")
    monkeypatch.setattr(release_notes, "ROOT", tmp_path)
    monkeypatch.setattr(sys, "argv", ["release_notes.py", "9.9.9"])
    with pytest.raises(SystemExit, match=re.escape("No release notes for 9.9.9")):
        release_notes.main()


# ------------------------------------------------------------------------------------------
# A link per language, and the translations for the release pull request (ADR 0011, #163)

NOTE = """# Note di rilascio

## Fairmark 0.1.0 (2026-11-20)

- Primo.
"""


def _translated(root: Path) -> None:
    (root / "RELEASE_NOTES.md").write_text(NOTES, encoding="utf-8")
    (root / "RELEASE_NOTES.it.md").write_text(NOTE, encoding="utf-8")
    (root / "i18n").mkdir()
    (root / "i18n" / "it.towncrier.toml").write_text("[tool.towncrier]\n", encoding="utf-8")
    (root / "i18n" / "it.yaml").write_text("language: it\nname: Italiano\n", encoding="utf-8")


def test_languages_are_those_with_release_notes(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    _translated(tmp_path)
    (tmp_path / "i18n" / "de.towncrier.toml").write_text("[tool.towncrier]\n", encoding="utf-8")
    (tmp_path / "i18n" / "fr.yaml").write_text("name: Français\n", encoding="utf-8")
    monkeypatch.setattr(release_notes, "ROOT", tmp_path)
    assert release_notes.languages() == {"de": "de", "it": "Italiano"}


def test_the_release_body_links_every_translation_at_the_tag(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    _translated(tmp_path)
    monkeypatch.setattr(release_notes, "ROOT", tmp_path)
    monkeypatch.setattr(sys, "argv", ["release_notes.py", "v0.1.0"])
    release_notes.main()
    out = capsys.readouterr().out
    assert out.startswith("- First.") and "Primo" not in out
    assert (
        "Italiano: [RELEASE_NOTES.it.md]"
        "(https://github.com/salvo8519/fairmark/blob/v0.1.0/RELEASE_NOTES.it.md)."
    ) in out


def test_translations_print_each_language(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    _translated(tmp_path)
    monkeypatch.setattr(release_notes, "ROOT", tmp_path)
    monkeypatch.setattr(sys, "argv", ["release_notes.py", "0.1.0", "--translations"])
    release_notes.main()
    assert capsys.readouterr().out == "### Italiano (RELEASE_NOTES.it.md)\n\n- Primo.\n"


def test_translations_fail_without_the_translated_section(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    _translated(tmp_path)
    monkeypatch.setattr(release_notes, "ROOT", tmp_path)
    monkeypatch.setattr(sys, "argv", ["release_notes.py", "0.2.0", "--translations"])
    with pytest.raises(
        SystemExit, match=re.escape("No release notes for 0.2.0 in RELEASE_NOTES.it.md")
    ):
        release_notes.main()


def test_the_repository_declares_its_languages() -> None:
    assert release_notes.languages() == {"it": "Italiano"}

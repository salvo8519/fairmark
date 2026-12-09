"""Translations of the root documents are tracked like the documentation pages."""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest
from conftest import load_script

ROOT = Path(__file__).resolve().parents[3]
_spec = importlib.util.spec_from_file_location("i18n", ROOT / "scripts/i18n.py")
assert _spec and _spec.loader
i18n = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(i18n)


def test_root_documents_are_required_translations() -> None:
    names = {name: (dst.name, required) for name, _src, dst, required in i18n.pairs("it", {})}
    assert names["README.md"] == ("README.it.md", True)
    assert names["DISCLAIMER.md"] == ("DISCLAIMER.it.md", True)


def test_stamp_tracks_a_root_document(tmp_path, monkeypatch) -> None:  # type: ignore[no-untyped-def]
    (tmp_path / "DISCLAIMER.md").write_text("# Disclaimer\n", encoding="utf-8")
    translation = tmp_path / "DISCLAIMER.it.md"
    translation.write_text("# Avvertenze legali\n", encoding="utf-8")
    monkeypatch.setattr(i18n, "ROOT", tmp_path)
    i18n.stamp(translation)
    meta = i18n.meta(translation)
    assert meta["source"] == "DISCLAIMER.md"
    assert meta["source_hash"] == i18n.digest(tmp_path / "DISCLAIMER.md")


def test_stamp_refuses_an_english_source(tmp_path, monkeypatch) -> None:  # type: ignore[no-untyped-def]
    source = tmp_path / "DISCLAIMER.md"
    source.write_text("# Disclaimer\n", encoding="utf-8")
    monkeypatch.setattr(i18n, "ROOT", tmp_path)
    with pytest.raises(SystemExit):
        i18n.stamp(source)
    assert source.read_text(encoding="utf-8") == "# Disclaimer\n"


# ------------------------------------------------------------------------------------------
# A required page is translated even in an English-only section (issue #346)


def test_a_required_page_overrides_english_only(tmp_path, monkeypatch) -> None:  # type: ignore[no-untyped-def]
    en = tmp_path / "docs" / "en"
    for page in ("project/vision.md", "project/agentic-development.md", "index.md"):
        (en / page).parent.mkdir(parents=True, exist_ok=True)
        (en / page).write_text("# Page\n", encoding="utf-8")
    monkeypatch.setattr(i18n, "EN", en)
    monkeypatch.setattr(i18n, "ROOT", tmp_path)
    monkeypatch.setattr(i18n, "ROOT_DOCUMENTS", [])
    cfg = {
        "required": ["index.md", "project/agentic-development.md"],
        "english_only": ["project/*.md"],
        "generated": [],
    }
    pages = {rel: required for rel, _, _, required in i18n.pairs("it", cfg)}
    assert pages == {"index.md": True, "project/agentic-development.md": True}


def test_the_italian_nav_links_a_required_project_page_in_italian(tmp_path, monkeypatch) -> None:  # type: ignore[no-untyped-def]
    docs = load_script("docs")
    for lang in ("en", "it"):
        page = tmp_path / lang / "project" / "agentic-development.md"
        page.parent.mkdir(parents=True)
        page.write_text("# Agentic development\n", encoding="utf-8")
    (tmp_path / "en" / "project" / "vision.md").write_text("# Vision\n", encoding="utf-8")
    monkeypatch.setattr(docs, "DOCS", tmp_path)
    cfg = {
        "sections": {"Project": "Progetto"},
        "required": ["project/agentic-development.md"],
        "english_only": ["project/*.md"],
    }
    nav = [{"Project": [{"x": "project/vision.md"}, {"y": "project/agentic-development.md"}]}]
    out = docs.translate_nav(nav, cfg, "https://example.org/")
    assert out == [
        {
            "Progetto": [
                {"Vision (English)": "https://example.org/project/vision/"},
                {"y": "project/agentic-development.md"},
            ]
        }
    ]


# ------------------------------------------------------------------------------------------
# Release note fragments are paired by file name (ADR 0011, issue #163)


def _fragments(root: Path, english: list[str], italian: list[str]) -> None:
    (root / "pyproject.toml").write_text(
        '[tool.towncrier]\ndirectory = "changes"\n', encoding="utf-8"
    )
    (root / "i18n").mkdir()
    (root / "i18n" / "it.towncrier.toml").write_text(
        '[tool.towncrier]\ndirectory = "changes/it"\n', encoding="utf-8"
    )
    (root / "changes" / "it").mkdir(parents=True)
    (root / "changes" / "README.md").write_text("# Fragments\n", encoding="utf-8")
    for name in english:
        (root / "changes" / name).write_text("Text.\n", encoding="utf-8")
    for name in italian:
        (root / "changes" / "it" / name).write_text("Testo.\n", encoding="utf-8")


def test_fragments_pair_by_name(tmp_path, monkeypatch) -> None:  # type: ignore[no-untyped-def]
    _fragments(tmp_path, ["1.fix.md", "2.feature.md"], ["1.fix.md", "3.fix.md"])
    monkeypatch.setattr(i18n, "ROOT", tmp_path)
    assert i18n.fragment_rows() == [
        ("it", "changes/it/1.fix.md", "translated", True),
        ("it", "changes/it/2.feature.md", "missing", True),
        ("it", "changes/it/3.fix.md", "orphan", True),
    ]


def test_a_translation_may_not_add_a_mention_or_a_closing_keyword(tmp_path, monkeypatch) -> None:  # type: ignore[no-untyped-def]
    """A mention or a closing keyword that only the translation has would act on GitHub from the
    body of the release pull request: notify someone or close an issue (security review of #163)."""
    names = ["1.fix.md", "2.fix.md", "3.fix.md", "4.fix.md"]
    _fragments(tmp_path, names, names)
    english, italian = tmp_path / "changes", tmp_path / "changes" / "it"
    (english / "2.fix.md").write_text("Thanks to @salvo8519, closes #5.\n", encoding="utf-8")
    (italian / "2.fix.md").write_text("Grazie a @salvo8519, Closes  #5.\n", encoding="utf-8")
    (italian / "3.fix.md").write_text("Grazie a @someone.\n", encoding="utf-8")
    (italian / "4.fix.md").write_text("Risolve il problema: fixes #12.\n", encoding="utf-8")
    (italian / "1.fix.md").write_text(
        "Un indirizzo `@x` nel codice e la mail a@b.it.\n", encoding="utf-8"
    )
    monkeypatch.setattr(i18n, "ROOT", tmp_path)
    assert i18n.fragment_rows() == [
        ("it", "changes/it/1.fix.md", "translated", True),
        ("it", "changes/it/2.fix.md", "translated", True),
        ("it", "changes/it/3.fix.md", "unsafe", True),
        ("it", "changes/it/4.fix.md", "unsafe", True),
    ]


def test_a_language_without_release_notes_needs_no_fragments(tmp_path, monkeypatch) -> None:  # type: ignore[no-untyped-def]
    _fragments(tmp_path, ["1.fix.md"], [])
    (tmp_path / "i18n" / "it.towncrier.toml").unlink()
    monkeypatch.setattr(i18n, "ROOT", tmp_path)
    assert i18n.release_note_languages() == {}
    assert i18n.fragment_rows() == []


def _run(monkeypatch, command: str) -> None:  # type: ignore[no-untyped-def]
    monkeypatch.setattr(i18n, "evaluate", lambda: i18n.fragment_rows())
    monkeypatch.setattr(i18n, "catalogue_problems", lambda: [])
    monkeypatch.setattr("sys.argv", ["i18n.py", command])
    i18n.main()


@pytest.mark.parametrize(
    ("english", "italian"), [(["1.fix.md"], []), (["1.fix.md"], ["1.fix.md", "9.fix.md"])]
)
def test_check_fails_on_a_missing_or_orphan_translation(  # type: ignore[no-untyped-def]
    tmp_path, monkeypatch, capsys, english, italian
) -> None:
    _fragments(tmp_path, english, italian)
    monkeypatch.setattr(i18n, "ROOT", tmp_path)
    with pytest.raises(SystemExit) as exit_info:
        _run(monkeypatch, "check")
    assert exit_info.value.code == 1
    assert "changes/it/" in capsys.readouterr().out


def test_check_passes_when_every_fragment_is_translated(tmp_path, monkeypatch, capsys) -> None:  # type: ignore[no-untyped-def]
    _fragments(tmp_path, ["1.fix.md"], ["1.fix.md"])
    monkeypatch.setattr(i18n, "ROOT", tmp_path)
    _run(monkeypatch, "check")
    assert "All required translations are current." in capsys.readouterr().out


def test_todo_and_status_list_fragments(tmp_path, monkeypatch, capsys) -> None:  # type: ignore[no-untyped-def]
    _fragments(tmp_path, ["1.fix.md", "2.fix.md"], ["2.fix.md"])
    monkeypatch.setattr(i18n, "ROOT", tmp_path)
    _run(monkeypatch, "todo")
    assert capsys.readouterr().out == "it\tmissing\tchanges/it/1.fix.md\n"
    _run(monkeypatch, "status")
    out = capsys.readouterr().out
    assert "missing" in out and "changes/it/1.fix.md" in out
    assert "translated" in out and "changes/it/2.fix.md" in out


def test_evaluate_includes_the_fragments(monkeypatch) -> None:  # type: ignore[no-untyped-def]
    row = ("it", "changes/it/1.fix.md", "missing", True)
    monkeypatch.setattr(i18n, "fragment_rows", lambda: [row])
    assert i18n.evaluate()[-1] == row


def test_stamp_refuses_a_fragment(tmp_path, monkeypatch) -> None:  # type: ignore[no-untyped-def]
    _fragments(tmp_path, ["1.fix.md"], ["1.fix.md"])
    monkeypatch.setattr(i18n, "ROOT", tmp_path)
    fragment = tmp_path / "changes" / "it" / "1.fix.md"
    with pytest.raises(SystemExit, match="not stamped"):
        i18n.stamp(fragment)
    assert fragment.read_text(encoding="utf-8") == "Testo.\n"

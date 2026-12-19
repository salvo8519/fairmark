"""scripts/docs.py: snippet includes are expanded in llms-full.txt as the site renders them, and
the build publishes the schema history."""

from __future__ import annotations

from pathlib import Path

import pytest
from conftest import load_script

docs_site = load_script("docs")


def test_an_include_anywhere_on_a_page_is_expanded(tmp_path: Path) -> None:
    """Issue #288: the roadmap page starts with a heading, and its include leaked raw."""
    (tmp_path / "tables.md").write_text("| A | B |\n| --- | --- |\n", encoding="utf-8")
    page = '# Roadmap\n\nIntro.\n\n--8<-- "tables.md"\n\nAfter.\n'
    out = docs_site.expand_includes(page, tmp_path)
    assert out == "# Roadmap\n\nIntro.\n\n| A | B |\n| --- | --- |\n\nAfter.\n"
    assert "--8<--" not in out


def test_an_include_at_the_start_and_a_nested_include(tmp_path: Path) -> None:
    (tmp_path / "inner.md").write_text("inner text\n", encoding="utf-8")
    (tmp_path / "outer.md").write_text('outer\n--8<-- "inner.md"\n', encoding="utf-8")
    assert docs_site.expand_includes('--8<-- "outer.md"\n', tmp_path) == "outer\ninner text\n"


def test_an_indented_include_keeps_its_indentation(tmp_path: Path) -> None:
    (tmp_path / "note.md").write_text("line one\n\nline two\n", encoding="utf-8")
    page = '!!! note\n    --8<-- "note.md"\n'
    assert docs_site.expand_includes(page, tmp_path) == "!!! note\n    line one\n\n    line two\n"


def test_an_include_inside_a_sentence_is_text(tmp_path: Path) -> None:
    """Only a line by itself is an include: prose that quotes the syntax stays as written."""
    page = 'Write `--8<-- "file.md"` on its own line.\n'
    assert docs_site.expand_includes(page, tmp_path) == page


def test_includes_nested_without_end_stop(tmp_path: Path) -> None:
    (tmp_path / "loop.md").write_text('--8<-- "loop.md"\n', encoding="utf-8")
    with pytest.raises(SystemExit):
        docs_site.expand_includes('--8<-- "loop.md"\n', tmp_path)


def test_every_page_of_the_site_expands_without_a_raw_include() -> None:
    """Every page of the navigation, as llms-full.txt reads it, holds no include line left."""
    import tomllib

    nav = tomllib.loads((docs_site.ROOT / "zensical.toml").read_text(encoding="utf-8"))
    pages = [p for p in docs_site.page_list(nav["project"]["nav"]) if not p.startswith("http")]
    for page in pages:
        text = (docs_site.DOCS / "en" / page).read_text(encoding="utf-8")
        if ".generated/" in text:
            continue  # built at site time (towncrier, git-cliff, roadmap.py)
        assert not docs_site.INCLUDE_LINE.search(docs_site.expand_includes(text)), page


def test_the_site_publishes_the_schema_history(tmp_path: Path) -> None:
    """ADR 0020 decision 3: `schema-history.json` beside `llms.txt`, the assembled history."""
    snap = load_script("schema_snapshots")
    path = docs_site.schema_history_file(tmp_path)
    assert path == tmp_path / "schema-history.json"
    assert path.read_text(encoding="utf-8") == snap.dump_index(snap.schema_history())

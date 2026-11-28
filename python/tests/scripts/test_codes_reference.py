"""scripts/codes_reference.py: the tables of codes come from the catalogue (SPEC-0014 R17)."""

from __future__ import annotations

from typing import Any

from conftest import load_script

codes_reference = load_script("codes_reference")


def test_the_shipped_tables_match_the_catalogue() -> None:
    assert codes_reference.stale() == []


def region(text: str) -> str:
    """The generated table of a page, between its markers."""
    start = text.index(codes_reference.START)
    return text[start : text.index(codes_reference.END, start)]


def test_every_code_has_one_row_in_its_table() -> None:
    entries = codes_reference.catalogue()
    pages = codes_reference.pages(entries)
    for entry in entries:
        rows = [
            line
            for text in pages.values()
            for line in region(text).splitlines()
            if line.startswith(f"| `{entry['code']}` |")
        ]
        # One row per language edition, in the page of its kind.
        assert len(rows) == len(codes_reference.LANGUAGES), entry["code"]


def test_a_missing_translation_is_reported() -> None:
    entries: list[dict[str, Any]] = codes_reference.catalogue()
    first = entries[0]["code"]
    unknown = {**entries[0], "code": "FM-E999"}
    problems = codes_reference.translation_problems("it", [*entries, unknown])
    assert any("FM-E999" in p for p in problems)
    assert not any(first in p for p in problems)


def test_a_stale_table_is_reported(monkeypatch: Any) -> None:
    entries = codes_reference.catalogue()
    changed = [{**entries[0], "fix": entries[0]["fix"] + " (changed)"}, *entries[1:]]
    assert codes_reference.stale(changed)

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


def test_a_translation_of_an_older_english_text_is_reported() -> None:
    entries = codes_reference.catalogue()
    assert codes_reference.translation_problems("it", entries) == []
    changed = [{**entries[0], "meaning": entries[0]["meaning"] + " (changed)"}, *entries[1:]]
    problems = codes_reference.translation_problems("it", changed)
    assert problems == [
        "i18n/codes.it.yaml: FM-E001 is translated from an older English text; update it, "
        "then: python scripts/codes_reference.py --stamp FM-E001"
    ]


def test_the_hash_covers_the_meaning_and_the_fix() -> None:
    entry = {"meaning": "a", "fix": "b"}
    base = codes_reference.source_hash(entry)
    assert len(base) == 12
    assert codes_reference.source_hash({**entry, "fix": "c"}) != base
    assert codes_reference.source_hash({**entry, "meaning": "c"}) != base


def test_stamp_records_the_current_hash(tmp_path: Any, monkeypatch: Any) -> None:
    source = codes_reference.translation_file("it")
    copy = tmp_path / source.name
    copy.write_text(source.read_text(encoding="utf-8"), encoding="utf-8")
    monkeypatch.setattr(codes_reference, "I18N", tmp_path)
    monkeypatch.setattr(codes_reference, "ROOT", tmp_path)
    data = codes_reference.translations("it")
    data["FM-E008"]["source"] = "000000000000"
    import yaml

    copy.write_text(yaml.safe_dump(data, allow_unicode=True, sort_keys=False), encoding="utf-8")
    assert any("FM-E008" in p for p in codes_reference.translation_problems("it"))
    assert codes_reference.stamp(["FM-E008"]) == 0
    assert codes_reference.translation_problems("it") == []
    assert codes_reference.stamp(["FM-E999"]) == 1

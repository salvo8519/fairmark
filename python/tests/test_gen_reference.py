"""scripts/gen_reference.py: the pages it generates for the site and the Italian method titles."""

from __future__ import annotations

import importlib.util
import re
from pathlib import Path

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]
_spec = importlib.util.spec_from_file_location("gen_reference", ROOT / "scripts/gen_reference.py")
assert _spec and _spec.loader
gr = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(gr)


def test_every_registered_method_has_an_italian_title() -> None:
    ids = [m["id"] for m in fm.methods()]
    assert gr.title_problems(ids, gr.load_titles("it"), "it") == []


def test_missing_title_is_reported() -> None:
    problems = gr.title_problems(["ex.one", "ex.two"], {"ex.one": "Uno"}, "it")
    assert problems == ["ex.two: no title in i18n/method_titles/it.yaml"]


def test_unknown_id_is_reported() -> None:
    problems = gr.title_problems(["ex.one"], {"ex.one": "Uno", "ex.gone": "Via"}, "it")
    assert problems == ["ex.gone: listed in i18n/method_titles/it.yaml but not a registered method"]


def test_empty_title_is_reported() -> None:
    problems = gr.title_problems(["ex.one"], {"ex.one": " "}, "it")
    assert problems == ["ex.one: empty or non-text title in i18n/method_titles/it.yaml"]


def test_every_include_of_a_generated_reference_page_names_a_generated_file() -> None:
    """ADR 0020 decision 5: committed pages include `.generated/reference/` files, written by
    the generator before every documentation build; the methods reference is one line."""
    names = {name for lang in gr.TEXT for name in gr.pages(lang)}
    included = set()
    for page in sorted((ROOT / "docs").rglob("*.md")):
        for match in re.finditer(r'--8<-- "\.generated/reference/([a-z.-]+)"', page.read_text()):
            included.add(match.group(1))
    assert included == names
    for lang in gr.TEXT:
        page = ROOT / "docs" / lang / "reference" / "methods.md"
        assert page.read_text() == f'--8<-- ".generated/reference/methods.{lang}.md"\n'


def test_the_generated_pages_carry_the_status_and_the_count() -> None:
    en, it = gr.pages("en"), gr.pages("it")
    assert en["methods.en.md"].startswith("# Methods reference\n")
    assert "## `coc.wacc`" in en["methods.en.md"]
    # The Italian reference names each method by its Italian title (i18n/method_titles/it.yaml).
    assert "**Weighted average cost of capital (WACC)** · method version" in en["methods.en.md"]
    assert (
        "**Costo medio ponderato del capitale (WACC)** · versione del metodo" in it["methods.it.md"]
    )
    assert "| Available | " in en["methods-status.en.md"]
    assert "#method-status" in it["methods-status.it.md"]
    total = len(fm.methods())
    assert en["methods-summary.en.md"].startswith(f"{total} methods, ")
    assert it["methods-summary.it.md"].startswith(f"{total} metodi, ")


def test_the_generator_writes_only_below_its_output_folder(tmp_path: Path) -> None:
    gr.main(tmp_path)
    assert sorted(p.name for p in tmp_path.iterdir()) == sorted(
        name for lang in gr.TEXT for name in gr.pages(lang)
    )

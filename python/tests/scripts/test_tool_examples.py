"""scripts/tool_examples.py: the example files are current and come from golden cases."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
import yaml
from conftest import ROOT, load_script

tool_examples = load_script("tool_examples")


def test_the_shipped_file_is_current() -> None:
    assert tool_examples.main(["--check"]) == 0


def test_every_example_is_the_input_of_its_golden_case() -> None:
    built = tool_examples.build()
    assert built, "no examples"
    for method, entry in built.items():
        assert "minimal" in entry, method
        for kind in ("minimal", "maximal"):
            if kind in entry:
                source = ROOT / entry[kind]["source"]
                case = yaml.safe_load(source.read_text(encoding="utf-8"))
                assert case["method"] == method and case["input"] == entry[kind]["input"]
    assert all(json.loads(tool_examples.render(e)) == e for e in built.values())


def test_check_fails_on_a_stale_missing_or_stray_file(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    out = tmp_path / "tool_examples"
    monkeypatch.setattr(tool_examples, "OUTPUT", out)
    assert tool_examples.main(["--check"]) == 1  # every file missing
    assert tool_examples.main([]) == 0
    assert tool_examples.main(["--check"]) == 0
    (out / "tvm.npv.json").write_text("{}\n", encoding="utf-8")
    (out / "zz.gone.json").write_text("{}\n", encoding="utf-8")
    assert tool_examples.main(["--check"]) == 1
    assert tool_examples.main([]) == 0
    assert not (out / "zz.gone.json").exists()
    assert tool_examples.main(["--check"]) == 0


@pytest.mark.parametrize("text", ["maximal: x\n", "minimal: a\nextra: b\n", "minimal: ''\n"])
def test_a_choice_file_of_another_shape_is_refused(tmp_path: Path, text: str) -> None:
    (tmp_path / "tvm.npv.yaml").write_text(text, encoding="utf-8")
    with pytest.raises(SystemExit, match="expected `minimal: <case>`"):
        tool_examples.choices(tmp_path)


def test_the_choices_live_outside_the_golden_cases() -> None:
    """Every `*.yaml` below tests/golden/ is a golden case: the choices are kept apart."""
    assert tool_examples.CHOICES.resolve().parent == (ROOT / "tests").resolve()
    assert not list((ROOT / "tests" / "golden").rglob("tool_examples*"))

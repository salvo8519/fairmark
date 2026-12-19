"""The examples in the docstrings of the helper modules run and show what the engine returns.

The Python API reference (docs/en/reference/python.md) publishes these docstrings, so a shown
value that the engine no longer returns would be published as if it were true (issue #288).
A value cut short with `...` is compared up to the cut.
"""

from __future__ import annotations

import doctest
import importlib

import pytest

MODULES = [
    "dates",
    "series",
    "rates",
    "tvm",
    "loans",
    "coc",
    "tv",
    "dcf",
    "statements",
    "ratios",
    "analysis",
]


@pytest.mark.parametrize("name", MODULES)
def test_the_docstring_examples_run(name: str) -> None:
    module = importlib.import_module(f"fairmark.{name}")
    failures, _tried = doctest.testmod(module, optionflags=doctest.ELLIPSIS, verbose=False)
    assert failures == 0

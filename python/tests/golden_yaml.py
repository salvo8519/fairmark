"""Golden cases read the way the Python golden runners need them (SPEC-0014 R33, T18).

A decimal written as a plain YAML number (`0.095`) is loaded as a `Decimal` from its text,
never as a Python `float`: a float given to the SDK is reported as warning FM-W017 (R33), and a
golden case states decimals, not binary floating-point numbers. Everything else is loaded as
`yaml.safe_load` loads it.
"""

from __future__ import annotations

from decimal import Decimal
from pathlib import Path
from typing import Any

import yaml

# YAML 1.1 special floats, spelt as PyYAML accepts them.
_SPECIAL = {".inf": "Infinity", ".nan": "NaN"}


class DecimalLoader(yaml.SafeLoader):
    """`yaml.SafeLoader` with every YAML float constructed as a `Decimal`."""


def _decimal(loader: yaml.SafeLoader, node: yaml.ScalarNode) -> Decimal:
    text = str(loader.construct_scalar(node)).replace("_", "")
    if ":" in text:
        # A base-60 float (`1:30.5`) has no exact decimal reading here: refused, never guessed.
        raise yaml.constructor.ConstructorError(
            None, None, f"base-60 number {text!r}: write the decimal", node.start_mark
        )
    sign = "-" if text.startswith("-") else ""
    special = _SPECIAL.get(text.lstrip("+-").lower())
    return Decimal(sign + special) if special else Decimal(text)


DecimalLoader.add_constructor("tag:yaml.org,2002:float", _decimal)


def loads(text: str) -> Any:
    """A YAML document with its decimals as `Decimal`."""
    return yaml.load(text, Loader=DecimalLoader)


def load_case(path: Path) -> dict[str, Any]:
    """The golden case at `path`, its decimals as `Decimal`."""
    case: dict[str, Any] = loads(path.read_text(encoding="utf-8"))
    return case

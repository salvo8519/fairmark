"""A `oneOf` of objects tagged by one `const` property compares as an enumeration of its tags.

SPEC-0005 R34 and AC24 (amendment H, Open question 2): a new member of a tagged `oneOf` (a new
adjustment kind) is a value added to an input enumeration, so additive (`releases.md`); a member
removed or retagged is breaking; every other `oneOf` comparison is unchanged.
"""

from __future__ import annotations

import copy
from typing import Any

from conftest import load_script

snap = load_script("schema_snapshots")


def member(tag: str, **fields: dict[str, Any]) -> dict[str, Any]:
    return {
        "type": "object",
        "additionalProperties": False,
        "properties": {"kind": {"type": "string", "const": tag}, **fields},
        "required": ["kind", *fields],
    }


AMOUNT = {"type": "string"}
TAGGED = {
    "oneOf": [
        member("operating_cash", amount=AMOUNT),
        member("tax_instalments", amount=AMOUNT, maturity={"$ref": "#/$defs/Maturity"}),
    ]
}


def with_members(*members: dict[str, Any]) -> dict[str, Any]:
    return {"oneOf": list(members)}


def test_a_tagged_member_added_is_additive() -> None:
    new = with_members(
        TAGGED["oneOf"][0], member("intercompany_financing", amount=AMOUNT), TAGGED["oneOf"][1]
    )
    assert snap.classify("m", TAGGED, new) == []


def test_a_tagged_member_added_in_a_definition_is_additive() -> None:
    old = {"$defs": {"Adjustment": TAGGED}}
    new = {"$defs": {"Adjustment": with_members(*TAGGED["oneOf"], member("x", amount=AMOUNT))}}
    assert snap.classify("m", old, new) == []


def test_a_tagged_member_removed_is_breaking() -> None:
    new = with_members(TAGGED["oneOf"][1])
    assert snap.classify("m", TAGGED, new) == ["m: member 'operating_cash' of 'oneOf' removed"]


def test_a_tagged_member_retagged_is_breaking() -> None:
    retagged = copy.deepcopy(TAGGED)
    retagged["oneOf"][0]["properties"]["kind"]["const"] = "cash_for_operations"
    assert snap.classify("m", TAGGED, retagged) == ["m: member 'operating_cash' of 'oneOf' removed"]


def test_a_tagged_member_changed_is_compared_field_by_field() -> None:
    changed = copy.deepcopy(TAGGED)
    del changed["oneOf"][1]["properties"]["maturity"]
    changed["oneOf"][1]["required"].remove("maturity")
    assert snap.classify("m", TAGGED, changed) == [
        "m.oneOf['tax_instalments'].maturity: field removed"
    ]
    required = copy.deepcopy(TAGGED)
    required["oneOf"][0]["properties"]["label"] = {"type": "string"}
    required["oneOf"][0]["required"].append("label")
    assert snap.classify("m", TAGGED, required) == ["m.oneOf['operating_cash'].label: now required"]


def test_a_different_tag_property_is_breaking() -> None:
    other = copy.deepcopy(TAGGED)
    for m in other["oneOf"]:
        m["properties"]["type"] = m["properties"].pop("kind")
        m["required"] = ["type" if r == "kind" else r for r in m["required"]]
    # Compared member by member, as an untagged `oneOf`: the old tag is gone in each one.
    assert "m.oneOf[0].kind: field removed" in snap.classify("m", TAGGED, other)


def test_an_untagged_one_of_is_compared_as_before() -> None:
    old = {"oneOf": [{"properties": {"destination": AMOUNT}}, {"properties": {"split": AMOUNT}}]}
    added = {"oneOf": [*old["oneOf"], {"properties": {"other": AMOUNT}}]}
    assert snap.classify("m", old, added) == ["m: 'oneOf' changed"]
    changed = {"oneOf": [{"properties": {"destination": {"type": "number"}}}, old["oneOf"][1]]}
    assert snap.classify("m", old, changed) == ["m.oneOf[0].destination: 'type' changed"]


def test_members_with_repeated_tags_are_not_tagged() -> None:
    repeated = with_members(member("a", amount=AMOUNT), member("a", other=AMOUNT))
    added = with_members(*repeated["oneOf"], member("b", amount=AMOUNT))
    assert snap.classify("m", repeated, added) == ["m: 'oneOf' changed"]


def test_an_output_tagged_member_added_is_additive() -> None:
    new = with_members(*TAGGED["oneOf"], member("x", amount=AMOUNT))
    assert snap.classify("m", TAGGED, new, output=True) == []

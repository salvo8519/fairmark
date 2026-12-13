"""Build the Fairmark skill for Claude: the zip file uploaded in Claude (Customize > Skills).

    uv run --no-project python packaging/claude-skill/build.py
    ... build.py --out DIR            # another output directory (default dist/claude-skill)
    ... build.py --allow-untagged     # development only: build from a commit without its tag

The skill is the folder ``skills/fairmark/``, in the Agent Skills format
(https://agentskills.io/specification): a ``SKILL.md`` with YAML front matter (``name`` and
``description``) and Markdown instructions. Claude takes a zip archive whose root is the skill
folder itself (https://support.claude.com/en/articles/12512198-how-to-create-custom-skills),
so the archive holds ``fairmark/SKILL.md``.

Before writing the archive the build checks the front matter against both documents: ``name``
of 1 to 64 lowercase letters, digits and single hyphens, equal to the folder name;
``description`` of 1 to 200 characters (the limit of Claude, stricter than the 1024 of the
Agent Skills specification). The front matter is read as ``key: value`` lines, one line per
field, which is the only form the skill uses; anything else is refused.

The skill describes the engine of its release, so the archive is built from the tag of that
release: without the tag ``main()`` stops with exit status 1, unless ``--allow-untagged`` is
given for development. The archive is stored without compression, with a fixed timestamp and
mode (``release_common.stored_zip``): the same commit gives the same bytes.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import pins  # noqa: E402  (packaging/pins.py)
import release_common  # noqa: E402  (packaging/release_common.py)

ROOT = release_common.ROOT
SKILL = ROOT / "skills" / "fairmark"
DEFAULT_OUT = ROOT / "dist" / "claude-skill"

NAME = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*\Z")
NAME_MAX = 64
# Claude accepts at most 200 characters; the Agent Skills specification allows 1024.
DESCRIPTION_MAX = 200
FRONT_MATTER = re.compile(r"\A---\n(.*?)\n---\n", re.DOTALL)
FIELD = re.compile(r"^([a-z][a-z-]*): (\S.*)\Z")


def front_matter(skill: Path = SKILL) -> dict[str, str]:
    """The front matter of ``SKILL.md`` as a mapping, refused unless it is ``key: value`` lines."""
    text = (skill / "SKILL.md").read_text(encoding="utf-8")
    match = FRONT_MATTER.match(text)
    if not match:
        raise ValueError("SKILL.md must start with front matter between '---' lines")
    fields: dict[str, str] = {}
    for line in match.group(1).splitlines():
        parsed = FIELD.match(line)
        if not parsed:
            raise ValueError(f"front matter line is not 'key: value' on one line: {line!r}")
        key, value = parsed.groups()
        if key in fields:
            raise ValueError(f"front matter field {key!r} appears twice")
        fields[key] = value.strip()
    return fields


def validate(skill: Path = SKILL) -> None:
    """Refuse a skill that the Agent Skills specification or Claude rejects, with every
    problem found."""
    fields = front_matter(skill)
    problems = []
    name = fields.get("name", "")
    if not (1 <= len(name) <= NAME_MAX and NAME.match(name)):
        problems.append(
            f"name {name!r}: 1 to {NAME_MAX} lowercase letters, digits and single hyphens"
        )
    if name != skill.name:
        problems.append(f"name {name!r} differs from the folder name {skill.name!r}")
    description = fields.get("description", "")
    if not 1 <= len(description) <= DESCRIPTION_MAX:
        problems.append(
            f"description has {len(description)} characters, Claude accepts 1 to {DESCRIPTION_MAX}"
        )
    if problems:
        raise ValueError("SKILL.md is not a valid skill:\n  " + "\n  ".join(problems))


def members(skill: Path = SKILL) -> dict[str, bytes]:
    """The files of the archive: every file of the skill folder, under the folder name. The
    skill must install the release of the project version (``packaging/pins.py``)."""
    validate(skill)
    text = (skill / "SKILL.md").read_text(encoding="utf-8")
    if text != pins.synced_skill(text):
        raise ValueError(
            "SKILL.md does not install the release of the project version: "
            "run python packaging/pins.py --write"
        )
    return {
        f"{skill.name}/{path.relative_to(skill).as_posix()}": path.read_bytes()
        for path in sorted(skill.rglob("*"))
        if path.is_file()
    }


def build(out_dir: Path = DEFAULT_OUT, skill: Path = SKILL) -> Path:
    """Write ``fairmark-skill-<version>.zip`` in ``out_dir`` and return its path."""
    version, _ = release_common.versions()
    out_dir.mkdir(parents=True, exist_ok=True)
    path = out_dir / f"{skill.name}-skill-{version}.zip"
    path.write_bytes(release_common.stored_zip(members(skill)))
    return path


def release_problem() -> str | None:
    """Why this checkout is not the release tag of its version, or None when it is. The skill
    describes the engine of that release, which may differ from any other commit."""
    return release_common.release_problem("The skill describes fairmark {version}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n")[0])
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT, help="output directory")
    parser.add_argument(
        "--allow-untagged",
        action="store_true",
        help="development only: build even when HEAD is not the release tag of its version",
    )
    args = parser.parse_args(argv)
    problem = release_problem()
    if problem and not args.allow_untagged:
        print(f"error: {problem} (or pass --allow-untagged for development).", file=sys.stderr)
        return 1
    try:
        path = build(args.out)
    except ValueError as err:
        print(err, file=sys.stderr)
        return 1
    if problem:
        print(f"warning: {problem}.", file=sys.stderr)
    print(path)
    return 0


if __name__ == "__main__":
    sys.exit(main())

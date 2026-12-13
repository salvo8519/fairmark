"""Release notes and changelog as the documentation site renders them between releases."""

from __future__ import annotations

import importlib.util
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
_spec = importlib.util.spec_from_file_location("docs_site", ROOT / "scripts/docs.py")
assert _spec and _spec.loader
docs_site = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(docs_site)


def test_unreleased_title_carries_no_date() -> None:
    draft = "## Fairmark Unreleased — 2026-11-08\n\n### New\n\n- Something new."
    assert docs_site.undated_draft(draft) == "## Fairmark Unreleased\n\n### New\n\n- Something new."


def test_released_sections_keep_their_date() -> None:
    released = "## Fairmark 0.1.0 — 2026-12-01\n\n### New\n\n- Something new."
    assert docs_site.undated_draft(released) == released


def test_placeholder_without_changes_is_unchanged() -> None:
    empty = "## Fairmark Unreleased\n\nNo user-facing changes since the last release."
    assert docs_site.undated_draft(empty) == empty


def _git(repo: Path, *args: str) -> None:
    subprocess.run(["git", *args], cwd=repo, check=True, capture_output=True)


@pytest.mark.skipif(shutil.which("git-cliff") is None, reason="git-cliff not installed")
def test_numerical_changes_name_the_method_versions(tmp_path: Path) -> None:
    _git(tmp_path, "init", "-q", "-b", "main")
    _git(tmp_path, "config", "user.name", "Test")
    _git(tmp_path, "config", "user.email", "test@example.org")
    _git(
        tmp_path,
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "fix(tvm): exact discounting at negative rates\n\n"
        "Numerical-change: tvm.npv v1 -> v2\n"
        "Numerical-change: dcf.fcff v1 -> v2\n"
        "Signed-off-by: Test <test@example.org>",
    )
    _git(
        tmp_path,
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "feat(coc): weighted average cost of capital\n\nSigned-off-by: Test <test@example.org>",
    )
    out = subprocess.run(
        ["git-cliff", "--config", str(ROOT / "cliff.toml"), "--repository", str(tmp_path)],
        check=True,
        capture_output=True,
        text=True,
        encoding="utf-8",
    ).stdout
    assert (
        "- **tvm**: Exact discounting at negative rates. "
        "Method versions: tvm.npv v1 -> v2, dcf.fcff v1 -> v2"
    ) in out
    assert "- **coc**: Weighted average cost of capital\n" in out


# ------------------------------------------------------------------------------------------
# Every edition of the release notes on the site (ADR 0011, issue #163)

ITALIAN = {
    "draft_title": "Fairmark, modifiche non ancora rilasciate",
    "empty_draft": "Nessuna modifica per gli utenti dall'ultima versione.",
}
NOTES = (
    "# Note di rilascio\n\nIntro.\n\n<!-- release notes start -->\n\n"
    "## Fairmark 0.1.0 — 2026-12-01\n\n- Primo.\n"
)


def test_the_draft_takes_the_title_of_its_language() -> None:
    draft = "## Fairmark Unreleased — 2026-12-09\n\n### Novità\n\n- Nuovo."
    out = docs_site.with_draft(NOTES, draft, ITALIAN, "RELEASE_NOTES.it.md")
    assert out == (
        "# Note di rilascio\n\nIntro.\n\n<!-- release notes start -->\n\n"
        "## Fairmark, modifiche non ancora rilasciate\n\n### Novità\n\n- Nuovo.\n\n"
        "## Fairmark 0.1.0 — 2026-12-01\n\n- Primo.\n"
    )


def test_an_empty_draft_says_so_in_its_language() -> None:
    out = docs_site.with_draft(NOTES, "No significant changes.", ITALIAN, "RELEASE_NOTES.it.md")
    assert (
        "## Fairmark, modifiche non ancora rilasciate\n\n"
        "Nessuna modifica per gli utenti dall'ultima versione.\n\n## Fairmark 0.1.0"
    ) in out


def test_notes_without_the_marker_stop_the_build() -> None:
    with pytest.raises(SystemExit, match=r"RELEASE_NOTES\.it\.md: release notes marker missing"):
        docs_site.with_draft("# Note\n", "", ITALIAN, "RELEASE_NOTES.it.md")


def test_every_language_with_release_notes_has_an_edition() -> None:
    editions = docs_site.release_note_editions()
    assert list(editions) == ["RELEASE_NOTES.md", "RELEASE_NOTES.it.md"]
    options, texts = editions["RELEASE_NOTES.it.md"]
    assert options[:2] == ["--config", str(ROOT / "i18n" / "it.towncrier.toml")]
    assert set(texts) == {"draft_title", "empty_draft"}
    for name in editions:
        assert docs_site.MARKER in (ROOT / name).read_text(encoding="utf-8")
    assert (ROOT / "docs/it/project/release-notes.md").read_text(encoding="utf-8") == (
        '--8<-- ".generated/RELEASE_NOTES.it.md"\n'
    )


def test_the_italian_site_publishes_its_release_notes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A generated page in an English-only section is linked in Italian, not to English."""
    for lang in ("en", "it"):
        page = tmp_path / lang / "project" / "release-notes.md"
        page.parent.mkdir(parents=True)
        page.write_text("# Release notes\n", encoding="utf-8")
    (tmp_path / "en" / "project" / "changelog.md").write_text("# Changelog\n", encoding="utf-8")
    monkeypatch.setattr(docs_site, "DOCS", tmp_path)
    cfg = {
        "sections": {"Project": "Progetto"},
        "english_only": ["project/*.md"],
        "generated": ["project/release-notes.md"],
    }
    nav = [{"Project": [{"a": "project/release-notes.md"}, {"b": "project/changelog.md"}]}]
    assert docs_site.translate_nav(nav, cfg, "https://example.org/") == [
        {
            "Progetto": [
                {"a": "project/release-notes.md"},
                {"Changelog (English)": "https://example.org/project/changelog/"},
            ]
        }
    ]

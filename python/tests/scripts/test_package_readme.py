"""scripts/package_readme.py: the README that PyPI and crates.io show (issue #476)."""

from __future__ import annotations

import re
import tomllib
from pathlib import Path
from typing import Any

import pytest
from conftest import ROOT, load_script

package_readme = load_script("package_readme")

TARGET = package_readme.Target(
    repository="https://github.com/example/project",
    site="https://example.invalid/project/",
    tag="v1.2.0-rc.1",
    docs="docs/en",
    pages=frozenset({"docs/en/index.md", "docs/en/guides/cli.md", "docs/en/methods/index.md"}),
    directories=frozenset({"specs", "docs/en/project/adr"}),
    files=frozenset({"LICENSE", "docs/en/notes.md", "assets/banner.png", "assets/flow.png"}),
)
BLOB = "https://github.com/example/project/blob/v1.2.0-rc.1"
TREE = "https://github.com/example/project/tree/v1.2.0-rc.1"
RAW = "https://raw.githubusercontent.com/example/project/v1.2.0-rc.1"


# ---- Where a relative path points


def test_a_file_links_the_release_tag_and_a_directory_its_tree() -> None:
    assert TARGET.link("LICENSE") == f"{BLOB}/LICENSE"
    assert TARGET.link("specs") == f"{TREE}/specs"
    assert TARGET.link("docs/en/project/adr") == f"{TREE}/docs/en/project/adr"


def test_a_page_of_the_site_navigation_links_the_site() -> None:
    assert TARGET.link("docs/en/guides/cli.md") == "https://example.invalid/project/guides/cli/"
    assert TARGET.link("docs/en/index.md") == "https://example.invalid/project/"
    assert TARGET.link("docs/en/methods/index.md") == "https://example.invalid/project/methods/"
    # A documentation file outside the navigation has no certain page: GitHub.
    assert TARGET.link("docs/en/notes.md") == f"{BLOB}/docs/en/notes.md"


def test_an_image_is_served_raw_from_the_release_tag() -> None:
    assert TARGET.image("assets/banner.png") == f"{RAW}/assets/banner.png"


def test_a_path_that_is_not_in_the_repository_is_refused() -> None:
    with pytest.raises(package_readme.ReadmeError, match=r"MISSING\.md"):
        TARGET.link("MISSING.md")
    with pytest.raises(package_readme.ReadmeError, match=r"missing\.png"):
        TARGET.image("missing.png")


@pytest.mark.parametrize(
    ("url", "relative"),
    [
        ("LICENSE", True),
        ("docs/en/project/adr/", True),
        ("./specs/README.md#rules", True),
        ("https://example.invalid/page", False),
        ("mailto:someone@example.invalid", False),
        ("//example.invalid/page", False),
        ("#install", False),
        ("", False),
    ],
)
def test_is_relative(url: str, relative: bool) -> None:
    assert package_readme.is_relative(url) is relative


def test_absolute_keeps_the_anchor_and_leaves_absolute_urls_alone() -> None:
    assert package_readme.absolute("./LICENSE#grant", TARGET.link) == f"{BLOB}/LICENSE#grant"
    assert package_readme.absolute("specs/", TARGET.link) == f"{TREE}/specs"
    for url in ("https://example.invalid/a", "#install"):
        assert package_readme.absolute(url, TARGET.link) == url


@pytest.mark.parametrize("url", ["../other/file.md", "/etc/hosts", "./"])
def test_a_path_outside_the_repository_is_refused(url: str) -> None:
    with pytest.raises(package_readme.ReadmeError, match="outside the repository"):
        package_readme.absolute(url, TARGET.link)


# ---- The banner


def test_a_picture_block_becomes_its_image() -> None:
    text = (
        '<a href="https://example.invalid/">\n'
        "  <picture>\n"
        '    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">\n'
        '    <img alt="Project banner" src="assets/banner-light.svg" width="100%">\n'
        "  </picture>\n"
        "</a>\n"
    )
    assert package_readme.replace_picture(text, f"{RAW}/assets/banner.png") == (
        '<a href="https://example.invalid/">\n'
        f'  <img alt="Project banner" src="{RAW}/assets/banner.png" width="100%">\n'
        "</a>\n"
    )


def test_a_picture_block_without_an_image_is_refused() -> None:
    with pytest.raises(package_readme.ReadmeError, match="no <img>"):
        package_readme.replace_picture("<picture><source srcset='a.svg'></picture>", "x")


# ---- The diagrams

FLOW = "flowchart LR\n    A --> B\n"
MERMAID = f"Before.\n\n```mermaid\n{FLOW}```\n\nAfter.\n"


def test_mermaid_blocks_are_found_and_other_code_blocks_are_not() -> None:
    text = MERMAID + "\n```python\nprint('flowchart')\n```\n"
    assert package_readme.mermaid_blocks(text) == [FLOW]


def test_the_key_of_a_diagram_changes_with_its_source() -> None:
    key = package_readme.diagram_key(FLOW)
    assert re.fullmatch(r"[0-9a-f]{12}", key)
    assert package_readme.diagram_key(FLOW + "    B --> C\n") != key


def test_a_mermaid_block_becomes_the_image_of_its_diagram() -> None:
    diagrams = {package_readme.diagram_key(FLOW): package_readme.Diagram("flow", "A leads to B.")}
    out = package_readme.replace_mermaid(MERMAID, diagrams, lambda path: f"{RAW}/{path}")
    src = f"{RAW}/{package_readme.DIAGRAM_DIR}/flow.png"
    assert out == f'Before.\n\n<img alt="A leads to B." src="{src}" width="100%">\n\nAfter.\n'


def test_a_mermaid_block_without_an_image_is_refused_with_its_key() -> None:
    with pytest.raises(package_readme.ReadmeError) as failure:
        package_readme.replace_mermaid(MERMAID, {}, TARGET.image)
    assert package_readme.diagram_key(FLOW) in str(failure.value)
    assert "render" in str(failure.value)


def test_every_mermaid_block_of_the_readme_has_its_image() -> None:
    """A third diagram, or an edited one, cannot be published as source code."""
    text = (ROOT / package_readme.SOURCE).read_text(encoding="utf-8")
    keys = [package_readme.diagram_key(source) for source in package_readme.mermaid_blocks(text)]
    assert keys, "README.md has no Mermaid block: remove the entries of DIAGRAMS"
    assert set(keys) == set(package_readme.DIAGRAMS)
    for diagram in package_readme.DIAGRAMS.values():
        assert (ROOT / diagram.path).read_bytes().startswith(b"\x89PNG"), diagram.path
        assert diagram.alt.endswith(".") and diagram.alt.count(". ") == 0, "one sentence"
        assert '"' not in diagram.alt


def test_the_banner_is_a_png_of_the_light_banner() -> None:
    assert (ROOT / package_readme.BANNER).read_bytes().startswith(b"\x89PNG")
    assert (ROOT / package_readme.BANNER_SVG).is_file()


def test_the_diagrams_are_drawn_with_the_brand_palette() -> None:
    brand = (ROOT / "docs" / "en" / "project" / "brand.md").read_text(encoding="utf-8")
    palette = {*re.findall(r"#[0-9A-F]{6}", brand), "#FFFFFF"}
    used = {v for v in package_readme.MERMAID_CONFIG["themeVariables"].values() if v[0] == "#"}
    assert used and used <= palette


def test_the_render_commands() -> None:
    banner = package_readme.banner_command(Path("in.svg"), Path("out.png"))
    assert banner == ["rsvg-convert", "--zoom", "2", "--output", "out.png", "in.svg"]
    plain = package_readme.mermaid_command(Path("d.mmd"), Path("d.png"), Path("c.json"), None)
    assert plain[:5] == ["mmdc", "--input", "d.mmd", "--output", "d.png"]
    assert "--puppeteerConfigFile" not in plain
    with_chrome = package_readme.mermaid_command(
        Path("d.mmd"), Path("d.png"), Path("c.json"), Path("p.json")
    )
    assert with_chrome[-2:] == ["--puppeteerConfigFile", "p.json"]


# ---- Links and images


def rewrite(text: str) -> Any:
    return package_readme.rewrite_links(text, TARGET.link, TARGET.image)


def test_markdown_links_and_images_become_absolute() -> None:
    assert rewrite("See the [license](LICENSE) and [`specs/`](specs/).") == (
        f"See the [license]({BLOB}/LICENSE) and [`specs/`]({TREE}/specs)."
    )
    assert rewrite("![Flow](assets/flow.png)") == f"![Flow]({RAW}/assets/flow.png)"


def test_a_badge_keeps_its_absolute_image_and_gets_an_absolute_link() -> None:
    badge = "[![License](https://example.invalid/badge.svg)](LICENSE)"
    assert rewrite(badge) == f"[![License](https://example.invalid/badge.svg)]({BLOB}/LICENSE)"
    local = "[![Flow](assets/flow.png)](docs/en/guides/cli.md)"
    assert rewrite(local) == (
        f"[![Flow]({RAW}/assets/flow.png)](https://example.invalid/project/guides/cli/)"
    )


def test_html_links_and_images_become_absolute() -> None:
    assert rewrite('<a href="LICENSE"><img src="assets/flow.png" alt="Flow"></a>') == (
        f'<a href="{BLOB}/LICENSE"><img src="{RAW}/assets/flow.png" alt="Flow"></a>'
    )


def test_absolute_links_and_anchors_are_untouched() -> None:
    text = 'Read [the site](https://example.invalid/), [below](#install), <a href="#top">top</a>.'
    assert rewrite(text) == text


def test_code_is_untouched() -> None:
    text = (
        "Call `items[0](LICENSE)` as shown.\n"
        "\n"
        "```python\n"
        "link = '[license](LICENSE)'\n"
        '<a href="LICENSE">\n'
        "```\n"
        "\n"
        "[license](LICENSE)\n"
    )
    assert rewrite(text) == text.replace("\n[license](LICENSE)\n", f"\n[license]({BLOB}/LICENSE)\n")


def test_relative_targets_lists_what_a_package_index_cannot_follow() -> None:
    text = '[a](LICENSE) [b](https://example.invalid/) <img src="assets/flow.png"> [c](#d)'
    assert package_readme.relative_targets(text) == ["LICENSE", "assets/flow.png"]
    assert package_readme.relative_targets(rewrite(text)) == []


def test_problems_name_each_thing_a_package_index_does_not_show() -> None:
    assert package_readme.problems("Plain text with [a link](https://example.invalid/).") == []
    found = package_readme.problems(
        MERMAID + '<picture><source srcset="assets/a.svg"></picture>\n[license](LICENSE)\n'
    )
    assert any("LICENSE" in p for p in found)
    assert any("assets/a.svg" in p for p in found)
    assert "a <picture> block" in found
    assert "a Mermaid block" in found


# ---- The whole file


def test_the_package_readme_changes_only_what_the_indexes_cannot_show() -> None:
    diagrams = {package_readme.diagram_key(FLOW): package_readme.Diagram("flow", "A leads to B.")}
    target = package_readme.Target(
        repository=TARGET.repository,
        site=TARGET.site,
        tag=TARGET.tag,
        docs=TARGET.docs,
        pages=TARGET.pages,
        directories=TARGET.directories,
        files=TARGET.files | {package_readme.BANNER, f"{package_readme.DIAGRAM_DIR}/flow.png"},
    )
    text = (
        '<picture><img alt="Banner" src="assets/banner.svg"></picture>\n\n'
        f"# Title\n\nUnchanged prose, with `code`.\n\n```mermaid\n{FLOW}```\n\n[license](LICENSE)\n"
    )
    out = package_readme.package_readme(text, target, diagrams)
    assert out == (
        f"{package_readme.HEADER}\n\n"
        f'<img alt="Banner" src="{RAW}/{package_readme.BANNER}">\n\n'
        "# Title\n\nUnchanged prose, with `code`.\n\n"
        f'<img alt="A leads to B." src="{RAW}/{package_readme.DIAGRAM_DIR}/flow.png" '
        'width="100%">\n\n'
        f"[license]({BLOB}/LICENSE)\n"
    )


def test_nav_pages_reads_nested_sections() -> None:
    nav = [{"Home": "index.md"}, {"Guides": ["guides/cli.md", {"More": ["guides/mcp.md"]}]}]
    assert list(package_readme.nav_pages(nav)) == ["index.md", "guides/cli.md", "guides/mcp.md"]


def test_the_committed_file_is_current() -> None:
    assert package_readme.stale() == []


def test_the_committed_file_shows_on_a_package_index() -> None:
    text = (ROOT / package_readme.OUTPUT).read_text(encoding="utf-8")
    assert text.startswith(package_readme.HEADER + "\n")
    assert "Do not edit by hand" in package_readme.HEADER
    assert package_readme.problems(text) == []
    assert "<picture" not in text and "```mermaid" not in text
    assert package_readme.relative_targets(text) == []


def test_the_urls_are_pinned_to_the_release_tag_of_the_project_version() -> None:
    version = load_script("version").current()
    text = (ROOT / package_readme.OUTPUT).read_text(encoding="utf-8")
    images = re.findall(r'<img[^>]*\bsrc="([^"]+)"', text)
    raw = f"https://raw.githubusercontent.com/salvo8519/fairmark/v{version}/"
    assert images == [
        raw + package_readme.BANNER,
        *(raw + diagram.path for diagram in package_readme.DIAGRAMS.values()),
    ]
    github = set(re.findall(r"https://github\.com/salvo8519/fairmark/(?:blob|tree)/([^/]+)/", text))
    assert github == {f"v{version}"}
    assert f"(https://github.com/salvo8519/fairmark/blob/v{version}/README.it.md)" in text


def test_only_the_three_transformations_change_the_text() -> None:
    """Every line of the generated file that is not an image or a link is a line of README.md."""
    source = (ROOT / package_readme.SOURCE).read_text(encoding="utf-8").splitlines()
    text = (ROOT / package_readme.OUTPUT).read_text(encoding="utf-8")
    changed = [line for line in text.splitlines() if line not in source]
    assert changed[0] == package_readme.HEADER
    assert all("https://" in line for line in changed[1:])


def test_a_stale_file_is_reported(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    for name in (package_readme.SOURCE, "pyproject.toml", "zensical.toml", "Cargo.toml"):
        (tmp_path / name).write_bytes((ROOT / name).read_bytes())
    (tmp_path / "scripts").mkdir()
    # version.py reads the grammar of release versions from _common.py beside it.
    for script in ("version.py", "_common.py"):
        (tmp_path / "scripts" / script).write_bytes((ROOT / "scripts" / script).read_bytes())
    for line in package_readme.linked_paths((ROOT / package_readme.SOURCE).read_text("utf-8")):
        path = tmp_path / line
        if (ROOT / line).is_dir():
            path.mkdir(parents=True, exist_ok=True)
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.touch()
    for image in (package_readme.BANNER, *(d.path for d in package_readme.DIAGRAMS.values())):
        (tmp_path / image).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / image).touch()
    assert package_readme.stale(tmp_path) == [
        "packaging/package-readme.md is stale: run python scripts/package_readme.py write"
    ]
    output = tmp_path / package_readme.OUTPUT
    output.parent.mkdir()
    output.write_text(package_readme.generated(tmp_path), encoding="utf-8")
    assert package_readme.stale(tmp_path) == []
    # A new version moves every URL to its tag: the file of the previous version is stale.
    cargo = tmp_path / "Cargo.toml"
    current = load_script("version").current()
    cargo.write_text(
        cargo.read_text(encoding="utf-8").replace(f'version = "{current}"', 'version = "9.9.9"'),
        encoding="utf-8",
    )
    assert package_readme.stale(tmp_path) != []
    assert "/v9.9.9/" in package_readme.generated(tmp_path)


# ---- The packages publish the generated file


def test_the_python_package_and_the_published_crates_publish_the_generated_file() -> None:
    with (ROOT / "pyproject.toml").open("rb") as f:
        assert tomllib.load(f)["project"]["readme"] == package_readme.OUTPUT
    published = []
    for manifest in sorted((ROOT / "crates").glob("*/Cargo.toml")):
        with manifest.open("rb") as f:
            package = tomllib.load(f)["package"]
        if package.get("publish") is False:
            continue
        published.append(package["name"])
        assert (manifest.parent / package["readme"]).resolve() == ROOT / package_readme.OUTPUT
    assert published == ["fairmark-cli", "fairmark-core"]


def test_a_version_bump_rewrites_the_file() -> None:
    bump = (ROOT / "scripts" / "version.py").read_text(encoding="utf-8")
    assert '"scripts/package_readme.py", "write"' in bump.split("def bump(")[1]

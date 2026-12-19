# Shared snippets of the documentation

Files included by pages of both editions with `--8<-- "docs/_includes/<file>"`
(pymdownx.snippets, base path: the repository root). They live outside `docs/en` and `docs/it`,
so they are not pages of their own; `scripts/docs.py` expands them in `llms-full.txt`.

- `development-version.md` and `development-version.it.md`: the notice that the site documents
  the development version (maintainer decision of 2026-12-18). The notice is written only
  here: to withdraw it at the release that ships these features, empty both files, which
  removes it from every page at once; the include lines can then be deleted at leisure
  (`grep -rl development-version docs`).

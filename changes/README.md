# Release notes fragments

Every pull request that changes what users can do or get adds one short file here, and its
translation in the directory of each language with release notes (`changes/it/` for Italian).
At release time `towncrier` turns them into `RELEASE_NOTES.md`, `RELEASE_NOTES.it.md` and the
GitHub Release text.

Name: `<issue number>.<type>.md`, for example `55.feature.md`. Types:

| Type | Use for |
| --- | --- |
| `breaking` | Users must change something (inputs, names, behaviour) |
| `numerical` | The same input now gives a different result (always with `Numerical-change:`) |
| `feature` | Something new users can do |
| `improvement` | Something existing works better |
| `fix` | A defect is corrected |

Write for a financial analyst, not a developer: what changed for them and why it matters, in
one to three sentences, in English, without code jargon. The technical detail belongs in the
commit messages, which generate `CHANGELOG.md`.

Good: "Fairmark now works with Google Gemini and with open-weight models running on your own
computer through Ollama, so valuations can stay fully on premises."

Not useful: "Add gemini() adapter and portable schema to tools.py."

Changes with no effect for users (tests, CI, refactoring) need no fragment; label the PR
`no-release-note`.

## Translations

Each fragment has a translation with the same file name in `changes/<lang>/` for every
language declared in `i18n/<lang>.towncrier.toml` (ADR 0011): `changes/55.feature.md` and
`changes/it/55.feature.md`. Write it for the same reader, with the terms of
`i18n/glossary.yaml`; keep commands, field names and links as they are, and link pages of the
documentation site in that language when they exist.

- `python scripts/i18n.py check` fails when an English fragment has no translation or a
  translation has no English fragment (renamed or removed). It pairs by name only: when you
  edit an English fragment, edit its translation in the same pull request.
- An author who cannot write the translation labels the pull request `translation-pending`:
  the Docs workflow then skips the check and the pull request can be merged, but
  `release.py ready` never skips it, so the translation is written before the release.
- Translations are not stamped and carry no hash: a fragment lives only until the next
  release.

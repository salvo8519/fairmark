# 2026-12-09 — feat/263-statements-v3-window

- Issue: #263 Statements v2 contract: dated years, amounts unit, simpler input (closed)
- Pull request: #450, merged as a5a5a44 on 2026-12-09
- Spec: SPEC-0014 R6 to R8, R18 to R37 (PR 4 of 4 of the contract window)

## Done
- T34 to T48 of SPEC-0014, squash-merged as a5a5a44 (#450): 42 methods one version on, envelope
  1 to 2, the single schema generator, `meta.number_format`, the analysis hash on the values
  read (P20), statements input v3, migration page, Italian edition.
- Golden changes authorised by the maintainer on 2026-12-06: the G1 restatement, the
  tv.compare version label, decision P21 (two replaced cases and the reason codes of the
  reclassified block). Equivalent mutants (`end_of_period`, `no_reserve`) approved on
  2026-12-09.
- #454 merged as 865de7f: PR hygiene runs on `pull_request` (GitHub blocks
  `pull_request_target` since 2 December 2026) and serde/serde_json move to the fixed versions
  (RUSTSEC-2026-0649, -0650, -0659). Closes #451 and #453; #452 was closed in its favour.
- Code review and numerical audit of #450: every finding fixed on the branch.

## State at the end of the session
- The SPEC-0014 contract window is complete; every task and acceptance criterion is ticked.
- Open Dependabot pull requests: #434, #445, #446, #448. They could not pass CI before #454;
  each needs a fresh CI run (rebase or a Dependabot recreate).
- Worktrees of this work under /home/claude (wt-263, wt-263-s, wt-263-v) can be removed with
  `git worktree remove`, without force, once the maintainer approves.

## Decisions taken
- P21 (maintainer, 6 December 2026, by the criterion "stable, financial practice, lets an agent
  or an analyst correct itself"): a reclassified year without the current and non-current block
  reports its outputs `missing_input`; the rules on dated entries, the block sign and checks,
  and the eleven shorthand node types are written into the spec.
- `missing_any_of` lists every way to compute a derived total, the total first.
- `contract_window.py window` joins `just check-generated` as a lasting check of the window.
- Changing the order of the years changes `meta.input_hash`, because the result names the input
  positions; kept as is.

## Open questions for the maintainer
- Glossary terms chosen without a verified source: "contrassegno di importo" (amount mark,
  `x-fairmark-unit`) and "finestra di modifiche del contratto" (contract window).

## Next steps
1. Bring the four Dependabot pull requests up to date with main and merge them when green.
2. Run `python scripts/release.py ready 0.1.0` to list what still separates the first release.
3. Idea kept outside the roadmap, at the maintainer's request: index line items to inflation
   (real growth plus an inflation curve per line item). Propose it with `roadmap-update` only
   when the maintainer asks; it must not delay 0.1.0.

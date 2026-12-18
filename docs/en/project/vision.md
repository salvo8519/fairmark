# Vision and positioning

**Fairmark is the valuation engine for private companies, and later real assets, that AI
agents can use and analysts can verify.**

## The problem
LLMs are now part of analysts' daily work: they read financial statements, draft memos and
build models. They are not reliable calculators, and in a valuation a small arithmetic or
convention error changes the answer. Existing open-source tools for agents mostly value listed
companies from a ticker, under US/IFRS assumptions.

## What makes Fairmark different
| Difference | How a user sees it |
| --- | --- |
| Private companies first | Quickstart starts from financial statements or a business plan, not a ticker |
| Auditable | Every result carries `explain`: formula, conventions and every step with its numbers; a report generator that turns several results into one methodology note is planned for M4 ([#77](https://github.com/salvo8519/fairmark/issues/77)) |
| Analyst trust | Results can be re-checked step by step, in `explain` and against golden cases from independent sources |
| Determinism | Input hash and `verify` reproduce any result to the last digit |
| Useful to agents | Function calling, MCP, CLI and skills from one engine |
| Everywhere analysts work | Python, CLI, MCP; an n8n node is planned for M3 ([#62](https://github.com/salvo8519/fairmark/issues/62)) and a browser playground for M6 ([#89](https://github.com/salvo8519/fairmark/issues/89)) |
| European practice | Inputs in the statutory layout of Italian financial statements today; the traditional European valuation methods are planned for M4, the next milestone |
| Real assets | Property valuation methods with the same contract, golden cases and audits are planned for M7 |

## Principles
See the [constitution](https://github.com/salvo8519/fairmark/blob/main/specs/constitution.md).

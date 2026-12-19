---
source: guides/coding-agents.md
source_hash: e86d31410e88
---
# Claude Code, Codex e altri agenti di sviluppo

Gli agenti di sviluppo lavorano al meglio con una CLI e una skill che spiega come usarla.

La riga di comando `fairmark` si installa con Cargo, `cargo install fairmark-cli --locked` con
la versione della release (vedi [Riga di comando](cli.md#installare-la-riga-di-comando)); il
pacchetto Python non la include. Senza Cargo, l'agente può usare il pacchetto Python o il
[server MCP](mcp.md), che eseguono lo stesso motore.

## Installa la skill

Copia `skills/fairmark/` dal repository nella cartella delle skill del tuo agente (per Claude
Code: `.claude/skills/fairmark/` nel progetto, oppure `~/.claude/skills/fairmark/`). Per
Claude Code, il [plugin di Fairmark](claude-skill-and-plugin.md#plugin-per-claude-code)
installa la skill insieme al server MCP.

La skill chiede all'agente di:

1. usare i tool MCP di Fairmark quando sono disponibili, altrimenti il pacchetto Python o la
   riga di comando;
2. scoprire i metodi (ciascuno con il suo stato, `available` o `preview`), per esempio con
   `fairmark methods`, e gli input con `fairmark schema <metodo>`, e dichiarare quando un
   risultato proviene da un metodo in anteprima;
3. scrivere gli input estratti in un file JSON ed eseguire `fairmark run`, oppure chiamare il
   tool o `fm.run`;
4. riportare i valori esattamente come restituiti, citando `explain.steps` e le convenzioni;
5. non calcolare mai da solo le cifre della valutazione.

## Senza la skill

La CLI è autodescrittiva, quindi un agente di solito la capisce da `fairmark --help`. La skill
rende il comportamento coerente e aggiunge le regole per il report.

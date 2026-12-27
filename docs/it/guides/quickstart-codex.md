---
source: guides/quickstart-codex.md
source_hash: 68d0f4da6f44
---
# Guida rapida: Codex

Da una cartella vuota a una prima valutazione con la CLI di Codex e il server MCP di Fairmark.

## Prima di iniziare

- La CLI di Codex, con l'accesso eseguito: `npm install -g @openai/codex`.
- [uv](https://docs.astral.sh/uv/), che fornisce `uvx` ed esegue il server di Fairmark senza
  un'installazione a parte.

## 1. Registra il server

```bash
codex mcp add fairmark -- uvx --from "fairmark[mcp]" fairmark-mcp
codex mcp list
```

L'ultimo comando elenca `fairmark` come `enabled`. Il primo comando scrive questa tabella in
`~/.codex/config.toml`; puoi anche scriverla a mano:

```toml
[mcp_servers.fairmark]
command = "uvx"
args = ["--from", "fairmark[mcp]", "fairmark-mcp"]
```

Il primo avvio scarica Fairmark. Se Codex segnala che il server non è partito in tempo,
aggiungi `startup_timeout_sec = 120` alla tabella.

## 2. Chiedi una valutazione

Avvia `codex`. Il comando `/mcp` elenca i tool MCP, fra cui quelli di Fairmark. Poi scrivi:

```text
Usa Fairmark: qual è il valore attuale netto al 10% di un investimento di 100 oggi
che rende 60 dopo un anno e 60 dopo due anni?
```

## 3. Che cosa vedi

1. Codex chiama il tool di Fairmark `fairmark_tvm_npv`. Può chiederti di autorizzare la
   chiamata.
2. Il tool riceve questi input. Controllali: sono ciò che il modello ha letto nella tua
   richiesta.

    ```json
    {"rate": "0.10", "cash_flows": ["-100", "60", "60"]}
    ```

3. Il motore restituisce un valore attuale netto di `4.132231404958677685950413223`, con il
   valore attuale di ogni flusso (-100, 54.545454545454545454545454545 e
   49.586776859504132231404958678) e la convenzione che il primo flusso, in t = 0, non viene
   attualizzato.
4. Codex scrive la risposta. Le parole cambiano da una conversazione all'altra; le cifre devono
   essere quelle del motore.

## Passi successivi

- [Claude Code, Codex e altri agenti di coding](coding-agents.md): la skill di Fairmark, con
  una cartella da copiare anche per gli agenti senza MCP.
- [Server MCP](mcp.md): meno tool (`--areas`), formato numerico italiano e log.

I risultati sono calcoli, non consulenza: vedi le [avvertenze legali](../disclaimer.md).

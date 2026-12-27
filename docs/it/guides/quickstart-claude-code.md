---
source: guides/quickstart-claude-code.md
source_hash: e5bca3188466
---
# Guida rapida: Claude Code

Da una cartella vuota a una prima valutazione con Claude Code e il server MCP di Fairmark.

## Prima di iniziare

- Claude Code, con l'accesso eseguito: `npm install -g @anthropic-ai/claude-code`.
- [uv](https://docs.astral.sh/uv/), che fornisce `uvx` ed esegue il server di Fairmark senza
  un'installazione a parte.

## 1. Registra il server

```bash
mkdir fairmark-quickstart && cd fairmark-quickstart
claude mcp add fairmark -- uvx --from "fairmark[mcp]" fairmark-mcp
claude mcp list
```

L'ultimo comando avvia il server e chiude la riga di `fairmark` con `Connected`. Il primo
avvio scarica Fairmark, quindi richiede più tempo. La registrazione vale per te, in questa
cartella; aggiungi `--scope user` per usarla in ogni cartella.

## 2. Chiedi una valutazione

Avvia `claude` e scrivi:

```text
Usa Fairmark: qual è il valore attuale netto al 10% di un investimento di 100 oggi
che rende 60 dopo un anno e 60 dopo due anni?
```

## 3. Che cosa vedi

1. Claude chiama il tool `fairmark_tvm_npv`. Claude Code può chiederti di autorizzare la
   chiamata.
2. Il tool riceve questi input. Controllali: sono ciò che Claude ha letto nella tua richiesta.

    ```json
    {"rate": "0.10", "cash_flows": ["-100", "60", "60"]}
    ```

3. Il motore restituisce il valore, ogni passaggio e le convenzioni. In sintesi:

    | Passaggio | Formula | Valore |
    | --- | --- | --- |
    | Valore attuale, t = 0 | `-100 / (1 + 0.1)^0` | -100 |
    | Valore attuale, t = 1 | `60 / (1 + 0.1)^1` | 54.545454545454545454545454545 |
    | Valore attuale, t = 2 | `60 / (1 + 0.1)^2` | 49.586776859504132231404958678 |
    | Valore attuale netto | Somma dei valori attuali | 4.132231404958677685950413223 |

4. Claude scrive la risposta. Le parole cambiano da una conversazione all'altra; le cifre
   devono essere quelle del motore. Il primo flusso è in t = 0 e non viene attualizzato.

Il server chiede al modello di citare i passaggi e di lasciare invariati i valori. Per
controllare una cifra, chiedi a Claude di mostrare i passaggi `explain` del risultato del tool.

## Passi successivi

- Il [plugin per Claude Code](claude-skill-and-plugin.md) installa il server insieme alla skill
  di Fairmark.
- [Server MCP](mcp.md): meno tool (`--areas`), formato numerico italiano e log.

I risultati sono calcoli, non consulenza: vedi le [avvertenze legali](../disclaimer.md).

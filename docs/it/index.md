---
hide:
- navigation
- toc
source: index.md
source_hash: e96f65cade48
---
--8<-- "docs/_includes/development-version.it.md"

<div class="fm-hero" markdown>

![Fairmark](assets/brand/mark.svg){ width="96" }

# Fairmark

<p class="fm-tagline">Fair value, hallmarked.</p>

Il motore di valutazione deterministico per analisti e agenti AI.
Il tuo agente ragiona e scrive il report. Fairmark fa i conti: in modo esatto, con la
tracciabilità completa del calcolo.

[Inizia](getting-started/quickstart.md){ .md-button .md-button--primary }
[Usalo con un agente](getting-started/first-valuation-with-an-agent.md){ .md-button }

</div>

```bash
pip install fairmark
```

```python
import fairmark as fm

r = fm.dcf.fcff(
    [fm.dcf.given([100, 110, 120])],                    # FCFF degli anni da 1 a 3
    cash_flow_terms="nominal", discount_rate_terms="nominal",
    wacc="0.10", timing="end_of_period",
    terminal=fm.dcf.gordon("0.02", first_flow="last_flow_grown"),
    net_financial_position={"gross_debt": 200, "cash": 0},
)
r.equity_value        # Decimal('1221.4876033057851239669421487') — esatto, riproducibile
r.steps               # ogni passaggio con i numeri sostituiti, per la relazione di valutazione
```

`dcf.fcff` è un metodo disponibile: le sue evidenze sono registrate (specifica approvata, casi
di riferimento con fonti indipendenti, verifica numerica e revisione del codice); vedi lo
[stato dei metodi](https://salvo8519.github.io/fairmark/project/releases/#method-status) (in
inglese).

<div class="grid cards fm-features" markdown>

-   __Deterministico__

    ---

    Aritmetica decimale esatta e algoritmi fissi. Stesso input, stesso output, fino all'ultima
    cifra, su ogni piattaforma.

    [Il contratto di determinismo](concepts/determinism.md)

-   __Verificabile__

    ---

    Ogni risultato spiega se stesso: formula, convenzioni e ogni passaggio intermedio, più
    un'impronta per riprodurlo in seguito.

    [La tracciabilità del calcolo](concepts/audit-trail.md)

-   __Nativo per gli agenti__

    ---

    Un solo motore per Python, function calling, MCP, CLI e Agent Skills per Claude Code e
    Codex. Il modello non esegue mai i calcoli.

    [Guide per gli agenti](guides/function-calling.md)

-   __Pensato per le società non quotate__

    ---

    Gli input arrivano dal bilancio d'esercizio e dal business plan, non da un ticker, anche
    nello schema civilistico del bilancio italiano. I metodi di valutazione tradizionali della
    prassi europea sono la prossima milestone della roadmap.

    [Metodi](methods/index.md)

</div>

## Dove si colloca nel tuo flusso di lavoro

```mermaid
flowchart LR
    D[Bilancio d'esercizio<br/>business plan] --> L[L'LLM estrae<br/>gli input]
    L --> F[Fairmark calcola<br/>esatto + explain]
    F --> R[L'LLM scrive il report<br/>citando ogni passaggio]
```

!!! note "Stato: alpha"
    Fairmark offre metodi per date e tassi, valore finanziario del tempo, finanziamenti, costo
    del capitale, valore terminale, DCF, bilancio d'esercizio, indici e analisi:
    --8<-- ".generated/reference/methods-summary.it.md"
    Vedi i [metodi](methods/index.md) e la
    [roadmap](https://salvo8519.github.io/fairmark/project/roadmap/) (in inglese) per il
    percorso verso la 0.1.0.

!!! warning "Uno strumento di calcolo, non una consulenza"
    Fairmark calcola; l'utilizzatore decide. Ogni decisione presa con i suoi risultati, e ogni
    loro uso, appartiene all'utilizzatore, che li verifica prima di farvi affidamento. Fairmark
    non fornisce consulenza in materia di investimenti, finanziaria, contabile, fiscale o
    legale. Leggi le [avvertenze legali](disclaimer.md).

---
source: methods/ratios-debt-service.md
source_hash: 3470e215f2ff
---
# Indici di servizio del debito (`ratios.debt_service`)

Risponde alla domanda "la società è in grado di servire il proprio debito?". Restituisce la
copertura degli oneri finanziari (interest cover) su EBIT e su EBITDA, il rapporto tra
posizione finanziaria netta ed EBITDA, il DSCR (indice di copertura del servizio del debito) di
ogni periodo di un piano di rimborso e l'LLCR (indice di copertura sulla durata del
finanziamento).

Versione del metodo: 6. La versione 6 corregge i rilievi della revisione e dell'audit per la
promozione: ogni indice è un'unica frazione esatta arrotondata una sola volta, come la dà la
divisione di un decimale; la media di due posizioni finanziarie nette, la posizione finanziaria
netta e la somma dei valori attuali dei CFADS sono somme esatte arrotondate una sola volta; un
solo termine,
la data di valutazione, indica la data del valore attuale dei CFADS, della riserva e del debito
residuo; un piano di rimborso vuoto è `FM-E002` con un messaggio che nomina i periodi;
l'avvertimento su una riserva non fornita dice quando l'LLCR non è definito. La versione 5
divide ogni CFADS per il suo fattore di capitalizzazione $(1 + r)^t$, calcolato in modo esatto e
arrotondato una sola volta; un indice oltre l'intervallo dei decimali è `null` con il codice di
motivo `out_of_range`, e un importo oltre l'intervallo indica gli input da modificare. Vedi le
[note di migrazione](../reference/migration.md#metodi-degli-indici-pronti-per-la-promozione).

## Formula

$$
\text{interest cover} = \frac{\text{EBIT}}{\text{oneri finanziari}} \;\text{e}\; \frac{\text{EBITDA}}{\text{oneri finanziari}}
\qquad
\frac{\text{PFN}}{\text{EBITDA}}
$$

$$
\text{DSCR}_t = \frac{\text{CFADS}_t}{\text{servizio del debito}_t}
\qquad
\text{LLCR} = \frac{\sum_{t=1}^{n} \text{CFADS}_t \,/\, (1 + r)^t + \text{riserva}}{\text{debito residuo}}
$$

dove CFADS è il flusso di cassa disponibile per il servizio del debito, $r$ il tasso di
attualizzazione per periodo del piano (il costo del debito per periodo scelto dall'analista), la
riserva il saldo della riserva per il servizio del debito (DSRA) alla data di valutazione,
sommato senza attualizzazione (zero se non fornito), $n$ il numero di periodi fino alla scadenza finale e il
debito residuo è misurato alla data di valutazione. La data di valutazione è l'inizio del primo
periodo del piano: il valore attuale dei CFADS, la riserva e il debito residuo si riferiscono
tutti a essa. L'attualizzazione è quella di
[`tvm.present_value`](tvm-present-value.md), a fine periodo: l'explain mostra ogni divisione, per
esempio `CFADS / (1 + r)^2 = 250 / (1 + 0.06)^2`.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

r = fm.ratios.debt_service(
    balances="closing",
    ebitda_definition="reported EBITDA, no adjustments",
    interest_definition="gross interest expense",
    income_statement={"ebitda": 800, "ebit": 500, "interest": 100},
    closing={"net_financial_position": {"gross_debt": 2200, "cash": 300}},
    debt_schedule={
        "discount_rate": "0.06",
        "debt_outstanding": 1000,
        "periods": [{"cfads": 250, "debt_service": 200}] * 5,
    },
)
assert r.interest_cover_ebit["value"] == Decimal("5")  # 500 / 100
assert r.nfp_to_ebitda["value"] == Decimal("2.375")  # 1900 / 800
assert r.dscr[0]["value"] == Decimal("1.25")  # 250 / 200
# CFADS costante: LLCR = 250 × (1 − 1,06^−5) / 0,06 / 1000
assert abs(r.llcr["value"] - Decimal("1.05309094639142847003375")) < Decimal("1e-20")

# Senza piano di rimborso DSCR e LLCR non sono calcolati; gli altri indici sì.
s = fm.ratios.debt_service(
    balances="closing",
    ebitda_definition="reported EBITDA, no adjustments",
    interest_definition="gross interest expense",
    income_statement={"ebitda": 800, "ebit": 500, "interest": 100},
    closing={"net_financial_position": {"gross_debt": 2200, "cash": 300}},
)
assert s.llcr["value"] is None
llcr = next(e for e in s.not_computed if e["pointer"] == "/value/llcr")
assert llcr["missing_any_of"] == [["/debt_schedule"]]
assert s.interest_cover_ebitda["value"] == Decimal("8")
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `balances` | `closing`, oppure `average` della posizione finanziaria netta di apertura e di chiusura | obbligatorio |
| `ebitda_definition` | Come è stato misurato l'EBITDA, a parole, non vuoto se fornito; riportato nelle convenzioni | facoltativo: senza di esso gli indici sull'EBITDA non sono calcolati |
| `interest_definition` | Come sono stati misurati gli oneri finanziari (lordi, o al netto dei proventi finanziari), a parole, non vuoto se fornito; riportato nelle convenzioni | facoltativo: senza di esso le coperture degli oneri finanziari non sono calcolate |
| `income_statement` | `ebitda`, `ebit`, `interest` del periodo, in unità monetarie | ogni importo facoltativo |
| `closing` | `net_financial_position` con `gross_debt`, `cash` e `other_items` | ogni importo facoltativo |
| `opening` | Lo stesso campo all'inizio del periodo | usato con saldi medi, non usato altrimenti; ogni importo facoltativo |
| `debt_schedule` | `discount_rate`: il costo del debito per periodo scelto dall'analista (frazione decimale); `debt_outstanding` alla data di valutazione (l'inizio del primo periodo); `reserve_balance` facoltativo (riserva per il servizio del debito alla data di valutazione); `periods`: un elenco di `{"cfads", "debt_service"}` fino alla scadenza finale, almeno uno | facoltativo: quando non è fornito, DSCR è vuoto e il valore attuale dei CFADS e l'LLCR non sono calcolati; ogni importo al suo interno facoltativo |

## Output

| Campo | Significato |
| --- | --- |
| `net_financial_position` | PFN usata dagli indici, in unità monetarie |
| `interest_cover_ebit` | EBIT / oneri finanziari, multiplo |
| `interest_cover_ebitda` | EBITDA / oneri finanziari, multiplo |
| `nfp_to_ebitda` | PFN / EBITDA, multiplo |
| `dscr` | CFADS / servizio del debito di ogni periodo, multiplo, nell'ordine del piano; vuoto quando il piano di rimborso non è fornito |
| `pv_cfads` | Valore attuale dei CFADS alla data di valutazione, l'inizio del primo periodo, in unità monetarie; null quando il piano di rimborso non è fornito |
| `llcr` | (Valore attuale dei CFADS + riserva) / debito residuo, multiplo |
| `diagnostics.not_computed` | Nell'envelope, non in `value` (versione 3, SPEC-0012): una voce per ogni output non calcolato o indice non definito, in ordine di pointer, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`; `pointer` è l'output dalla radice dell'envelope (`/value/...`); `missing_input` elenca in `missing_any_of` l'unico insieme di pointer degli input che mancano all'output; `not_defined` indica il motivo per cui un termine fornito rende l'indice non definito; `out_of_range` indica che l'indice supera l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$ (un denominatore troppo piccolo rispetto al suo numeratore), e ne indica numeratore e denominatore in `inputs_to_change_pointers`, un campo presente solo in una voce di questo tipo; vuoto quando ogni output è calcolato e definito |

Gli indici sono oggetti `{"value": ...}`, come in ogni gruppo di indici (versione 3); il motivo per cui un indice non è definito è la sua voce in `diagnostics.not_computed`.

## Input parziale

Ogni importo è facoltativo (versione 2, SPEC-0007 R7). Si fornisce ciò che il bilancio riporta:
ogni output è calcolato quando sono forniti i suoi importi; altrimenti è null ed è elencato in
`diagnostics.not_computed` con i JSON pointer degli input che gli mancano. Un importo mancante non è mai
considerato zero e da solo non è un errore. La soglia minima: almeno un output deve avere tutti
gli input che gli servono (conta anche un indice non definito dai propri input); sotto la soglia
l'input è rifiutato con `FM-E027`, il cui messaggio elenca gli insiemi alternativi di input che
la superano, così non si restituisce mai un risultato fatto solo di null. Con i saldi medi un importo richiede sia
`/closing/<campo>` sia `/opening/<campo>`. Un importo fornito che rende già l'indice non definito
(per esempio un denominatore nullo) prevale: l'indice è allora non definito, con il suo motivo, e
non è elencato.

| Output | Input necessari |
| --- | --- |
| `net_financial_position` | debiti finanziari lordi, disponibilità liquide, l'importo di ogni altra voce fornita |
| `interest_cover_ebit` | EBIT, oneri finanziari, `interest_definition` |
| `interest_cover_ebitda` | EBITDA, `ebitda_definition`, oneri finanziari, `interest_definition` |
| `nfp_to_ebitda` | la posizione finanziaria netta, EBITDA, `ebitda_definition` |
| `dscr` (ogni periodo) | i CFADS e il servizio del debito del periodo |
| `pv_cfads` | `discount_rate` e i CFADS di ogni periodo |
| `llcr` | il valore attuale dei CFADS, `debt_outstanding` |

Senza piano di rimborso `dscr` è vuoto e `pv_cfads` e `llcr` sono elencati con
`/debt_schedule`, `llcr` una sola volta, `missing_input` (SPEC-0012, decisione 14).

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Saldi | di chiusura, media tra apertura e chiusura (posizione finanziaria netta) | obbligatorio |
| Definizione dell'EBITDA | come indicata dall'analista, non vuota | facoltativa; senza di essa gli indici sull'EBITDA non sono calcolati |
| Definizione degli oneri finanziari | come indicata dall'analista (lordi, o al netto dei proventi finanziari), non vuota | facoltativa; senza di essa le coperture degli oneri finanziari non sono calcolate |
| Servizio del debito | come fornito | fissa |
| Attualizzazione dell'LLCR | a fine periodo, a `discount_rate` per periodo, il costo del debito scelto dall'analista | fissa |
| Riserva | sommata senza attualizzazione al numeratore dell'LLCR; quando assente e l'LLCR ha gli altri input, nessuna: riportata in `meta.defaults_applied` (`/debt_schedule/reserve_balance`, `"0"`) con un avvertimento, e non scritta nell'input, così `meta.input_hash` differisce da una riserva fornita come `0` | nessuna (default documentato) |
| Altre voci della posizione finanziaria netta | nessuna quando `other_items` è assente e sono forniti debiti finanziari lordi e disponibilità liquide: riportato in `meta.defaults_applied` con un avvertimento | nessuna (default documentato) |
| Piano di rimborso | facoltativo; quando non è fornito, DSCR è vuoto e il valore attuale dei CFADS e LLCR non sono calcolati (`missing_input` con `/debt_schedule`) | nessuno |
| Non definito | un denominatore positivo per natura nullo o negativo: oneri finanziari (le coperture degli oneri finanziari), EBITDA (PFN / EBITDA), servizio del debito (DSCR), debito residuo (LLCR); una copertura degli oneri finanziari anche quando il suo numeratore (EBIT o EBITDA) è nullo o negativo | fissa |
| Importi nulli | un indice è non definito solo per gli importi della riga precedente; ogni altro importo, in particolare una voce di bilancio che può legittimamente essere nulla (attivo corrente, disponibilità liquide, rimanenze, crediti, debiti, debiti finanziari lordi, capitale proprio come numeratore, D in D / capitale proprio, posizione finanziaria netta), è usato con il suo segno, e un numeratore nullo dà un indice pari a 0 | fissa |
| Avvertimento sulla riserva | `FM-W014` quando si applica il default della riserva; quando il debito residuo è nullo o negativo dice che l'LLCR non è definito, quindi l'ipotesi non cambia alcun numero | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | `balances` mancante; `ebitda_definition` o `interest_definition` vuoto o composto solo da spazi; un campo sconosciuto; un importo che non è un decimale |
| `FM-E002` | È fornito un piano di rimborso senza periodi; il messaggio nomina `/debt_schedule/periods` |
| `FM-E003` | Tasso di attualizzazione pari o inferiore a −100% per periodo; il messaggio indica `/debt_schedule/discount_rate` |
| `FM-E027` | Sotto la soglia minima di input: nessun output ha tutti gli input che gli servono; il messaggio elenca gli insiemi alternativi di input (ne basta uno) |
| `FM-E008` | Un importo oltre l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$, con `reason` `range`: un valore attuale dei CFADS sul suo periodo, con `/debt_schedule/discount_rate` in `pointers`; il valore attuale dei CFADS, la somma esatta dei valori attuali mostrati, su `/debt_schedule/periods`; la posizione finanziaria netta sui suoi debiti finanziari lordi, disponibilità liquide e altre voci, con un messaggio che la nomina. La somma con la riserva non è un output: entra in modo esatto nell'LLCR. Un tasso di attualizzazione la cui base $1 + r$ supera l'intervallo dei decimali, su `/debt_schedule/discount_rate`. Un indice oltre l'intervallo non è un errore: è `null`, elencato in `diagnostics.not_computed` con `out_of_range` |

## Precisione

Ogni valore attuale dei CFADS è il valore correttamente arrotondato di $\text{CFADS}_t / (1 + r)^t$,
al massimo mezza unità della sua ultima cifra dal valore esatto ([precisione dei valori
calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)); il valore attuale dei CFADS
è la somma esatta dei valori attuali mostrati, arrotondata una sola volta (la regola dei totali,
[precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)),
quindi sommare in modo esatto i valori mostrati e arrotondare una sola volta ne dà le cifre. La
posizione finanziaria netta e la sua media sono somme esatte arrotondate una sola volta. Ogni indice
è il valore correttamente arrotondato della sua frazione esatta degli importi esatti: al più mezza
unità dell'ultima cifra, con fino a 28 cifre decimali (meno quando la parte intera lascia meno
spazio nella mantissa a 96 bit del tipo decimale), con i casi di parità alla cifra pari.

## Verificato con

- Casi di riferimento (golden case) in `tests/golden/ratios.debt_service/`, i cui valori attesi
  provengono da `scripts/reference_ratios.py` (decimal di Python a 50 cifre); l'LLCR di un CFADS
  costante è pari alla forma chiusa della rendita $C\,(1 - (1 + r)^{-n}) / r$ divisa per il
  debito residuo. Altri casi
  coprono la riserva, l'assenza del piano di rimborso e ogni segno non significativo. Confermati
  dal riferimento indipendente dell'audit per la promozione del 2026-12-24.
- Casi di riferimento con input parziale (oneri finanziari senza la loro definizione, un periodo
  senza servizio del debito, un piano di rimborso senza tasso di attualizzazione) e un confronto
  casuale con seme fisso su input parziali, rispetto a `scripts/reference_ratios_partial.py`.

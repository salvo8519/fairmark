---
source: methods/ratios-capital-structure.md
source_hash: 9a2ef8ab0fd6
---
# Indici di struttura finanziaria (`ratios.capital_structure`)

Risponde alla domanda "la società è finanziata in modo equilibrato?". Restituisce il rapporto
tra debito e capitale proprio (D/E), il rapporto tra posizione finanziaria netta e capitale
proprio, l'indice di indipendenza finanziaria (equity ratio), il margine primario e il margine
secondario di struttura e i quozienti di struttura primario e secondario (copertura delle
immobilizzazioni). La posizione finanziaria netta è fornita con la sua composizione, e ogni
componente è riportata nella tracciabilità del calcolo.

Versione del metodo: 5. La versione 5 corregge i rilievi della revisione e dell'audit per la
promozione: totale attivo o immobilizzazioni forniti pari a zero o negativi rendono non definiti
l'equity ratio o le coperture delle immobilizzazioni (la versione 4 divideva per un importo
negativo); un indice oltre l'intervallo dei decimali è elencato `out_of_range` e gli altri sono
restituiti; un margine oltre l'intervallo è `FM-E008` nei suoi campi. Vedi le
[note di migrazione](../reference/migration.md#metodi-degli-indici-pronti-per-la-promozione).

## Formula

$$
\text{PFN} = \text{debiti finanziari lordi} - \text{disponibilità liquide} + \sum \text{altre voci}
$$

$$
\text{D/E} = \frac{\text{debiti finanziari lordi}}{\text{capitale proprio}}
\qquad
\text{PFN/E} = \frac{\text{PFN}}{\text{capitale proprio}}
\qquad
\text{equity ratio} = \frac{\text{capitale proprio}}{\text{totale attivo}}
$$

$$
\text{margine primario di struttura} = \text{capitale proprio} - \text{immobilizzazioni}
$$

$$
\text{margine secondario di struttura} = \text{capitale proprio} + \text{passività consolidate} - \text{immobilizzazioni}
$$

$$
\text{quoziente primario} = \frac{\text{capitale proprio}}{\text{immobilizzazioni}}
\qquad
\text{quoziente secondario} = \frac{\text{capitale proprio} + \text{passività consolidate}}{\text{immobilizzazioni}}
$$

Una posizione finanziaria netta positiva indica indebitamento netto. Fairmark somma le voci
fornite e non decide quali voci appartengono alla posizione finanziaria netta.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

r = fm.ratios.capital_structure(
    balances="closing",
    closing={
        "equity": 2000,
        "total_assets": 6000,
        "fixed_assets": 3500,
        "non_current_liabilities": 1800,
        "net_financial_position": {
            "gross_debt": 2200,
            "cash": 300,
            "other_items": [{"name": "lease liabilities", "amount": 150}],
        },
    },
)
assert r.net_financial_position == Decimal("2050")  # 2200 − 300 + 150
assert r.debt_to_equity["value"] == Decimal("1.1")  # 2200 / 2000
assert r.nfp_to_equity["value"] == Decimal("1.025")  # 2050 / 2000
assert r.primary_structure_margin == Decimal("-1500")  # 2000 − 3500
assert r.secondary_structure_margin == Decimal("300")  # 2000 + 1800 − 3500
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `balances` | `closing`, oppure `average` degli stati patrimoniali di apertura e di chiusura | obbligatorio |
| `closing` | `equity`, `total_assets`, `fixed_assets`, `non_current_liabilities`, `net_financial_position`, in unità monetarie | ogni importo facoltativo |
| `opening` | Gli stessi campi all'inizio del periodo | usato con saldi medi, non usato altrimenti; ogni importo facoltativo |

`net_financial_position` contiene `gross_debt`, `cash` e `other_items`, un elenco di
`{"name", "amount"}` sommati con il loro segno (positivo per le voci assimilabili al debito,
negativo per le attività finanziarie). `gross_debt`, `cash` e l'`amount` di ogni voce sono
facoltativi; la posizione finanziaria netta è calcolata solo quando sono tutti forniti.

`other_items` assente, con `gross_debt` e `cash` forniti, è un default documentato: nessuna
altra voce. È elencato in `meta.defaults_applied` (`/closing/net_financial_position/other_items`,
valore `[]`) con l'avvertenza `FM-W013` in `diagnostics.warnings` a quel pointer;
`"other_items": []` indica nessuna voce in modo esplicito, senza voce di default né avvertenza, e con lo stesso
`meta.input_hash`.

## Output

| Campo | Significato |
| --- | --- |
| `net_financial_position` | PFN usata dagli indici, in unità monetarie |
| `debt_to_equity` | Debiti finanziari lordi / capitale proprio, multiplo |
| `nfp_to_equity` | PFN / capitale proprio, multiplo |
| `equity_ratio` | Capitale proprio / totale attivo, frazione decimale |
| `primary_structure_margin` | Capitale proprio − immobilizzazioni, in unità monetarie |
| `secondary_structure_margin` | Capitale proprio + passività consolidate − immobilizzazioni, in unità monetarie |
| `primary_fixed_asset_coverage` | Capitale proprio / immobilizzazioni, multiplo |
| `secondary_fixed_asset_coverage` | (Capitale proprio + passività consolidate) / immobilizzazioni, multiplo |
| `diagnostics.not_computed` | Nell'envelope, non in `value` (versione 3, SPEC-0012): una voce per ogni output non calcolato o indice non definito, in ordine di pointer, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`; `pointer` è l'output dalla radice dell'envelope (`/value/...`); `missing_input` elenca in `missing_any_of` l'unico insieme di pointer degli input che mancano all'output; `not_defined` indica il motivo per cui un termine fornito rende l'indice non definito; `out_of_range` indica in `inputs_to_change_pointers` gli input di un indice oltre l'intervallo dei decimali; vuoto quando ogni output è calcolato e definito |

Gli indici sono oggetti `{"value": ...}`, come in ogni gruppo di indici (versione 3); il motivo per cui un indice non è definito è la sua voce in `diagnostics.not_computed`; la
posizione finanziaria netta e i margini sono importi, null quando non calcolati.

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
| `debt_to_equity` | debiti finanziari lordi, capitale proprio |
| `nfp_to_equity` | la posizione finanziaria netta, capitale proprio |
| `equity_ratio` | capitale proprio, totale attivo |
| `primary_structure_margin`, `primary_fixed_asset_coverage` | capitale proprio, immobilizzazioni |
| `secondary_structure_margin`, `secondary_fixed_asset_coverage` | capitale proprio, passività consolidate, immobilizzazioni |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Saldi | di chiusura, media tra apertura e chiusura (applicata a ogni saldo, PFN inclusa) | obbligatorio |
| Posizione finanziaria netta | debiti finanziari lordi − disponibilità liquide + altre voci, positiva se indebitamento netto | fissa |
| Altre voci | nessuna quando `other_items` è assente: riportato in `meta.defaults_applied`, con un avvertimento | nessuna (default documentato) |
| D/E | solo debiti finanziari lordi: disponibilità liquide e altre voci della posizione finanziaria netta escluse | fissa |
| Non definito | un denominatore positivo per natura nullo o negativo: capitale proprio (D/E, PFN/E), totale attivo (equity ratio), immobilizzazioni (le due coperture); il capitale proprio è usato con il suo segno come numeratore e nei margini | fissa |
| Importi nulli | un indice è non definito solo per gli importi della riga precedente; ogni altro importo, in particolare una voce di bilancio che può legittimamente essere nulla (attivo corrente, disponibilità liquide, rimanenze, crediti, debiti, debiti finanziari lordi, capitale proprio come numeratore, D in D / capitale proprio, posizione finanziaria netta), è usato con il suo segno, e un numeratore nullo dà un indice pari a 0 | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | `balances` mancante o diverso da `closing` e `average`; un campo sconosciuto; un'altra voce senza `name`; un importo che non è un decimale |
| `FM-E027` | Sotto la soglia minima di input: nessun output ha tutti gli input che gli servono; il messaggio elenca gli insiemi alternativi di input (ne basta uno) |
| `FM-E008` | Una posizione finanziaria netta o un margine oltre l'intervallo dei decimali (input molto al di fuori di un intervallo realistico): il messaggio li nomina, `pointer` e `pointers` indicano i loro importi di input (per la posizione finanziaria netta, debiti finanziari lordi, disponibilità liquide e altre voci); un indice oltre l'intervallo non è un errore: è `null` ed elencato `out_of_range` |

## Precisione

La posizione finanziaria netta, i margini e la somma di capitale proprio e passività non correnti
sono somme esatte degli importi esatti, medie comprese, arrotondate una sola volta; ogni indice è
calcolato da questi valori esatti, non dai valori mostrati. Ogni indice è il valore correttamente
arrotondato della sua frazione esatta: al più mezza unità dell'ultima cifra, con fino a 28 cifre
decimali (meno quando la parte intera lascia meno spazio nella mantissa a 96 bit del tipo decimale),
con i casi di parità alla cifra pari.

## Verificato con

- Casi di riferimento (golden case) in `tests/golden/ratios.capital_structure/` (saldi di
  chiusura e saldi medi, capitale proprio negativo), i cui valori attesi provengono da
  `scripts/reference_ratios.py` (decimal di Python a 50 cifre), con la forma chiusa scritta in
  ciascun file; confermati dal riferimento indipendente dell'audit per la promozione del
  2026-12-24.
- Un caso di riferimento con totale attivo e immobilizzazioni negativi (modifica del 2026-12-24),
  ricavato a mano nel file.
- Un caso di riferimento con uno stato patrimoniale parziale e un confronto casuale con seme
  fisso su input parziali, rispetto a `scripts/reference_ratios_partial.py`.

---
source: methods/ratios-working-capital.md
source_hash: a12d16a5578a
---
# Indici del capitale circolante (`ratios.working_capital`)

Risponde alla domanda "quanto capitale assorbe il circolante?". Restituisce i giorni medi di
incasso dei crediti (DSO), i giorni medi di giacenza delle scorte (DIO), i giorni medi di
pagamento dei fornitori (DPO) e il ciclo monetario (cash conversion cycle), su una base giorni
scelta dall'analista.

Versione del metodo: 4. La versione 4 modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

$$
\text{DSO} = \frac{\text{crediti commerciali} \times \text{giorni}}{\text{ricavi}}
\qquad
\text{DIO} = \frac{\text{rimanenze} \times \text{giorni}}{\text{costo del venduto}}
\qquad
\text{DPO} = \frac{\text{debiti commerciali} \times \text{giorni}}{\text{acquisti}}
$$

$$
\text{ciclo monetario} = \text{DSO} + \text{DIO} - \text{DPO}
$$

dove i giorni sono 360 o 365, secondo la scelta in `day_basis`. I denominatori seguono il
curriculum del CFA Institute (crediti sui ricavi, rimanenze sul costo del venduto, debiti sugli
acquisti), che corrisponde anche alla prassi italiana più diffusa.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

r = fm.ratios.working_capital(
    balances="closing",
    day_basis=365,
    income_statement={"revenue": 5000, "cost_of_sales": 3000, "purchases": 2800},
    closing={"trade_receivables": 1200, "inventories": 600, "trade_payables": 700},
)
assert r.days_sales_outstanding["value"] == Decimal("87.6")  # 1200 × 365 / 5000
assert r.days_inventory_outstanding["value"] == Decimal("73")  # 600 × 365 / 3000
assert r.days_payable_outstanding["value"] == Decimal("91.25")  # 700 × 365 / 2800
assert r.cash_conversion_cycle["value"] == Decimal("69.35")
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `balances` | `closing`, oppure `average` degli stati patrimoniali di apertura e di chiusura | obbligatorio |
| `day_basis` | `"360"` o `"365"` | obbligatorio |
| `income_statement` | `revenue`, `cost_of_sales`, `purchases` dell'anno, in unità monetarie | ogni importo facoltativo |
| `closing` | `trade_receivables`, `inventories`, `trade_payables`, in unità monetarie | ogni importo facoltativo |
| `opening` | Gli stessi campi all'inizio del periodo | usato con saldi medi, non usato altrimenti; ogni importo facoltativo |

Gli importi sono usati come forniti: crediti commerciali e ricavi vanno espressi sulla stessa
base IVA, e così debiti commerciali e acquisti.

## Output

| Campo | Significato |
| --- | --- |
| `days_sales_outstanding` | Crediti commerciali × giorni / ricavi, giorni |
| `days_inventory_outstanding` | Rimanenze × giorni / costo del venduto, giorni |
| `days_payable_outstanding` | Debiti commerciali × giorni / acquisti, giorni |
| `cash_conversion_cycle` | DSO + DIO − DPO, giorni; non definito quando uno dei tre non lo è, non calcolato quando uno dei tre non è calcolato |
| `diagnostics.not_computed` | Nell'envelope, non in `value` (versione 3, SPEC-0012): una voce per ogni output non calcolato o indice non definito, in ordine di pointer, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`; `pointer` è l'output dalla radice dell'envelope (`/value/...`); `missing_input` elenca in `missing_any_of` l'unico insieme di pointer degli input che mancano all'output; `not_defined` indica il motivo per cui un termine fornito rende l'indice non definito; vuoto quando ogni output è calcolato e definito |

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
| `days_sales_outstanding` | crediti commerciali, ricavi |
| `days_inventory_outstanding` | rimanenze, costo del venduto |
| `days_payable_outstanding` | debiti commerciali, acquisti |
| `cash_conversion_cycle` | i tre precedenti |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Saldi | di chiusura, media tra apertura e chiusura | obbligatorio |
| Base giorni | 360, 365 | obbligatorio |
| Denominatori di DSO, DIO, DPO | ricavi, costo del venduto, acquisti | fissa |
| IVA | importi usati come forniti | fissa |
| Non definito | denominatore nullo | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | `balances` o `day_basis` mancante; una base giorni diversa da 360 o 365; un campo sconosciuto; un importo che non è un decimale |
| `FM-E027` | Sotto la soglia minima di input: nessun output ha tutti gli input che gli servono; il messaggio elenca gli insiemi alternativi di input (ne basta uno) |
| `FM-E008` | Overflow aritmetico (input molto al di fuori di un intervallo realistico) |

## Precisione

Ogni indice moltiplica per i giorni prima di un'unica divisione, esatta fino alle 28 cifre
significative del tipo decimale.

## Verificato con

- Casi di riferimento (golden case) in `tests/golden/ratios.working_capital/` (saldi di chiusura
  su 365 e su 360 giorni, saldi medi su 360 giorni, acquisti nulli), i cui valori attesi provengono da
  `scripts/reference_ratios.py` (decimal di Python a 50 cifre), con la forma chiusa scritta in
  ciascun file.
- Un caso di riferimento senza acquisti e un confronto casuale con seme fisso su input parziali,
  rispetto a `scripts/reference_ratios_partial.py`.

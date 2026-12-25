---
source: methods/ratios-profitability.md
source_hash: 15613f59103e
---
# Indici di redditività (`ratios.profitability`)

Risponde alla domanda "la società rende abbastanza su ciò che impiega?". Restituisce ROE, ROI,
ROA, ROS, EBITDA margin ed EBIT margin, la rotazione del capitale investito e la scomposizione
del ROE in tre fattori e nella forma con leva finanziaria, ciascuno con la formula e i numeri sostituiti nella tracciabilità del
calcolo (audit trail). Un indice che non si può calcolare è riportato come non definito con il
motivo, e gli altri indici sono comunque calcolati.

Versione del metodo: 5. La versione 5 corregge i rilievi della revisione e dell'audit per la
promozione: un denominatore positivo per natura (ricavi, totale attivo, capitale investito,
capitale proprio, D) fornito pari a zero o negativo rende non definito il suo indice, e così un
numeratore positivo per natura (ricavi nelle rotazioni, totale attivo nell'equity multiplier); il
rapporto D / capitale proprio della forma con leva finanziaria è `debt_basis_to_equity`; i
prodotti delle due scomposizioni sono esatti, quindi il ROE in tre fattori coincide con il ROE;
un indice oltre l'intervallo dei decimali è elencato `out_of_range` e gli altri sono restituiti.
Vedi le [note di migrazione](../reference/migration.md#metodi-degli-indici-pronti-per-la-promozione).

## Formula

$$
\text{ROE} = \frac{\text{utile netto}}{\text{capitale proprio}}
\qquad
\text{ROI} = \frac{\text{EBIT}}{\text{base del rendimento operativo}}
\qquad
\text{ROS} = \frac{\text{EBIT}}{\text{ricavi}}
$$

$$
\text{rotazione del capitale investito} = \frac{\text{ricavi}}{\text{base del rendimento operativo}}
\qquad
\text{ROI} = \text{ROS} \times \text{rotazione del capitale investito}
$$

$$
\text{EBITDA margin} = \frac{\text{EBITDA}}{\text{ricavi}}
\qquad
\text{EBIT margin} = \frac{\text{EBIT}}{\text{ricavi}}
$$

La scomposizione in tre fattori (DuPont):

$$
\text{ROE} = \underbrace{\frac{\text{utile netto}}{\text{ricavi}}}_{\text{margine netto}}
\times \underbrace{\frac{\text{ricavi}}{\text{totale attivo}}}_{\text{rotazione dell'attivo}}
\times \underbrace{\frac{\text{totale attivo}}{\text{capitale proprio}}}_{\text{equity multiplier}}
$$

$$
\text{ROA} = \frac{\text{EBIT}}{\text{totale attivo}}
$$

La forma con leva finanziaria, calcolata quando sono forniti gli input di `leverage`:

$$
\text{ROE} = \left[\text{ROI} + (\text{ROI} - i)\,\frac{D}{E}\right](1 - t)
\qquad
i = \frac{\text{oneri finanziari}}{D}
\qquad
t = \frac{\text{imposte}}{\text{risultato ante imposte}}
$$

dove $D$ sono i debiti finanziari lordi oppure la posizione finanziaria netta, secondo la scelta
in `leverage.debt_basis`, $E$ il capitale proprio e $t$ l'aliquota fiscale effettiva.
$(\text{ROI} - i) \times D/E$ è l'effetto leva; $D/E$ è restituito come `debt_basis_to_equity`,
distinto da `debt_to_equity` di [`ratios.capital_structure`](ratios-capital-structure.md), che è
sempre sui debiti lordi. La forma coincide esattamente con il ROE quando valgono insieme tre
condizioni: la base del rendimento operativo è pari a $E + D$ (una base di capitale investito
formata da capitale proprio e D), il risultato ante imposte è pari a EBIT − oneri finanziari, e
l'utile netto è pari al risultato ante imposte − imposte, con ogni saldo sulla stessa
convenzione (chiusura, oppure media tra apertura e chiusura, che è lineare). Allora
$\text{ROI} + (\text{ROI} - i)\,D/E = (\text{EBIT} - \text{oneri finanziari})/E$ e il fattore
$(1 - t)$ lo trasforma in utile netto / $E$. Altrimenti la differenza mostra l'effetto delle voci
fuori da queste identità (proventi non operativi, componenti straordinarie, una base di capitale
diversa da $E + D$).

La base del rendimento operativo è il capitale investito operativo oppure il totale attivo,
secondo la scelta in `operating_return_base`. Gli importi di stato patrimoniale sono i saldi di
chiusura, oppure la media tra i saldi di apertura e di chiusura, secondo la scelta in
`balances`.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

r = fm.ratios.profitability(
    balances="closing",
    operating_return_base="invested_capital",
    ebitda_definition="reported EBITDA, no adjustments",
    income_statement={"revenue": 5000, "ebitda": 800, "ebit": 500, "net_income": 260},
    closing={"equity": 2000, "total_assets": 6000, "invested_capital": 4000},
)
assert r.roe["value"] == Decimal("0.13")  # 260 / 2000
assert r.roi["value"] == Decimal("0.125")  # 500 / 4000
assert r.capital_turnover["value"] == Decimal("1.25")  # 5000 / 4000

# Capitale proprio negativo: il ROE non è definito, gli altri indici sono calcolati.
n = fm.ratios.profitability(
    balances="closing",
    operating_return_base="total_assets",
    ebitda_definition="reported EBITDA, no adjustments",
    income_statement={"revenue": 5000, "ebitda": 800, "ebit": 500, "net_income": 260},
    closing={"equity": -100, "total_assets": 6000},
)
assert n.roe["value"] is None
reasons = {e["pointer"]: e["reason"] for e in n.not_computed}
print(reasons["/value/roe"])  # equity is negative (-100)

# Forma con leva finanziaria, D sulla posizione finanziaria netta: coincide con il ROE quando
# il capitale investito è pari a E + D.
lev = fm.ratios.profitability(
    balances="closing",
    operating_return_base="invested_capital",
    ebitda_definition="reported EBITDA, no adjustments",
    income_statement={"revenue": 5000, "ebitda": 800, "ebit": 500, "net_income": 260},
    closing={"equity": 2000, "total_assets": 6000, "invested_capital": 4000, "debt": 2000},
    leverage={
        "debt_basis": "net_financial_position",
        "financial_charges": 100,
        "taxes": 140,
        "pre_tax_income": 400,
    },
)
assert lev.roe_leverage["cost_of_debt"]["value"] == Decimal("0.05")  # 100 / 2000
assert lev.roe_leverage["leverage_effect"]["value"] == Decimal("0.075")  # (0,125 − 0,05) × 1
assert lev.roe_leverage["roe"]["value"] == Decimal("0.13")  # 0,2 × (1 − 0,35)
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `balances` | `closing`, oppure `average` degli stati patrimoniali di apertura e di chiusura | obbligatorio |
| `operating_return_base` | `invested_capital` o `total_assets`: il capitale del ROI e della rotazione | obbligatorio |
| `ebitda_definition` | Come è stato misurato l'EBITDA, a parole, non vuoto se fornito; riportato nelle convenzioni | facoltativo: senza di esso l'EBITDA margin non è calcolato |
| `income_statement` | `revenue`, `ebitda`, `ebit`, `net_income` del periodo, in unità monetarie | ogni importo facoltativo |
| `closing` | `equity`, `total_assets`; con base capitale investito, `invested_capital`; con `leverage`, `debt` (D sulla base scelta); in unità monetarie | ogni importo facoltativo |
| `opening` | Gli stessi campi all'inizio del periodo | usato con saldi medi, non usato altrimenti; ogni importo facoltativo |
| `leverage` | `debt_basis` (`gross_financial_debt` o `net_financial_position`, senza default, obbligatorio nel blocco), `financial_charges`, `taxes`, `pre_tax_income` del periodo, in unità monetarie | facoltativo: senza di esso gli output della forma con leva finanziaria non sono calcolati (elencati con `/leverage`); ogni importo facoltativo |

## Output

Ogni indice è un oggetto `{"value": ...}` (versione 3): `value` è null quando l'indice
non è definito, e la sua voce in `diagnostics.not_computed` (`reason_code` `not_defined`) ne indica il motivo.

| Campo | Significato |
| --- | --- |
| `roe` | Utile netto / capitale proprio, frazione decimale |
| `roi` | EBIT / base del rendimento operativo, frazione decimale |
| `roa` | EBIT / totale attivo, frazione decimale |
| `ros` | EBIT / ricavi, frazione decimale |
| `ebitda_margin` | EBITDA / ricavi, frazione decimale |
| `ebit_margin` | EBIT / ricavi, frazione decimale |
| `capital_turnover` | Ricavi / base del rendimento operativo, volte nel periodo |
| `roe_three_factor` | `net_margin`, `asset_turnover`, `equity_multiplier` e il loro prodotto `roe`, calcolato dai fattori esatti e arrotondato una sola volta, quindi uguale a `roe` ogni volta che entrambi sono calcolati |
| `roe_leverage` | `roi`, `cost_of_debt` (i), `debt_basis_to_equity` (D / capitale proprio, D secondo `leverage.debt_basis`), `leverage_effect` (effetto leva), `pre_tax_roe`, `tax_rate` (t) e `roe`, ogni prodotto calcolato dalle parti esatte e arrotondato una sola volta |
| `diagnostics.not_computed` | Nell'envelope, non in `value` (versione 3, SPEC-0012): una voce per ogni output non calcolato o indice non definito, in ordine di pointer, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`; `pointer` è l'output dalla radice dell'envelope (`/value/...`); `missing_input` elenca in `missing_any_of` l'unico insieme di pointer degli input che mancano all'output; `not_defined` indica il motivo per cui un termine fornito rende l'indice non definito; `out_of_range` indica in `inputs_to_change_pointers` gli input di un indice oltre l'intervallo dei decimali; vuoto quando ogni output è calcolato e definito |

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
| `roe` | utile netto, capitale proprio |
| `roi`, `capital_turnover` | EBIT (ROI) o ricavi (rotazione), e la base del rendimento operativo |
| `roa` | EBIT, totale attivo |
| `ros`, `ebit_margin` | EBIT, ricavi |
| `ebitda_margin` | EBITDA, `ebitda_definition`, ricavi |
| `roe_three_factor` | net margin: utile netto, ricavi; asset turnover: ricavi, totale attivo; equity multiplier: totale attivo, capitale proprio; `roe`: i tre fattori |
| `roe_leverage` | il blocco `leverage` (ogni output elencato una sola volta, `missing_input` con `/leverage`, quando manca); i: oneri finanziari, D; D/E: D, capitale proprio; t: imposte, risultato ante imposte; effetto leva e ROE ante imposte: ROI, i, D/E; `roe`: ROE ante imposte, t |

```python
r = fm.ratios.profitability(
    balances="closing",
    operating_return_base="total_assets",
    income_statement={"net_income": 260},
    closing={"equity": 2000},
)
assert r.roe["value"] == Decimal("0.13")  # 260 / 2000
assert r.roa["value"] is None
roa = next(e for e in r.not_computed if e["pointer"] == "/value/roa")
assert roa["missing_any_of"] == [["/closing/total_assets", "/income_statement/ebit"]]
```

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Saldi | di chiusura, media tra apertura e chiusura | obbligatorio |
| Base del rendimento operativo | capitale investito, totale attivo; un capitale investito fornito con base totale attivo è segnalato come non usato | obbligatorio |
| Definizione dell'EBITDA | come indicata dall'analista, non vuota | facoltativa; senza di essa l'EBITDA margin non è calcolato |
| ROS | EBIT / ricavi, pari all'EBIT margin | fissa |
| ROA | EBIT / totale attivo | fissa |
| Forma con leva finanziaria | D secondo `debt_basis`; i = oneri finanziari / D; t = imposte / risultato ante imposte (aliquota effettiva); ROI sulla base del rendimento operativo; `debt` fornito senza `leverage` è segnalato come non usato | `debt_basis` obbligatorio quando `leverage` è fornito |
| ROE in tre fattori | sul totale attivo (rotazione dell'attivo ed equity multiplier), qualunque sia la base del rendimento operativo | fissa |
| Saldi | applicati a ogni importo di stato patrimoniale, al numeratore o al denominatore, D compreso | fissa |
| Non definito | un denominatore nullo; un denominatore positivo per natura fornito negativo: ricavi (ROS, EBITDA margin ed EBIT margin, margine netto), totale attivo (ROA, rotazione dell'attivo e, su base totale attivo, ROI e rotazione del capitale investito), capitale investito (ROI e rotazione del capitale investito), capitale proprio (ROE, equity multiplier, D / capitale proprio) e D (il costo del debito i: una posizione di cassa netta non dà alcun i); un numeratore positivo per natura nullo o negativo: ricavi (rotazione del capitale investito e rotazione dell'attivo) e totale attivo (equity multiplier); un indice costruito su un indice non definito. Ogni altro numeratore (utile netto, EBIT, EBITDA, D in D / capitale proprio) è usato con il suo segno; il risultato ante imposte, denominatore di t, può essere una perdita ed è usato con il suo segno, e lo zero rende t non definito. Senza `leverage` la forma con leva finanziaria non è calcolata | fissa |
| Importi nulli | un indice è non definito solo per gli importi della riga precedente; ogni altro importo, in particolare una voce di bilancio che può legittimamente essere nulla (attivo corrente, disponibilità liquide, rimanenze, crediti commerciali, debiti commerciali, debiti finanziari lordi, capitale proprio come numeratore, D, posizione finanziaria netta), è usato con il suo segno, e un numeratore nullo dà un indice pari a 0 | fissa |
| Aritmetica | ogni indice è un'unica frazione esatta arrotondata una sola volta; il ROE in tre fattori e i prodotti della forma con leva finanziaria sono calcolati dai valori esatti delle loro parti e arrotondati una sola volta | fissa |

Il ROS è l'EBIT sui ricavi, quindi coincide con l'EBIT margin; sono restituiti entrambi perché
la catena ROI = ROS × rotazione del capitale investito si legga direttamente.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | `balances` o `operating_return_base` mancante; `debt_basis` mancante in un blocco `leverage`; `ebitda_definition` vuoto o composto solo da spazi; un campo sconosciuto; un importo che non è un decimale |
| `FM-E027` | Sotto la soglia minima di input: nessun output ha tutti gli input che gli servono; il messaggio elenca gli insiemi alternativi di input (ne basta uno) |

## Precisione

Un valore oltre l'intervallo dei decimali qui non è mai un errore: ogni indice è un'unica frazione
esatta e la media di due saldi rientra sempre nell'intervallo, quindi un indice oltre l'intervallo
è `null` ed elencato `out_of_range` con i suoi input. Ogni indice è il valore correttamente arrotondato della sua frazione esatta: al più mezza unità
dell'ultima cifra, con fino a 28 cifre decimali (meno quando la parte intera lascia meno spazio
nella mantissa a 96 bit del tipo decimale), con i casi di parità alla cifra pari. La media di
due saldi è calcolata in modo esatto e ogni indice da quel valore esatto, non dalla media
mostrata, che è arrotondata una sola volta; un passaggio scrive un operando il cui valore non è
esatto come la sua espressione con gli importi sostituiti, così che ricalcolarlo dia il valore
mostrato. Il ROE in tre fattori e i prodotti della forma con leva finanziaria sono calcolati dai
fattori esatti e arrotondati una sola volta, quindi il ROE in tre fattori coincide con il ROE
diretto cifra per cifra; un fattore oltre l'intervallo dei decimali entra con il suo valore
esatto, e solo un prodotto il cui valore supera l'intervallo è `null`.

## Verificato con

- Casi di riferimento (golden case) in `tests/golden/ratios.profitability/` (saldi di chiusura e
  saldi medi su entrambe le basi del rendimento operativo, capitale proprio negativo, capitale
  investito negativo, ricavi nulli, forma con leva finanziaria su entrambe le basi di D e con
  risultato ante imposte nullo), i cui valori attesi provengono da
  `scripts/reference_ratios.py` (decimal di Python a 50 cifre), con la forma chiusa scritta in
  ciascun file; confermati dal riferimento indipendente dell'audit per la promozione del
  2026-12-24.
- Casi di riferimento della modifica del 2026-12-24, ricavati a mano in ciascun file: totale
  attivo negativo, una posizione di cassa netta nella forma con leva finanziaria, il ROE esatto in
  tre fattori (tolleranza 0) e un indice oltre l'intervallo dei decimali.
- Casi di riferimento con input parziale (solo ROE, EBITDA senza la sua definizione, capitale
  investito, D o stato patrimoniale di apertura non forniti) e un confronto casuale con seme
  fisso su input parziali, rispetto a `scripts/reference_ratios_partial.py`.

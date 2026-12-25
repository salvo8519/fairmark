---
source: methods/ratios-liquidity.md
source_hash: fbadd682d857
---
# Indici di liquidità (`ratios.liquidity`)

Risponde alla domanda "la società è in grado di pagare nel breve termine?". Restituisce
l'indice di disponibilità (current ratio), l'indice di liquidità primaria (quick ratio, acid
test), il cash ratio (disponibilità liquide su passività correnti), il capitale circolante netto
e il margine di tesoreria.

Versione del metodo: 5. La versione 5 corregge i rilievi della revisione e dell'audit per la
promozione: passività correnti fornite pari a zero o negative rendono non definiti i tre indici
(la versione 4 divideva per un importo negativo); un indice oltre l'intervallo dei decimali è
elencato `out_of_range` e gli altri sono restituiti; la media di due saldi è calcolata in
modo esatto, e ogni indice da quel valore esatto, arrotondato una sola volta; un passaggio
scrive una media non esatta come la sua espressione. Vedi le
[note di migrazione](../reference/migration.md#metodi-degli-indici-pronti-per-la-promozione).

## Formula

$$
\text{current ratio} = \frac{\text{attivo corrente}}{\text{passività correnti}}
\qquad
\text{quick ratio} = \frac{\text{attivo corrente} - \text{rimanenze}}{\text{passività correnti}}
\qquad
\text{cash ratio} = \frac{\text{disponibilità liquide}}{\text{passività correnti}}
$$

$$
\text{capitale circolante netto} = \text{attivo corrente} - \text{passività correnti}
$$

$$
\text{margine di tesoreria} = \text{attivo corrente} - \text{rimanenze} - \text{passività correnti}
$$

## Esempio

```python
from decimal import Decimal

import fairmark as fm

r = fm.ratios.liquidity(
    balances="closing",
    closing={
        "current_assets": 2500,
        "inventories": 900,
        "cash": 200,
        "current_liabilities": 2000,
    },
)
assert r.current_ratio["value"] == Decimal("1.25")  # 2500 / 2000
assert r.quick_ratio["value"] == Decimal("0.8")  # (2500 − 900) / 2000
assert r.treasury_margin == Decimal("-400")  # 2500 − 900 − 2000
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `balances` | `closing`, oppure `average` degli stati patrimoniali di apertura e di chiusura | obbligatorio |
| `closing` | `current_assets` (rimanenze e disponibilità liquide incluse), `inventories`, `cash`, `current_liabilities`, in unità monetarie | ogni importo facoltativo |
| `opening` | Gli stessi campi all'inizio del periodo | usato con saldi medi, non usato altrimenti; ogni importo facoltativo |

## Output

| Campo | Significato |
| --- | --- |
| `current_ratio` | Attivo corrente / passività correnti, multiplo |
| `quick_ratio` | (Attivo corrente − rimanenze) / passività correnti, multiplo |
| `cash_ratio` | Disponibilità liquide / passività correnti, multiplo |
| `net_working_capital` | Attivo corrente − passività correnti, in unità monetarie |
| `treasury_margin` | Attivo corrente − rimanenze − passività correnti, in unità monetarie |
| `diagnostics.not_computed` | Nell'envelope, non in `value` (versione 3, SPEC-0012): una voce per ogni output non calcolato o indice non definito, in ordine di pointer, `{"pointer", "reason_code", "reason", "missing_any_of", "permitted"}`; `pointer` è l'output dalla radice dell'envelope (`/value/...`); `missing_input` elenca in `missing_any_of` l'unico insieme di pointer degli input che mancano all'output; `not_defined` indica il motivo per cui un termine fornito rende l'indice non definito; `out_of_range` indica in `inputs_to_change_pointers` gli input di un indice oltre l'intervallo dei decimali; vuoto quando ogni output è calcolato e definito |

Gli indici sono oggetti `{"value": ...}`, come in ogni gruppo di indici (versione 3); il motivo per cui un indice non è definito è la sua voce in `diagnostics.not_computed`; i
margini sono importi, null quando non calcolati.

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
| `current_ratio`, `net_working_capital` | attivo corrente, passività correnti |
| `quick_ratio`, `treasury_margin` | attivo corrente, rimanenze, passività correnti |
| `cash_ratio` | disponibilità liquide, passività correnti |

```python
r = fm.ratios.liquidity(
    balances="closing",
    closing={"current_assets": 2500, "cash": 200, "current_liabilities": 2000},
)
assert r.current_ratio["value"] == Decimal("1.25")
assert r.quick_ratio["value"] is None  # rimanenze non fornite
assert r.not_computed[0] == {
    "pointer": "/value/quick_ratio",
    "reason_code": "missing_input",
    "reason": "an input it needs is not given; a missing input is never taken as zero",
    "missing_any_of": [["/closing/inventories"]],
    "permitted": [],
}
```

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Saldi | di chiusura, media tra apertura e chiusura | obbligatorio |
| Non definito | passività correnti, positive per natura, nulle o negative (i tre indici); i margini sono importi e sono calcolati con il loro segno | fissa |
| Importi nulli | un indice è non definito solo per gli importi della riga precedente; ogni altro importo, in particolare una voce di bilancio che può legittimamente essere nulla (attivo corrente, disponibilità liquide, rimanenze, crediti commerciali, debiti commerciali, debiti finanziari lordi, capitale proprio come numeratore, D, posizione finanziaria netta), è usato con il suo segno, e un numeratore nullo dà un indice pari a 0 | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | `balances` mancante o diverso da `closing` e `average`; un campo sconosciuto; un importo che non è un decimale |
| `FM-E027` | Sotto la soglia minima di input: nessun output ha tutti gli input che gli servono; il messaggio elenca gli insiemi alternativi di input (ne basta uno) |
| `FM-E008` | Un margine oltre l'intervallo dei decimali (input molto al di fuori di un intervallo realistico): il messaggio lo nomina, `pointer` e `pointers` indicano i suoi importi di input; un indice oltre l'intervallo non è un errore: è `null` ed elencato `out_of_range` |

## Precisione

I margini e le attività prontamente liquidabili (quick assets) sono somme esatte degli importi
esatti, medie comprese, arrotondate una sola volta; ogni indice è calcolato da questi valori
esatti, non dai valori mostrati. Ogni indice è il valore correttamente arrotondato della sua frazione esatta: al più mezza unità
dell'ultima cifra, con fino a 28 cifre decimali (meno quando la parte intera lascia meno spazio
nella mantissa a 96 bit del tipo decimale), con i casi di parità alla cifra pari.

## Verificato con

- Casi di riferimento (golden case) in `tests/golden/ratios.liquidity/` (saldi di chiusura e
  saldi medi, passività correnti nulle), i cui valori attesi provengono da `scripts/reference_ratios.py`
  (decimal di Python a 50 cifre), con la forma chiusa scritta in ciascun file; confermati dal riferimento indipendente dell'audit per la promozione del
  2026-12-24.
- Un caso di riferimento con passività correnti negative (modifica del 2026-12-24), ricavato a
  mano nel file.
- Casi di riferimento con input parziale (rimanenze non fornite, un importo di apertura non
  fornito) e un confronto casuale con seme fisso su input parziali, rispetto a
  `scripts/reference_ratios_partial.py`.

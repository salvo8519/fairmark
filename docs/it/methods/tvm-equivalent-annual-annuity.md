---
source: methods/tvm-equivalent-annual-annuity.md
source_hash: e2dec6217b6d
---
# Rendita annua equivalente (`tvm.equivalent_annual_annuity`)

Restituisce la rendita annua equivalente (EAA) di una serie: il pagamento costante alla fine
di ogni periodo, per la durata della serie, il cui valore attuale è pari al suo VAN. Confronta
progetti di durata diversa con un numero per periodo, con lo stesso ordinamento che si ottiene
ripetendo ogni progetto finché le durate coincidono (la catena di rinnovi). "Annua" indica il
periodo dei flussi: un anno quando i periodi sono anni.

Versione del metodo: 1. Il metodo è in anteprima (stato `preview`).

## Formula

Per i flussi $CF_0, \ldots, CF_n$, il primo a $t = 0$, e un tasso $r$ per periodo, la durata $n$
è il numero di flussi successivi a $t = 0$, compresi gli zeri finali:

$$
VAN = \sum_{t=0}^{n} \frac{CF_t}{(1 + r)^t}
\qquad
AF = \frac{1 - (1 + r)^{-n}}{r} \;(AF = n \text{ se } r = 0)
\qquad
EAA = \frac{VAN}{AF}
$$

Il VAN è quello di [`tvm.npv`](tvm-npv.md), la somma esatta dei valori attuali mostrati
arrotondata una sola volta (la regola dei totali), e il fattore di rendita è il `factor`
posticipato di
[`tvm.annuity`](tvm-annuity.md). `explain` mostra ogni valore attuale, il VAN con i suoi
termini, il fattore e il quoziente con i loro numeri; con $r = 0$ il passo è $VAN / n$.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

r = fm.tvm.equivalent_annual_annuity("0.10", [-1000, 300, 400, 500, 200])
assert r.life_periods == 4
assert abs(r.equivalent_annual_annuity - Decimal("36.45765998707175177763413058")) < Decimal("1e-20")

# Una durata di 3 contro una durata di 5 allo stesso tasso: la EAA più alta è la prima.
short = fm.tvm.equivalent_annual_annuity("0.10", [-1000, 500, 500, 500])
long = fm.tvm.equivalent_annual_annuity("0.10", [-1500, 450, 450, 450, 450, 450])
assert short.equivalent_annual_annuity > long.equivalent_annual_annuity
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `rate` | Tasso di attualizzazione per periodo, frazione decimale, maggiore di −1 | obbligatorio |
| `cash_flows` | Flussi dei periodi da 0 a n, da 2 a 10.001; il primo a $t = 0$ | obbligatorio |

## Output

| Campo | Significato |
| --- | --- |
| `equivalent_annual_annuity` | $VAN / AF$, in unità di valuta per periodo |
| `npv` | Valore attuale netto, il `npv` di `tvm.npv`, cifra per cifra |
| `annuity_factor` | $AF$, il `factor` posticipato di `tvm.annuity` per un pagamento di 1 su $n$ periodi |
| `life_periods` | $n$, il numero di flussi successivi a $t = 0$ |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Valore | Default |
| --- | --- | --- |
| Origine dei tempi | `cash_flows[0]` a $t = 0$, non attualizzato | fissa |
| Rendita | posticipata: pagamenti alla fine di ogni periodo | fissa |
| Periodo | "annua" indica il periodo dei flussi | fissa |
| Durata | il numero di flussi successivi a $t = 0$, compresi gli zeri finali | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Meno di due flussi, o più di 10.001 (una durata oltre i 10.000 periodi del fattore di rendita), `reason` `length`; un campo mancante o sconosciuto |
| `FM-E002` | `cash_flows` è vuoto |
| `FM-E003` | `rate` è −100% o meno |
| `FM-E008` | Un valore oltre l'intervallo dei decimali, circa $7,9 \times 10^{28}$, che il messaggio nomina: un valore attuale di un flusso (su `/cash_flows/k`) o il VAN (su `/cash_flows`), con `/rate` in `pointers`; il fattore di rendita (su `/rate`, con `/cash_flows`); la rendita annua equivalente (su `/cash_flows`, con `/rate`) |

## Precisione

Il VAN è quello di `tvm.npv` e il fattore di rendita è il valore arrotondato correttamente
della sua espressione, quello di `tvm.annuity`; la rendita è una divisione dei due valori
mostrati, arrotondata una sola volta
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
I casi golden sono verificati a $10^{-20}$.

## Verificato con

- Il riferimento a 50 cifre `scripts/reference_capital_budgeting.py` (Python `decimal`, scritto
  dalla SPEC-0016 e versionato con il motore), che somma
  il fattore di rendita termine per termine e costruisce la catena di rinnovi dei due progetti
  su 15 periodi.
- Il riferimento indipendente dell'audit numerico del 2026-12-24, che conferma ogni caso golden
  del metodo.
- `-numpy_financial.pmt(0.1, 4, npv)` entro $10^{-9}$.
- Il VAN concatenato con `tvm.npv` e il fattore con `tvm.annuity`, cifra per cifra.

## Fonti

Le formule della SPEC-0016, il riferimento a 50 cifre della spec e il riferimento indipendente dell'audit numerico. L'elenco completo, con edizioni, sezioni e stato, è nella [SPEC-0016](https://github.com/salvo8519/fairmark/blob/main/specs/0016-capital-budgeting-indicators/spec.md#sources); la fonte di ogni caso golden è in [`tests/golden/tvm.equivalent_annual_annuity/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/tvm.equivalent_annual_annuity).

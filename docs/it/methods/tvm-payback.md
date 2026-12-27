---
source: methods/tvm-payback.md
source_hash: 2d465a239e13
---
# Periodo di recupero e periodo di recupero attualizzato (`tvm.payback`)

Restituisce il periodo di recupero (payback period) di un investimento: il numero di periodi,
da $t = 0$, necessario perché il flusso di cassa cumulato recuperi l'investimento. Con un tasso
restituisce anche il periodo di recupero attualizzato (discounted payback), la stessa regola
applicata ai valori attuali. Il modo in cui si conta il periodo del recupero è una scelta che
l'analista dichiara sempre. Una serie che non recupera l'investimento entro l'orizzonte è un
risultato, non un errore, e non si legge mai come zero né come l'orizzonte.

Versione del metodo: 1. Il metodo è in anteprima (stato `preview`).

## Formula

Per i flussi $CF_0, \ldots, CF_n$, il primo a $t = 0$, il flusso cumulato è
$C_k = \sum_{t \le k} CF_t$. Sia $k$ il primo periodo, dopo il primo valore cumulato negativo,
in cui $C_k \ge 0$. Il periodo di recupero è

$$
\text{payback} =
\begin{cases}
(k - 1) + \dfrac{-C_{k-1}}{CF_k} & \text{lineare} \\[1ex]
k & \text{a periodi interi}
\end{cases}
$$

Un valore cumulato esattamente pari a zero in $k$ dà $k$ con entrambe le opzioni. Con un tasso
$r$ per periodo, il periodo di recupero attualizzato applica la stessa regola a
$PV_t = CF_t / (1 + r)^t$ e alle loro somme cumulate. Ogni valore cumulato mostrato è il valore
cumulato esatto arrotondato una sola volta, mai la somma dei valori arrotondati, e il recupero, e
un valore cumulato che torna negativo, sono decisi sugli stessi valori esatti: valori attuali di
esattamente 1/3 ciascuno che sommano esattamente l'investimento lo recuperano nel loro periodo e
mostrano un valore cumulato pari a 0, come dice la definizione, anche se la somma dei loro valori
arrotondati è inferiore di $10^{-28}$. Un valore cumulato sotto la precisione dei decimali è
mostrato come 0, con il passo segnalato, e il suo segno è dichiarato dove decide. Il periodo lineare è calcolato dagli stessi valori esatti e arrotondato
una sola volta. `explain` mostra ogni valore cumulato come
somma, ogni valore attuale come divisione e l'interpolazione con i suoi numeri.

## Esempio

Un investimento di 1.000 seguito da 300, 400, 500 e 200. Il flusso cumulato è −1.000, −700,
−300, 200 e 400: viene recuperato nel periodo 3, dopo 300 dei 500 di quel periodo.

```python
from decimal import Decimal

import fairmark as fm

flows = [-1000, 300, 400, 500, 200]

r = fm.tvm.payback(flows, interpolation="linear")
assert r.payback_period == Decimal("2.6")
assert r.recovered is True
assert r.cumulative_negative_again is False

assert fm.tvm.payback(flows, interpolation="whole_period").payback_period == 3

d = fm.tvm.payback(flows, interpolation="linear", rate="0.10")
assert d.discounted_payback_period == Decimal("3.154")

never = fm.tvm.payback([-1000, 300, 300], interpolation="linear")
assert never.payback_period is None and never.recovered is False
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `cash_flows` | Flussi dei periodi da 0 a n, da 1 a 10.001, il primo a $t = 0$; il primo flusso diverso da zero è l'investimento, un importo negativo | obbligatorio |
| `interpolation` | `linear` (il flusso del periodo del recupero distribuito in modo uniforme nel periodo) o `whole_period` (il recupero contato alla fine del periodo) | obbligatorio, senza default |
| `rate` | Tasso di attualizzazione per periodo, frazione decimale, maggiore di −1, per il periodo di recupero attualizzato | nessuno: gli output attualizzati non sono calcolati |

## Output

| Campo | Significato |
| --- | --- |
| `cumulative_cash_flows` | $C_k$ di ogni periodo, la somma esatta arrotondata una sola volta |
| `payback_period` | Periodo di recupero, in periodi da $t = 0$; `null` se non recuperato (`not_defined`) o se un periodo lineare è sotto la precisione dei decimali (`out_of_range`) |
| `recovered` | Vero se il flusso cumulato, dopo essere sceso sotto zero la prima volta, torna almeno a zero entro l'orizzonte (falso per `[0, -100]`) |
| `cumulative_negative_again` | Vero se il flusso cumulato torna sotto zero dopo il recupero; `null` se non recuperato |
| `cumulative_negative_again_period` | Il primo di questi periodi; `null` se non ce n'è |
| `present_values`, `cumulative_present_values` | Con `rate`: ogni $PV_t$, come lo restituisce [`tvm.npv`](tvm-npv.md), e ogni valore cumulato, la somma esatta dei valori attuali esatti arrotondata una sola volta |
| `discounted_payback_period`, `discounted_recovered` | Con `rate`: la regola del recupero sui valori attuali |
| `discounted_cumulative_negative_again`, `discounted_cumulative_negative_again_period` | Con `rate`: come sopra, sui valori attuali cumulati |

Ogni output `null` perché non calcolato è elencato in `diagnostics.not_computed`: `not_defined`
per un recupero non raggiunto (la ragione indica il valore cumulato all'ultimo periodo),
`not_applicable` per i campi che seguono un recupero quando non c'è, e `missing_input` con
`[["/rate"]]` per gli output attualizzati senza un tasso, e `out_of_range` per un periodo
lineare recuperato ma sotto la precisione dei decimali ($10^{-28}$), con i due flussi che lo
determinano (e `/rate`) in `inputs_to_change_pointers`: mai uno zero silenzioso.

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Valore | Default |
| --- | --- | --- |
| Origine dei tempi | `cash_flows[0]` a $t = 0$, non attualizzato | fissa |
| Periodo del recupero | `linear` o `whole_period` | nessuno: obbligatorio |
| Periodo di recupero | il primo periodo, dopo il primo valore cumulato negativo, in cui il valore cumulato è almeno zero; un valore cumulato che torna negativo è riportato, non usato | fissa |
| Recupero non raggiunto | `null`, `recovered` falso, la ragione in `diagnostics.not_computed`; la riga indica `cumulative_negative_again` e il suo periodo come `null`, perché nessun periodo segue un recupero | fissa |
| Recuperato, mai più negativo | `cumulative_negative_again` falso e il suo periodo `null`, dichiarati in una riga | fissa |
| Valori cumulati | la somma esatta arrotondata una sola volta; può differire nell'ultima cifra dalla somma scritta nel suo passo | fissa |
| Periodo di recupero attualizzato | la stessa regola sui valori attuali, ogni flusso alla fine del suo periodo | con `rate` |
| Recupero | deciso sul valore cumulato esatto, non sulla somma dei valori arrotondati mostrati | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Più di 10.001 flussi (`reason` `length`); `interpolation` mancante (`expected` elenca `linear` e `whole_period`) o sconosciuto; il primo flusso diverso da zero è positivo (`reason` `sign`, su quel flusso); un campo mancante o sconosciuto |
| `FM-E002` | `cash_flows` è vuoto |
| `FM-E003` | `rate` è −100% o meno |
| `FM-E006` | `cash_flows` non contiene importi negativi: non c'è nulla da recuperare |
| `FM-E008` | Un valore cumulato o un valore attuale oltre l'intervallo dei decimali, circa $7,9 \times 10^{28}$, sul flusso del suo periodo (con `/rate` in `pointers` per un valore attuale), il messaggio che nomina il valore |

## Precisione

Ogni valore attuale è il valore arrotondato correttamente di $CF_t / (1 + r)^t$, quello di
[`tvm.npv`](tvm-npv.md), e ogni valore cumulato il valore arrotondato correttamente del valore
cumulato esatto, il cui segno decide il recupero. Ogni valore cumulato è tenuto prima a 256 bit
con un limite d'errore dimostrato; è calcolato in modo esatto, come numero razionale, solo dove
quel limite non decide il suo arrotondamento o il suo segno (un pareggio esatto, un valore vicino
a un punto di metà), quindi la memoria è lineare nell'orizzonte. Il periodo di
recupero lineare è $(k - 1) + (-C_{k-1}) / V_k$ calcolato in modo esatto da essi e arrotondato
una sola volta ([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
I casi golden sono verificati a $10^{-20}$.

## Verificato con

- Il riferimento a 50 cifre `scripts/reference_capital_budgeting.py` (Python `decimal`, scritto
  dalla SPEC-0016 e versionato con il motore), e l'aritmetica scritta per esteso in ogni caso
  golden di `tests/golden/tvm.payback/`.
- Il riferimento indipendente dell'audit numerico del 2026-12-24, che conferma ogni caso golden
  del metodo.
- I valori attuali concatenati con `tvm.npv`, cifra per cifra.

## Fonti

Le formule della SPEC-0016, il riferimento a 50 cifre della spec, il riferimento indipendente dell'audit numerico e l'aritmetica scritta in ogni caso golden. L'elenco completo, con edizioni, sezioni e stato, è nella [SPEC-0016](https://github.com/salvo8519/fairmark/blob/main/specs/0016-capital-budgeting-indicators/spec.md#sources); la fonte di ogni caso golden è in [`tests/golden/tvm.payback/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/tvm.payback).

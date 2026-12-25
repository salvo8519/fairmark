---
source: methods/tvm-profitability-index.md
source_hash: c6d7675925e9
---
# Indice di redditività (`tvm.profitability_index`)

Restituisce l'indice di redditività (profitability index) di un investimento: il valore attuale
dei flussi successivi a $t = 0$ diviso per l'investimento iniziale a $t = 0$. Un indice
superiore a 1 significa che ogni unità investita rende più di un'unità di valore attuale;
consente di ordinare progetti di dimensioni diverse. Accanto all'indice è restituito il VAN
della stessa serie, lo stesso numero di [`tvm.npv`](tvm-npv.md).

Versione del metodo: 1. Il metodo è in anteprima (stato `preview`).

## Formula

Per i flussi $CF_0, \ldots, CF_n$, il primo a $t = 0$, e un tasso $r$ per periodo:

$$
PV_{1..n} = \sum_{t=1}^{n} \frac{CF_t}{(1 + r)^t}
\qquad
I_0 = -CF_0
\qquad
PI = \frac{PV_{1..n}}{I_0}
$$

e $VAN = \sum_{t=0}^{n} CF_t / (1 + r)^t$. I flussi successivi, di qualsiasi segno, entrano in
$PV_{1..n}$ con il loro segno. `explain` mostra ogni valore attuale come divisione, ogni somma
(il VAN e $PV_{1..n}$) con i suoi termini, l'investimento e il quoziente con i loro numeri.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

r = fm.tvm.profitability_index("0.10", [-1000, 300, 400, 500, 200])
print(r.pv_future_flows)  # 1115.565876647769961068233044
assert r.initial_investment == 1000
assert abs(r.profitability_index - Decimal("1.1155658766477699610682330442")) < Decimal("1e-25")
assert r.npv == fm.tvm.npv("0.10", [-1000, 300, 400, 500, 200]).npv
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `rate` | Tasso di attualizzazione per periodo, frazione decimale, maggiore di −1 | obbligatorio |
| `cash_flows` | Flussi dei periodi da 0 a n, almeno due; il primo, a $t = 0$, è l'investimento iniziale, un importo negativo | obbligatorio |

## Output

| Campo | Significato |
| --- | --- |
| `profitability_index` | $PV_{1..n} / I_0$, un multiplo |
| `pv_future_flows` | $PV_{1..n}$, in unità di valuta |
| `initial_investment` | $I_0 = -CF_0$, un importo positivo |
| `npv` | Valore attuale netto, il `npv` di [`tvm.npv`](tvm-npv.md), cifra per cifra |
| `present_values` | Ogni $CF_t / (1 + r)^t$, come li restituisce `tvm.npv` |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Valore | Default |
| --- | --- | --- |
| Origine dei tempi | `cash_flows[0]` a $t = 0$, non attualizzato | fissa |
| Indice | valore attuale dei flussi successivi a $t = 0$ sull'investimento iniziale; le uscite successive nel numeratore con il loro segno | fissa |
| VAN | la somma decimale di tutti i valori attuali mostrati nell'ordine dei flussi, come li somma `tvm.npv`, ogni addizione esatta salvo che la sua somma richieda più di 28 cifre significative e allora arrotondata al più di un'unità sull'ultima cifra di quella somma; $PV_{1..n}$ è la somma esatta arrotondata una sola volta. Quindi $\lvert VAN - (PV_{1..n} - I_0) \rvert$ è al più mezza unità sull'ultima cifra di ogni valore attuale mostrato dopo $t = 0$, più un'unità sull'ultima cifra di ogni somma parziale del VAN, più mezza unità sull'ultima cifra di $PV_{1..n}$: meno di $2n + 1$ unità sull'ultima cifra del più grande di quei valori. Con un investimento molto più grande dei valori attuali che lo seguono, sono molte unità sull'ultima cifra di $PV_{1..n}$ | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | `cash_flows[0]` è zero o positivo (`reason` `sign`, su `/cash_flows/0`); meno di due flussi (`reason` `length`); un campo mancante o sconosciuto |
| `FM-E002` | `cash_flows` è vuoto |
| `FM-E003` | `rate` è −100% o meno |
| `FM-E008` | Un valore oltre l'intervallo dei decimali, circa $7,9 \times 10^{28}$, con `/rate` in `pointers`; il messaggio lo nomina: un valore attuale di un flusso (su `/cash_flows/k`), il VAN, il valore attuale dei flussi futuri o l'indice di redditività (su `/cash_flows`) |

## Precisione

Ogni valore attuale è il valore arrotondato correttamente di $CF_t / (1 + r)^t$, quello di
`tvm.npv`; $PV_{1..n}$ è la somma esatta arrotondata una sola volta, il valore arrotondato
correttamente (i termini sommati a 256 bit con un limite d'errore dimostrato, la somma esatta
dove il limite non decide), il VAN la somma decimale di `tvm.npv`, entro il limite della
convenzione del VAN qui sopra, e l'indice è una divisione arrotondata una sola volta ([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
I casi golden sono verificati a $10^{-20}$.

## Verificato con

- Il riferimento a 50 cifre `scripts/reference_capital_budgeting.py` (Python `decimal`, scritto
  dalla SPEC-0016 e versionato con il motore).
- Il riferimento indipendente dell'audit numerico del 2026-12-24, che conferma ogni caso golden
  del metodo.
- `numpy_financial.npv(0.1, [0, 300, 400, 500, 200]) / 1000` entro $10^{-9}$.
- Il VAN e ogni valore attuale concatenati con `tvm.npv`, cifra per cifra.

## Fonti

Le formule della SPEC-0016, il riferimento a 50 cifre della spec e il riferimento indipendente dell'audit numerico. L'elenco completo, con edizioni, sezioni e stato, è nella [SPEC-0016](https://github.com/salvo8519/fairmark/blob/main/specs/0016-capital-budgeting-indicators/spec.md#sources); la fonte di ogni caso golden è in [`tests/golden/tvm.profitability_index/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/tvm.profitability_index).

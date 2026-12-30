---
source: methods/tvm-future-value.md
source_hash: 1b0486b70a6e
---
# Valore futuro (`tvm.future_value`)

Restituisce il valore alla fine di $n$ periodi di un importo attuale e di una serie costante di
pagamenti periodici, a un tasso per periodo, con i pagamenti alla fine di ciascun periodo
(rendita posticipata) o all'inizio (rendita anticipata). Si usa per piani di accumulo, fondi di
ammortamento o il saldo di un deposito con prelievi regolari.

Versione del metodo: 3. La versione 3 calcola il valore futuro come un'unica espressione degli
input, in modo esatto, arrotondata una sola volta: un risultato che rientra nell'intervallo dei
decimali è restituito anche quando una potenza o un prodotto intermedio non vi rientra, un valore
che è un decimale finito risulta esatto, e i risultati possono variare nelle ultime cifre, verso
il valore esatto, in particolare con tassi negativi. Un risultato oltre l'intervallo dei decimali
indica gli input da modificare. La versione 2 modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

$$
FV = PV\,(1 + r)^{n} + A\,\frac{(1 + r)^{n} - 1}{r}\,\times
\begin{cases}
1 & \text{posticipata} \\
(1 + r) & \text{anticipata}
\end{cases}
\qquad
FV = PV + n\,A \text{ quando } r = 0
$$

dove $PV$ è l'importo attuale e $A$ il pagamento costante di ogni periodo.
Il motore valuta l'intera espressione in modo esatto, con la capitalizzazione di
[`tvm.annuity`](tvm-annuity.md), quindi i due metodi condividono un'unica implementazione.
L'explain la mostra come un unico passaggio con i numeri sostituiti, un termine per ogni importo
fornito, per esempio `1000 × (1 + 0.05)^3 + 50 × [(1 + 0.05)^3 − 1] / 0.05 × (1 + 0.05)`.

**Convenzione sui segni.** Gli importi dello stesso segno si accumulano nella stessa direzione;
un importo negativo è un prelievo. È diversa dalla convenzione sui segni dei flussi dei fogli
di calcolo, dove un versamento è negativo e il valore futuro risulta positivo.

Il tasso è per periodo, come in [`tvm.annuity`](tvm-annuity.md). Per un tasso annuo, convertilo
prima con [`rates.convert`](rates-convert.md) e dividilo per il numero di periodi all'anno.

## Esempio

Gli esempi svolti di ECMA-376, con i segni di questa convenzione:

```python
from decimal import Decimal

import fairmark as fm

savings = fm.tvm.future_value("0.01", 12, payment=1000, timing="ordinary")
assert round(savings.future_value, 2) == Decimal("12682.50")

plan = fm.tvm.future_value("0.005", 10, present_value=500, payment=200, timing="due")
assert round(plan.future_value, 2) == Decimal("2581.40")

# 10.000 versati, 24 prelievi di 500 allo 0,4% per periodo: il deposito va in negativo.
overdrawn = fm.tvm.future_value("0.004", 24, present_value=10000, payment=-500, timing="ordinary")
assert overdrawn.future_value < 0
print(overdrawn.conventions[1])  # sign convention: amounts of the same sign accumulate ...
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `present_value` | Importo a $t = 0$, in unità di valuta | `0` (almeno uno dei due importi) |
| `payment` | Pagamento costante di ogni periodo, in unità di valuta | `0` (almeno uno dei due importi) |
| `rate` | Tasso per periodo, frazione decimale, maggiore di −1 | obbligatorio |
| `periods` | Numero di periodi, da 1 a 10000 | obbligatorio |
| `timing` | `ordinary` (fine di ciascun periodo) o `due` (inizio di ciascun periodo) | obbligatorio |

## Output

| Campo | Significato |
| --- | --- |
| `future_value` | Valore a $t = n$ dell'importo attuale e dei pagamenti |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Momento di pagamento | posticipato, anticipato | nessuno: va scelto |
| Segno | lo stesso segno si accumula, un importo negativo è un prelievo | fissa |
| Importo attuale, pagamento | qualsiasi importo | 0 ciascuno, elencato in `meta.defaults_applied`; non entrambi omessi |
| Tasso zero | limite $PV + n\,A$, mostrato come passaggio separato | applicato quando $r = 0$ |
| Data del valore futuro | $t = n$ per entrambi i momenti di pagamento | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | `present_value` e `payment` entrambi omessi, `periods` pari a 0 o superiore a 10000, oppure un campo mancante o sconosciuto |
| `FM-E003` | Il tasso è pari o inferiore a −100% |
| `FM-E008` | Il valore futuro supera l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$: su `/periods`, con `reason` `range`, gli altri input forniti (`/rate`, `/present_value`, `/payment`) in `pointers`, il limite in `expected` e un `fix` che li indica; oppure un tasso così grande che $1 + r$ supera l'intervallo dei decimali, su `/rate` |

## Precisione

Il valore futuro è il valore correttamente arrotondato della sua espressione, al massimo mezza
unità dell'ultima cifra dal valore esatto
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
Lo limita solo la dimensione del risultato: un pagamento di $10^{-6}$ all'1% su 6.600 periodi
restituisce circa $3{,}3 \times 10^{24}$, e un valore attuale di 1 al 93% su 100 periodi circa
$3{,}6 \times 10^{28}$. Rispetto a un riferimento indipendente a 50 cifre su 300 output con seme
fisso, con tassi negativi da −0,95 a −0,0001, l'errore relativo massimo è
$5{,}99 \times 10^{-29}$ del valore, l'ordine di grandezza di mezza unità dell'ultima cifra. I
casi di riferimento sono verificati a $10^{-20}$.

## Verificato con

- Casi di riferimento in `tests/golden/tvm.future_value/`: gli esempi svolti di ECMA-376 della
  funzione del valore futuro e un riferimento indipendente a 50 cifre
  (`scripts/reference_loans.py`).
- La funzione del valore futuro di `numpy_financial` su input casuali, per entrambi i momenti di
  pagamento, con i segni invertiti.

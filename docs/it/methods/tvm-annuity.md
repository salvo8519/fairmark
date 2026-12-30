---
source: methods/tvm-annuity.md
source_hash: 4401cebde693
---
# Rendita (`tvm.annuity`)

Restituisce il valore attuale, il valore futuro e il fattore di rendita di una serie di $n$
pagamenti periodici, costanti o crescenti a un tasso costante, corrisposti alla fine di ciascun
periodo (rendita posticipata) o all'inizio (rendita anticipata). Si usa per canoni di leasing,
piani di rateizzazione, royalty costanti o qualsiasi serie di pagamenti con un numero fisso di
periodi.

Versione del metodo: 3. La versione 3 calcola il fattore, il valore attuale e il valore futuro
ciascuno come un'unica espressione degli input, in modo esatto, arrotondata una sola volta: la
somma diretta usata in prossimità di $r = g$ è eliminata, e i risultati possono variare nelle
ultime cifre, verso il valore esatto, in particolare con tassi negativi e con un tasso vicino
alla crescita. `future_value` può essere `null`: quando supera l'intervallo dei decimali il
valore attuale e il fattore sono comunque restituiti (vedi [Orizzonti lunghi](#orizzonti-lunghi));
un client che legge `future_value` deve accettare `null`. La versione 2 modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

Il pagamento del periodo $k$ è $P (1 + g)^{k - 1}$. Per una rendita posticipata (pagamenti in
$t = 1, \ldots, n$):

$$
PV_{\text{ordinary}} =
\begin{cases}
P \, \dfrac{1 - \left(\dfrac{1 + g}{1 + r}\right)^{n}}{r - g} & r \ne g \\[2ex]
P \, \dfrac{n}{1 + r} & r = g
\end{cases}
$$

Una rendita anticipata (pagamenti in $t = 0, \ldots, n - 1$) vale un periodo in più:

$$
PV_{\text{due}} = PV_{\text{ordinary}} \,(1 + r)
\qquad
FV = PV \,(1 + r)^{n}
$$

Il fattore è il valore attuale di un primo pagamento pari a 1. Con $g = 0$ la formula della
rendita posticipata è la consueta $P \left[1 - (1 + r)^{-n}\right] / r$. Il valore futuro è
calcolato come valore in $t = n$ dei pagamenti, $P \left[(1 + r)^n - (1 + g)^n\right] / (r - g)$
per una rendita posticipata ($P \, n (1 + r)^{n - 1}$ quando $r = g$; moltiplicato per $1 + r$ per
una rendita anticipata), che è pari a $PV (1 + r)^n$.

Ciascuno dei tre output è calcolato in modo esatto dagli input e arrotondato una sola volta,
quindi la formula chiusa non perde cifre quando $r$ è vicino a $g$: a ogni distanza diversa da
zero si applica la formula chiusa, e per $r = g$ la forma limite.

## Esempio

Un pagamento di 1000 per 10 periodi al 5%, posticipato e anticipato, e una rendita crescente di
20 pagamenti a partire da 1000, con crescita del 3%, attualizzata all'8%:

```python
from decimal import Decimal

import fairmark as fm

ordinary = fm.tvm.annuity(1000, "0.05", 10, timing="ordinary")
due = fm.tvm.annuity(1000, "0.05", 10, timing="due")
growing = fm.tvm.annuity(1000, "0.08", 20, timing="ordinary", growth="0.03")

assert abs(ordinary.present_value - Decimal("7721.73492918481251282906")) < Decimal("1e-15")
assert abs(due.present_value - Decimal("8107.82167564405313847052")) < Decimal("1e-15")
assert abs(growing.present_value - Decimal("12250.04144458699209117333")) < Decimal("1e-15")
print(ordinary.conventions[0])
# default: `/growth` not given, set to "0": level payments: the payment does not grow unless
# a growth is given

# Caso limite tasso = crescita: n P / (1 + r).
limit = fm.tvm.annuity(1000, "0.06", 15, timing="ordinary", growth="0.06")
assert round(limit.present_value, 20) == Decimal("14150.94339622641509433962")
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `payment` | Primo pagamento | obbligatorio |
| `rate` | Tasso di attualizzazione per periodo, frazione decimale | obbligatorio |
| `periods` | Numero di pagamenti, da 1 a 10000 | obbligatorio |
| `growth` | Crescita del pagamento per periodo, frazione decimale, superiore a −1 | `0` (rendita costante) |
| `timing` | `ordinary` (fine di ciascun periodo, rendita posticipata) oppure `due` (inizio di ciascun periodo, rendita anticipata) | obbligatorio |

## Output

| Campo | Significato |
| --- | --- |
| `present_value` | Valore attuale in $t = 0$ |
| `future_value` | Valore in $t = n$ degli stessi pagamenti, pari al valore attuale $\times (1 + r)^n$; `null` quando supera l'intervallo dei decimali (vedi [Orizzonti lunghi](#orizzonti-lunghi)) |
| `factor` | Valore attuale di un primo pagamento pari a 1 |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Collocazione temporale | posticipata, anticipata | nessuno: deve essere scelta |
| Crescita | qualsiasi tasso superiore a −100% | 0, elencato in `meta.defaults_applied` |
| Tasso uguale alla crescita | limite $n / (1 + r)$, mostrato come passaggio separato | applicato quando $r = g$ |
| Data del valore futuro | $t = n$ per entrambe le collocazioni | fissa |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | `periods` è 0 o superiore a 10000, `growth` è pari o inferiore a −100%, oppure un campo è mancante o sconosciuto |
| `FM-E003` | Il tasso è pari o inferiore a −100% |
| `FM-E008` | Il valore attuale o il fattore supera l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$: su `/periods`, con `reason` `range`, gli altri input forniti che ne determinano la grandezza (`/rate`, `/growth`, `/payment`) in `pointers`, il limite in `expected` e un `fix` che li indica; oppure un tasso così grande che $1 + r$ supera l'intervallo dei decimali, su `/rate`. Un valore futuro oltre l'intervallo non è un errore (vedi [Orizzonti lunghi](#orizzonti-lunghi)) |

## Precisione

Il fattore, il valore attuale e il valore futuro sono ciascuno il valore correttamente
arrotondato della propria espressione, al massimo mezza unità dell'ultima cifra dal valore
esatto, qualunque siano l'orizzonte, il segno del tasso e la distanza tra $r$ e $g$
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)). Una
potenza o un prodotto intermedio non limita mai il risultato: conta solo la dimensione
dell'output. Rispetto a un riferimento indipendente a 50 cifre su campioni con seme fisso,
l'errore relativo massimo è $6{,}14 \times 10^{-29}$ del valore su 327 output con tassi negativi
da −0,9 a −0,0001, e $5{,}81 \times 10^{-29}$ su 780 output con il tasso distante da $10^{-9}$ a
$10^{-3}$ dalla crescita: l'ordine di grandezza di mezza unità dell'ultima cifra di un decimale.
I casi di riferimento sono verificati entro $10^{-19}$.

Il fattore di rendita (il valore attuale di un flusso pari a 1 per periodo, in crescita al
tasso $g$) è condiviso con [`tv.limited_horizon`](tv-limited-horizon.md), che lo moltiplica
per il flusso senza calcolare il montante: il suo intervallo di periodi non è quindi limitato
dal montante in $t = n$.

### Orizzonti lunghi

Su orizzonti lunghi il valore futuro può superare l'intervallo dei decimali (circa
$7{,}9 \times 10^{28}$) mentre il valore attuale e il fattore vi rientrano: una rata di 100 al 5%
per periodo, per esempio, ha un valore futuro oltre l'intervallo sopra i 1.208 periodi con
rendita posticipata. Il metodo restituisce allora il valore attuale e il fattore, e segnala il
valore futuro come non calcolato:

- `future_value` è `null`, mai 0;
- `diagnostics.not_computed` contiene una voce su `/value/future_value` con il codice di motivo
  `out_of_range`, una motivazione che indica il limite, `missing_any_of` e `permitted` vuoti, e
  `inputs_to_change_pointers` `["/periods", "/rate", "/payment"]`, oppure
  `["/periods", "/rate", "/growth", "/payment"]` quando `growth` è fornito (anche una crescita
  più bassa riporta il valore nell'intervallo; una crescita lasciata al valore predefinito non è
  indicata);
- `explain.conventions` aggiunge la riga "future value at t = n not computed: it exceeds the
  decimal range (about 7.9 × 10^28); fewer periods, a lower rate or a smaller payment bring it
  into the range".

```python
import fairmark as fm

long = fm.tvm.annuity(100, "0.05", 1300, timing="ordinary")
print(long.present_value)  # 1999.9999999999999999999999994
print(long.future_value)  # None
print(long.not_computed[0]["inputs_to_change_pointers"])  # ['/periods', '/rate', '/payment']
```

Un agente legge la voce, riporta il valore attuale e il fattore, spiega che il valore futuro
supera ciò che un decimale può contenere e indica gli input da modificare. Quando è il valore
attuale o il fattore stesso a superare l'intervallo, la chiamata è rifiutata con `FM-E008` su
`/periods` (vedi [Errori](#errori)).

Quando $((1 + g)/(1 + r))^n$ scende sotto la precisione dei decimali, il suo passaggio mostra 0,
il suo limite, e lo dichiara; il fattore e il valore attuale sono comunque calcolati dalla
potenza esatta.

## Verificato con

- Casi di riferimento (golden case) in `tests/golden/tvm.annuity/`, da un calcolo
  indipendente a 50 cifre (`scripts/reference_time.py`).
- Le rendite costanti concordano con le funzioni `PV` e `FV` dei fogli di calcolo (Excel,
  LibreOffice) e con `numpy_financial.pv` e `numpy_financial.fv`, posticipate e anticipate.

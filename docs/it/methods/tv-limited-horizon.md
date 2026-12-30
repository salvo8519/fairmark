---
source: methods/tv-limited-horizon.md
source_hash: a0e13cdb0e2e
---
# Valore terminale con orizzonte finito (`tv.limited_horizon`)

Restituisce il valore terminale all'orizzonte N di un flusso che dura un numero dato n di
ulteriori periodi, seguito da un valore residuo in N + n. La prassi italiana usa questa forma
quando il vantaggio competitivo, una concessione o una licenza hanno una durata limitata: al
posto di una rendita perpetua, il flusso è valutato per n periodi espliciti. Il flusso è
costante, oppure cresce a un tasso dato; il valore residuo è zero se non fornito. Il valore
degli n flussi è il flusso moltiplicato per il fattore di rendita di
[`tvm.annuity`](tvm-annuity.md); si riutilizza solo il fattore, quindi non si calcola alcun
valore in N + n.

Versione del metodo: 3. La versione 3 calcola il valore dei flussi, il fattore di rendita, il
fattore di sconto e il valore residuo in N ciascuno come un'unica espressione degli input, in
modo esatto, arrotondata una sola volta; il valore residuo è diviso per il suo fattore di
capitalizzazione $(1 + r)^n$. La somma diretta usata in prossimità di $r = g$ è eliminata, la
potenza all'interno del fattore di rendita e il passaggio "Discount factor from N + n to N"
mostrano ora lo stesso valore, e i risultati possono variare nelle ultime cifre, verso il valore
esatto. Un valore oltre l'intervallo dei decimali indica gli input da modificare. La versione 2
modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

Con il primo flusso $CF_{N+1}$ alla fine del periodo N + 1:

$$
TV_N = CF_{N+1}\,\frac{1 - \left(\dfrac{1 + g}{1 + r}\right)^{n}}{r - g}
+ \frac{RV_{N+n}}{(1 + r)^{n}}
$$

e $CF_{N+1}\,n / (1 + r)$ per il primo termine quando $g = r$. Al crescere di n il primo
termine tende alla rendita perpetua $CF_{N+1} / (r - g)$ quando $g < r$.

## Esempio

```python
from decimal import Decimal

import fairmark as fm

# Una licenza: flusso 100 per altri 10 periodi all'8%, nulla dopo
r = fm.tv.limited_horizon(100, "0.08", 10)
assert round(r.terminal_value, 10) == Decimal("671.0081398941")

# Flusso crescente, con un valore residuo di 500 in N + 5
g = fm.tv.limited_horizon(100, "0.10", 5, growth="0.02", residual_value=500)
assert round(g.residual_value_discounted, 10) == Decimal("310.4606615296")
print(g.conventions[3])  # residual value at N + 5: 500 (given)

# L'orizzonte più lungo, 10.000 periodi, coincide con la rendita perpetua 100 / 0,10
long = fm.tv.limited_horizon(100, "0.10", 10000)
assert long.terminal_value == Decimal("1000")
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `flow` | Primo flusso dopo l'orizzonte, alla fine del periodo N + 1, in unità monetarie | obbligatorio |
| `rate` | Tasso di attualizzazione della fase terminale, frazione decimale per periodo, maggiore di −1 | obbligatorio |
| `periods` | Numero di ulteriori periodi n, da 1 a 10.000 | obbligatorio |
| `growth` | Crescita del flusso per periodo, frazione decimale, maggiore di −1 | `0` (flusso costante) |
| `residual_value` | Valore residuo alla fine del periodo N + n, in unità monetarie | `0` |
| `growth_cap` | Limite alla crescita, frazione decimale per periodo | nessuno, riportato come assente |

## Output

| Campo | Significato |
| --- | --- |
| `terminal_value` | Valore terminale in N, non attualizzato |
| `flows_value` | Valore in N dei flussi da N + 1 a N + n |
| `annuity_factor` | Valore in N di un primo flusso pari a 1 |
| `discount_factor` | $(1 + r)^{-n}$ |
| `residual_value_discounted` | Valore residuo riportato in N |
| `growth_cap` | La crescita (0 se non fornita) confrontata con il limite; `null` senza limite |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Profilo del flusso | costante, oppure crescente a `growth` | costante |
| Numero di periodi | input esplicito | nessuno: va fornito |
| Tempistica | fine dei periodi da N + 1 a N + n; valore residuo in N + n | fissa |
| Valore residuo | fornito, oppure 0 | 0, elencato in `meta.defaults_applied` |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | La crescita è pari o inferiore a −100%, oppure un campo manca o è sconosciuto |
| `FM-E003` | Il tasso è pari o inferiore a −100%; il messaggio indica `/rate` |
| `FM-E018` | `periods` è fuori dall'intervallo da 1 a 10.000 (lo stesso codice per entrambi gli estremi) |
| `FM-E008` | Un valore oltre l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$: su `/periods`, con `reason` `range`, il limite in `expected` e un `fix` che indica i campi; `pointers` indica gli input forniti che determinano il valore rifiutato (`/rate`, `/growth`, `/flow` per il valore dei flussi e il fattore di rendita; `/rate` per il fattore di sconto; `/rate`, `/residual_value` per il valore residuo in N; tutti per il valore terminale). Un tasso così grande che $1 + r$ supera l'intervallo dei decimali è segnalato su `/rate` |

## Precisione

Il valore dei flussi è il flusso moltiplicato per il fattore di rendita esatto di
[`tvm.annuity`](tvm-annuity.md), arrotondato una sola volta; il fattore di rendita, il fattore di
sconto $(1 + r)^{-n}$ e il valore residuo in N, $RV / (1 + r)^n$, sono ciascuno il valore
correttamente arrotondato della propria espressione, al massimo mezza unità dell'ultima cifra dal
valore esatto, a ogni distanza tra $r$ e $g$
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)). Il
valore terminale è la somma dei due valori mostrati. Rispetto a una somma termine per termine a 50
cifre su 1.080 output con seme fisso, con tassi negativi e con $\lvert r - g \rvert$ da $10^{-9}$
in su, la differenza relativa massima è $1{,}0 \times 10^{-28}$; i casi di riferimento coincidono
a $10^{-22}$, compreso un flusso di $10^9$ su 600 periodi.

È accettato ogni n da 1 a 10.000: non si calcola alcun valore in N + n, quindi gli orizzonti
lunghi restano entro l'intervallo del tipo decimale. Quando $((1 + g)/(1 + r))^n$ scende sotto
la precisione del tipo decimale, il suo passaggio mostra 0 e lo dichiara, e il fattore è
calcolato dalla potenza esatta. Una grandezza usata in due punti ha un solo valore: con $g = 0$,
la potenza $(1 + r)^{-n}$ all'interno del fattore di rendita e il passaggio "Discount factor
from N + n to N" coincidono; all'1% su 6.600 periodi entrambi valgono 0, il valore correttamente
arrotondato di circa $3{,}0 \times 10^{-29}$.

## Verificato con

- Casi di riferimento in `tests/golden/tv.limited_horizon/`, da un calcolo indipendente a 50
  cifre che somma i flussi attualizzati uno per uno (`scripts/reference_tv.py`), non la forma
  chiusa usata dal motore.
- Test unitari e Python verificano la convergenza alla rendita perpetua per orizzonti lunghi.

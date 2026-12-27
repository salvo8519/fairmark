---
source: methods/tvm-present-value.md
source_hash: 42b78cfd42d1
---
# Valore attuale di flussi periodici (`tvm.present_value`)

Attualizza i flussi di cassa dei periodi da 1 a $n$ di un piano, con un unico tasso per tutti i
periodi oppure con un tasso diverso per ciascun periodo, e con i flussi collocati alla fine, a
metà o all'inizio del rispettivo periodo. Restituisce il fattore di sconto e il valore attuale
di ciascun flusso, e la loro somma. Serve quando il costo del capitale varia lungo l'orizzonte
del piano, o quando la collocazione temporale dei flussi all'interno di ciascun periodo deve
essere esplicita.

Versione del metodo: 4. La versione 4 calcola il totale come somma esatta dei valori attuali
mostrati, arrotondata una sola volta (la regola dei totali), i valori attuali dei passaggi
precedenti: il totale può spostarsi nelle ultime cifre rispetto alla versione 3, che li sommava uno
alla volta in aritmetica decimale, e una somma
parziale fuori dall'intervallo dei decimali non è più un errore quando il totale vi rientra. La
versione 3 divide ogni flusso per il suo fattore di capitalizzazione
esatto, arrotondato una sola volta, invece di moltiplicarlo per un fattore di sconto arrotondato;
ogni fattore di sconto riportato è il valore correttamente arrotondato. I risultati possono
variare nelle ultime cifre, verso il valore esatto. L'explain di una curva di tassi diversi è una
catena di crescite cumulate, e un fattore di sconto oltre l'intervallo dei decimali è `null`
invece di un errore. La versione 2 modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

Con tassi di periodo $r_1, \ldots, r_n$ (tutti uguali quando è fornito un unico `rate`), il
fattore di sconto a fine periodo del periodo $k$ è il prodotto dei fattori di periodo fino a
$k$:

$$
DF_k^{\text{end}} = \prod_{i=1}^{k} \frac{1}{1 + r_i},
\qquad DF_0^{\text{end}} = 1
$$

Le altre collocazioni partono dal fattore del periodo precedente:

$$
DF_k^{\text{mid}} = \frac{DF_{k-1}^{\text{end}}}{\sqrt{1 + r_k}}
\qquad
DF_k^{\text{beginning}} = DF_{k-1}^{\text{end}}
$$

$$
PV = \sum_{k=1}^{n} CF_k \cdot DF_k
$$

Il motore calcola ogni valore attuale come il flusso diviso per il suo fattore di
capitalizzazione, $CF_k / \prod_{i \le k} (1 + r_i)$ (moltiplicato per $\sqrt{1 + r_k}$ a metà
periodo, senza l'ultimo fattore a inizio periodo), mantenuto esatto e arrotondato una sola volta.
Ogni fattore di sconto è il valore attuale di 1 con lo stesso fattore di capitalizzazione, quindi
il valore attuale di un flusso non è il prodotto del flusso per un fattore di sconto arrotondato.

| Collocazione | `timing` | Il flusso $k$ avviene in |
| --- | --- | --- |
| Fine periodo | `end_of_period` | $t = k$ |
| Metà periodo | `mid_period` | $t = k - 0.5$, mezzo periodo al tasso $r_k$ dello stesso periodo |
| Inizio periodo | `beginning_of_period` | $t = k - 1$ |

Con un tasso costante e flussi a fine periodo il risultato coincide con [`tvm.npv`](tvm-npv.md)
degli stessi flussi preceduti da un flusso nullo in $t = 0$.

## Esempio

Tre flussi di 100 con tassi del 5%, 6% e 7% per i periodi da 1 a 3, con ciascuna collocazione:

```python
from decimal import Decimal

import fairmark as fm

flows = [100, 100, 100]
curve = ["0.05", "0.06", "0.07"]

end = fm.tvm.present_value(flows, period_rates=curve, timing="end_of_period")
mid = fm.tvm.present_value(flows, period_rates=curve, timing="mid_period")
beg = fm.tvm.present_value(flows, period_rates=curve, timing="beginning_of_period")

assert round(end.present_value, 18) == Decimal("269.054756446750804007")
assert abs(mid.present_value - Decimal("276.95204711016002295632")) < Decimal("1e-15")
assert round(beg.present_value, 18) == Decimal("285.085354896675651393")
print(end.discount_factors[1])  # 1 / (1.05 × 1.06) = 0.8984725965858041329739442947
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `cash_flows` | Flussi di cassa dei periodi 1, 2, ..., n | obbligatorio |
| `rate` | Un unico tasso di attualizzazione per tutti i periodi, frazione decimale per periodo | fornire esattamente uno tra `rate` e `period_rates` |
| `period_rates` | Un tasso di attualizzazione per periodo (tassi forward di periodo), frazioni decimali; esattamente uno per flusso | fornire esattamente uno tra `rate` e `period_rates` |
| `timing` | `end_of_period`, `mid_period` oppure `beginning_of_period` | obbligatorio |

## Output

| Campo | Significato |
| --- | --- |
| `present_value` | Somma dei valori attuali |
| `discount_factors` | Fattore di sconto di ciascun flusso; `null` quando supera l'intervallo dei decimali (vedi sotto) |
| `present_values` | Valore attuale di ciascun flusso |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Collocazione temporale | fine periodo, metà periodo, inizio periodo | nessuno: deve essere scelta |
| Tassi | un unico tasso per tutti i periodi, oppure un tasso per periodo | nessuno: fornirne esattamente uno |
| Tassi di periodo | forward: $r_k$ si applica solo al periodo $k$ | fissa |
| Metà periodo | mezzo periodo al tasso dello stesso periodo, cioè una divisione per $\sqrt{1 + r_k}$ | fissa |

La collocazione temporale non ha un default perché la prassi varia: i business plan usano
spesso la metà periodo, i contratti la fine periodo. Con un tasso costante, l'attualizzazione a
metà periodo è il consueto $(1 + r)^{-(k - 0.5)}$.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Sono forniti entrambi o nessuno tra `rate` e `period_rates`, `period_rates` non contiene esattamente un tasso per flusso, oppure un campo è mancante o sconosciuto |
| `FM-E002` | `cash_flows` è vuoto |
| `FM-E003` | `rate`, o un tasso di `period_rates`, è pari o inferiore a −100%; tutti i tassi sono verificati prima di qualsiasi calcolo, e il messaggio indica il campo con il suo JSON Pointer, per esempio `/period_rates/2` |
| `FM-E008` | Un tasso così grande che $1 + r$ supera l'intervallo dei decimali (sul campo del tasso), oppure un valore attuale oltre l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$: sul suo flusso, `/cash_flows/k`, o su `/cash_flows` per la loro somma, con il campo del tasso (`/rate` o `/period_rates`) in `pointers` |

## Valori non calcolati

Un fattore di sconto supera l'intervallo dei decimali quando la crescita cumulata per cui divide 1
è inferiore a circa $1{,}26 \times 10^{-29}$ (tassi vicini a −100% su molti periodi). Il valore
attuale di quel flusso è calcolato dal fattore esatto e restituito quando rientra
nell'intervallo, per esempio per un flusso pari a 0. Il fattore è allora `null`, elencato in
`diagnostics.not_computed` su `/value/discount_factors/k` con il codice di motivo `out_of_range`,
una motivazione che indica il periodo e il limite, e `inputs_to_change_pointers` con il campo del
tasso (`/rate`, oppure `/period_rates`, poiché ogni tasso fino al flusso determina il suo
fattore). Una riga di `explain.conventions` conta i fattori omessi, e nessun passaggio li mostra.
Un agente legge la voce, riporta il fattore come non disponibile e indica i tassi come input da
modificare.

## Explain

Con un unico tasso per tutti i periodi ogni passaggio mostra la divisione eseguita, per esempio
`100 / (1 + 0.1)^3`. Con tassi diversi l'explain è una catena: un passaggio per periodo per la
crescita cumulata, `G_2 = G_1 × (1 + 0.06)`, e il fattore di sconto e il valore attuale del
flusso dividono per un `G` (`100 / G_2`, oppure `100 / [G_1 × (1 + 0.06)^0.5]` a metà periodo).
Ricalcolare le formule in modo esatto restituisce ogni valore mostrato; ricalcolare un passaggio
dai valori arrotondati a cui fa riferimento restituisce il suo valore entro 0,5 + max(5, 4 / G)
unità della sua ultima cifra, dove G è il valore mostrato per cui il passaggio divide o
moltiplica: 5,5 unità quando G è almeno 0,8
([l'explain di una curva](../concepts/audit-trail.md#lexplain-di-una-curva)).

## Precisione

Ogni valore attuale e ogni fattore di sconto riportato è il valore correttamente arrotondato
della sua formula, al massimo mezza unità della sua ultima cifra dal valore esatto, a fine, a
inizio e a metà periodo: il mezzo periodo è una radice quadrata, anch'essa correttamente
arrotondata ([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
Il totale è la somma esatta dei valori attuali mostrati, arrotondata una sola volta: 100, 1, 1,
1 al 10%, a fine periodo, danno 93.16986544634929308107369715, dove la versione 3 dava
93.16986544634929308107369714. Misure contro un riferimento indipendente a 50
cifre: ciascuno dei 26.172 fattori di sconto di curve con seme fisso da 1 a 60 periodi, con le tre
collocazioni temporali, è il valore correttamente arrotondato, e così ogni valore attuale del caso
di riferimento di 300 periodi al 10%; 6.084 valori attuali a metà periodo, di questo metodo e di
`dcf.fcff`, sono entro mezza unità.

## Verificato con

- Casi di riferimento (golden case) in `tests/golden/tvm.present_value/`, da un calcolo
  indipendente a 50 cifre (`scripts/reference_time.py`).
- Con un tasso costante e flussi a fine periodo, concorda con la funzione `NPV` dei fogli di
  calcolo (Excel, LibreOffice), che attualizza il primo valore di un periodo, e con
  `numpy_financial.npv` applicato agli stessi flussi preceduti da un flusso nullo.

---
source: methods/tvm-mirr.md
source_hash: eccf6bff0708
---
# Tasso interno di rendimento modificato (`tvm.mirr`)

Restituisce il tasso interno di rendimento modificato (TIRM, MIRR) di una serie di flussi di
cassa periodici: il tasso che porta il valore attuale delle uscite, finanziate a un tasso di
finanziamento, al valore futuro delle entrate, reinvestite a un tasso di reinvestimento. A
differenza del TIR, dichiara in modo esplicito i tassi ai quali il denaro viene preso a
prestito e reinvestito, e ha sempre un unico valore. La definizione è quella della funzione
`MIRR` dei fogli di calcolo.

Versione del metodo: 4. La versione 4 prende la radice $n$-esima del quoziente delle due somme
prima del loro arrotondamento, non delle somme mostrate: un valore attuale che dopo
l'arrotondamento conserva poche cifre significative (un tasso di finanziamento molto alto, un
orizzonte lungo) non toglie più cifre al tasso, e una somma sotto la precisione dei decimali,
mostrata come 0, dà comunque il tasso invece di un errore. Un tasso sotto la precisione è 0 e lo
dichiara; solo un tasso che nessun decimale contiene è un errore. `pv_negative_flows` e
`fv_positive_flows` sono le somme esatte arrotondate una sola volta, i valori arrotondati
correttamente, dove la versione 3 mostrava le somme decimali dei valori mostrati: possono variare
di un'unità nell'ultima cifra. La versione 3 calcola ogni flusso attualizzato e ogni flusso capitalizzato
dal suo fattore di capitalizzazione esatto, arrotondato una sola volta, e la radice $n$-esima dal
quoziente esatto delle due somme, arrotondata una sola volta; i risultati possono variare nelle
ultime cifre, verso il valore esatto. Un valore oltre l'intervallo dei decimali indica il flusso
o i tassi da modificare. La versione 2 modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

Per i flussi $CF_0, \ldots, CF_n$, il primo in $t = 0$:

$$
PV^{-} = \sum_{CF_t < 0} \frac{CF_t}{(1 + r_{\text{fin}})^{t}}
\qquad
FV^{+} = \sum_{CF_t > 0} CF_t \,(1 + r_{\text{re}})^{\,n - t}
$$

$$
MIRR = \left(\frac{FV^{+}}{-PV^{-}}\right)^{1/n} - 1
$$

dove $r_{\text{fin}}$ è il tasso di finanziamento e $r_{\text{re}}$ il tasso di reinvestimento,
entrambi per periodo. `explain` mostra un passaggio per ogni flusso diverso da zero, con il suo
valore attualizzato o capitalizzato, e le due somme con tutti i termini scritti per esteso.

## Esempio

Un investimento di 120000 seguito da cinque anni di proventi, finanziato al 10% e reinvestito
al 12%. I valori pubblicati sono 12.6094%; considerando solo i primi tre anni, −4.8045%; con
reinvestimento al 14%, 13.4759%.

```python
from decimal import Decimal

import fairmark as fm

flows = [-120000, 39000, 30000, 21000, 37000, 46000]

r = fm.tvm.mirr(flows, finance_rate="0.10", reinvest_rate="0.12")
assert round(r.mirr, 6) == Decimal("0.126094")
assert abs(r.mirr - Decimal("0.12609413036590514583")) < Decimal("1e-15")
print(r.pv_negative_flows)  # -120000
print(r.fv_positive_flows)  # 217297.49504

three_years = fm.tvm.mirr(flows[:4], finance_rate="0.10", reinvest_rate="0.12")
assert round(three_years.mirr, 6) == Decimal("-0.048045")

reinvest_14 = fm.tvm.mirr(flows, finance_rate="0.10", reinvest_rate="0.14")
assert round(reinvest_14.mirr, 6) == Decimal("0.134759")
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `cash_flows` | Flussi di cassa periodici, il primo in $t = 0$; almeno due, con almeno un valore positivo e uno negativo | obbligatorio |
| `finance_rate` | Tasso pagato sul capitale investito (applicato ai flussi negativi), frazione decimale per periodo | obbligatorio |
| `reinvest_rate` | Tasso ottenuto sul reinvestimento dei flussi positivi, frazione decimale per periodo | obbligatorio |

## Output

| Campo | Significato |
| --- | --- |
| `mirr` | Tasso interno di rendimento modificato per periodo, frazione decimale |
| `pv_negative_flows` | Valore attuale in $t = 0$ dei flussi negativi, al tasso di finanziamento |
| `fv_positive_flows` | Valore in $t = n$ dei flussi positivi, al tasso di reinvestimento |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Valore | Default |
| --- | --- | --- |
| Origine dei tempi | `cash_flows[0]` in $t = 0$, come in [`tvm.npv`](tvm-npv.md) | fissa |
| Flussi negativi | attualizzati in $t = 0$ al tasso di finanziamento | fisso |
| Flussi positivi | capitalizzati in $t = n$ al tasso di reinvestimento | fisso |
| Tassi di finanziamento e di reinvestimento | input obbligatori | nessuno |
| Crescita | $FV^{+} / -PV^{-}$ dalle somme prima del loro arrotondamento, mai dalle somme mostrate; il tasso arrotondato una sola volta. Il passaggio del tasso scrive le somme mostrate quando la radice del loro quoziente dà il tasso entro un'unità della sua ultima cifra; altrimenti scrive $FV^{+}$ e $-PV^{-}$ e la sua etichetta dice che usa le somme esatte, quindi ogni passaggio si ricalcola da ciò che scrive | fissa (versione 4) |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Meno di due flussi di cassa, oppure un campo è mancante o sconosciuto |
| `FM-E003` | `finance_rate` o `reinvest_rate` è pari o inferiore a −100%; entrambi sono verificati prima di qualsiasi calcolo, e il messaggio indica il campo |
| `FM-E006` | `cash_flows` non contiene alcun importo positivo o alcun importo negativo |
| `FM-E008` | Un tasso così grande che $1 + r$ supera l'intervallo dei decimali (sul tasso), un flusso attualizzato o capitalizzato oltre l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$ (su `/cash_flows/k`, con il suo tasso in `pointers`), una somma oltre l'intervallo (su `/cash_flows`) oppure il tasso oltre l'intervallo (su `/cash_flows`, con entrambi i tassi in `pointers` e il messaggio che nomina il tasso interno di rendimento modificato). Un valore sotto la precisione dei decimali non è mai questo errore: è 0, segnalato in `explain` |

## Precisione

Ogni flusso attualizzato e ogni flusso capitalizzato è il valore correttamente arrotondato di
$CF_t / (1 + r_{\text{fin}})^t$ o di $CF_t (1 + r_{\text{re}})^{n - t}$, e le due somme mostrate sono
le somme esatte arrotondate una sola volta, i valori arrotondati correttamente: i termini sono
sommati a 256 bit con un limite d'errore dimostrato, e la somma esatta è calcolata quando quel
limite non decide l'arrotondamento. Il tasso è $(FV^{+} / -PV^{-})^{1/n} - 1$ dal quoziente
delle due somme prima del loro arrotondamento: ogni valore tenuto a 256 bit con un limite d'errore
dimostrato, sommato per segno, il quoziente entro $2^{-196}$ di quello esatto; la radice è
calcolata a 256 bit con un numero fisso di termini e arrotondata una sola volta: entro un'unità della sua ultima cifra
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
I casi di riferimento sono verificati entro $10^{-19}$.

## Verificato con

- Esempi pubblicati: esempi della funzione `MIRR` di ECMA-376 / Excel, 12.6094%, −4.8045% e
  13.4759%.
- Concorda con la funzione `MIRR` di Excel e LibreOffice, `numpy_financial.mirr` e
  `pyxirr.mirr`.

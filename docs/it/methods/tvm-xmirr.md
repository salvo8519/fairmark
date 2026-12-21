---
source: methods/tvm-xmirr.md
source_hash: 6ff5a7d5e1c2
---
# Tasso interno di rendimento modificato con date (`tvm.xmirr`)

Restituisce il tasso interno di rendimento modificato di flussi di cassa datati (XMIRR): il
tasso che porta il valore attuale delle uscite, finanziate a un tasso di finanziamento, al
valore delle entrate, reinvestite a un tasso di reinvestimento, nel tempo tra la prima e
l'ultima data. È il MIRR di [`tvm.mirr`](tvm-mirr.md) su date di calendario, con la convenzione
di calcolo dei giorni e la capitalizzazione di [`tvm.xnpv`](tvm-xnpv.md), e ha sempre un unico
valore.

Versione del metodo: 1. Il metodo è in anteprima (stato `preview`).

## Formula

I flussi di ogni data sono prima compensati. Ogni data fornita conta: con $D_0$ la prima e $D_N$
l'ultima data, compresa una data i cui flussi si compensano a zero, come conta un periodo
iniziale o finale a zero in `tvm.mirr`; $\tau$
la frazione d'anno della convenzione di calcolo dei giorni e $G(t) = (1 + r/m)^{m t}$, o
$e^{r t}$ con capitalizzazione continua:

$$
PV^{-} = \sum_{CF_j < 0} \frac{CF_j}{G_{\text{fin}}(\tau(D_0, D_j))}
\qquad
FV^{+} = \sum_{CF_j > 0} CF_j \, G_{\text{re}}(\tau(D_j, D_N))
$$

$$
XMIRR = \Phi\!\left(\frac{FV^{+}}{-PV^{-}},\ \tau(D_0, D_N)\right)
$$

dove $\Phi(q, T)$ è il tasso della capitalizzazione scelta che porta 1 a $q$ in $T$ anni:
$q^{1/T} - 1$ annuale, $m (q^{1/(m T)} - 1)$ con $m$ periodi l'anno, $\ln(q) / T$ continua. Il
tempo di un'entrata fino all'orizzonte è la frazione d'anno tra la sua data e $D_N$, mai
$\tau(D_0, D_N) - \tau(D_0, D_j)$: le due differiscono con 30/360 a fine mese e con
Actual/Actual (ISDA) tra anni diversi. Con date annuali in 30/360 e capitalizzazione annuale il
risultato è quello di `tvm.mirr`, cifra per cifra.

## Esempio

I cinque flussi dell'esempio XIRR di ECMA-376, finanziati al 10% e reinvestiti al 12%:

```python
from datetime import date
from decimal import Decimal

import fairmark as fm

flows = [
    (date(2008, 1, 1), -10000),
    (date(2008, 3, 1), 2750),
    (date(2008, 10, 30), 4250),
    (date(2009, 2, 15), 3250),
    (date(2009, 4, 1), 2750),
]
r = fm.tvm.xmirr(flows, finance_rate="0.10", reinvest_rate="0.12")
assert abs(r.xmirr - Decimal("0.2799811092611127717951797722")) < Decimal("1e-19")
print(r.horizon_year_fraction)  # 1.249315068493150684931506849, cioè 456 / 365

# Date annuali in 30/360: le cifre di tvm.mirr.
amounts = [-120000, 39000, 30000, 21000, 37000, 46000]
yearly = [(date(2010 + k, 1, 1), a) for k, a in enumerate(amounts)]
x = fm.tvm.xmirr(yearly, "0.10", "0.12", day_count="thirty_360")
assert x.xmirr == fm.tvm.mirr(amounts, "0.10", "0.12").mirr
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `cash_flows` | Flussi datati `{date, amount}`, in qualsiasi ordine; dopo la compensazione di ogni data, almeno un importo positivo e uno negativo | obbligatorio |
| `finance_rate` | Tasso pagato sul denaro investito, frazione decimale annua espressa con `compounding`, maggiore di $-m$ | obbligatorio |
| `reinvest_rate` | Tasso ottenuto sulle entrate reinvestite, frazione decimale annua espressa con `compounding`, maggiore di $-m$ | obbligatorio |
| `day_count` | `act_365_fixed`, `act_360`, `act_act_isda`, `thirty_360`, `thirty_e_360` | `act_365_fixed` (ECMA-376), riportato |
| `compounding` | di entrambi i tassi e del risultato: `annual`, `semi_annual`, `four_monthly`, `quarterly`, `bimonthly`, `monthly`, `continuous` | `annual` (ECMA-376), riportato |

## Output

| Campo | Significato |
| --- | --- |
| `xmirr` | Tasso annuo espresso con la capitalizzazione |
| `pv_negative_flows` | $PV^{-}$, a $D_0$ |
| `fv_positive_flows` | $FV^{+}$, a $D_N$ |
| `horizon_year_fraction` | $\tau(D_0, D_N)$, in anni |
| `flows` | Una voce per data: importo netto, `year_fraction` $\tau(D_0, D_j)$, `years_to_horizon` $\tau(D_j, D_N)$, il tasso applicato e il valore attualizzato o capitalizzato |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Valore | Default |
| --- | --- | --- |
| Convenzione di calcolo dei giorni | come `tvm.xnpv` | `act_365_fixed` |
| Capitalizzazione | di entrambi i tassi e del risultato | `annual` |
| Flussi della stessa data | compensati prima di leggerne il segno, come [`tvm.xirr`](tvm-xirr.md); `explain` mostra ogni compensazione | fissa |
| Origine dei tempi e orizzonte | la prima e l'ultima data fornita, compresa una data i cui flussi si compensano a zero; un flusso netto pari a zero in una delle due è segnalato (`FM-W019`) | fissa |
| Tempo di un'entrata fino all'orizzonte | $\tau(D_j, D_N)$ | fissa |

## Avvertenze

| Codice | Quando |
| --- | --- |
| `FM-W019` | I flussi della prima o dell'ultima data si compensano a zero: la data fissa comunque l'origine o l'orizzonte, e allunga il tempo su cui il tasso è misurato, spostando lo XMIRR verso il tasso di finanziamento (un'origine anticipata) o verso il tasso di reinvestimento (un orizzonte posticipato); l'avvertenza indica la data (pointer del suo primo flusso) e come misurare dal primo o fino all'ultimo flusso diverso da zero |

Ogni errore dell'input è riportato in un'unica segnalazione: una serie vuota o di un solo segno e
entrambi i tassi fuori intervallo danno una voce ciascuno.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Un campo mancante o sconosciuto; date che non coprono alcun periodo con la convenzione di calcolo dei giorni (30 e 31 gennaio in 30/360): `reason` `range` su `/cash_flows`, con `/day_count` in `pointers` e una correzione che chiede date distanti almeno un giorno o un'altra convenzione |
| `FM-E002` | `cash_flows` è vuoto |
| `FM-E003` | `finance_rate` o `reinvest_rate` pari o inferiore a $-m$; sono controllati entrambi, con `/compounding` in `pointers` quando è dato |
| `FM-E006` | Nessun importo positivo o nessun importo negativo, dopo la compensazione dei flussi di una stessa data; il messaggio dice quando è stata la compensazione a eliminare il segno |
| `FM-E008` | Un valore attualizzato o capitalizzato, una somma o il tasso oltre l'intervallo dei decimali |
| `FM-E009` | Una data inesistente o fuori intervallo |

## Precisione

Ogni valore attualizzato e capitalizzato è il valore della funzione condivisa del valore
attuale alla frazione d'anno esatta della convenzione di calcolo dei giorni, arrotondato una
sola volta: arrotondato correttamente per un numero intero di periodi di capitalizzazione, entro
un'unità dell'ultima cifra negli altri casi. Il tasso è $\Phi$ del quoziente esatto delle due
somme mostrate sull'orizzonte esatto, calcolato a 256 bit e arrotondato una sola volta: entro
un'unità dell'ultima cifra
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
I casi golden sono verificati a $10^{-19}$.

## Verificato con

- Gli esempi `MIRR` di ECMA-376 con date annuali (12,6094%, −4,8045%, 13,4759%), uguali a
  `tvm.mirr` cifra per cifra.
- Un riferimento indipendente a 50 cifre, `scripts/reference_capital_budgeting.py`, per date
  irregolari, il caso di fine mese in 30/360, la capitalizzazione mensile e continua e una data
  compensata.

## Fonti

Le formule della SPEC-0016, gli esempi `MIRR` di ECMA-376 e un riferimento indipendente a 50 cifre. L'elenco completo, con edizioni, sezioni e stato, è nella [SPEC-0016](https://github.com/salvo8519/fairmark/blob/main/specs/0016-capital-budgeting-indicators/spec.md#sources); la fonte di ogni caso golden è in [`tests/golden/tvm.xmirr/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/tvm.xmirr).

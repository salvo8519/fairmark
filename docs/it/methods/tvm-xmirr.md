---
source: methods/tvm-xmirr.md
source_hash: 9a9602d4ed08
---
# Tasso interno di rendimento modificato con date (`tvm.xmirr`)

Restituisce il tasso interno di rendimento modificato di flussi di cassa datati (XMIRR): il
tasso che porta il valore attuale delle uscite, finanziate a un tasso di finanziamento, al
valore delle entrate, reinvestite a un tasso di reinvestimento, nel tempo tra la prima e
l'ultima data. È il MIRR di [`tvm.mirr`](tvm-mirr.md) su date di calendario, con la convenzione
di calcolo dei giorni e la capitalizzazione di [`tvm.xnpv`](tvm-xnpv.md), e ha sempre un unico
valore.

Versione del metodo: 2. Il metodo è in anteprima (stato `preview`). La versione 2, non ancora
rilasciata, sostituisce il campo `value` di ogni flusso con `present_value_at_origin` e
`value_at_horizon` e porta le correzioni della review e dell'audit di promozione (vedi la
[guida di migrazione](../reference/migration.md#tvmxmirr-versione-2)); la versione 1, anch'essa
non rilasciata, conserva il suo schema.

## Formula

I flussi di ogni istante sono prima compensati, come li compensa [`tvm.xirr`](tvm-xirr.md): i
flussi le cui frazioni d'anno dalla prima data sono uguali con la convenzione di calcolo dei
giorni, che in 30/360 comprende il 30 e il 31 di un mese. Ogni data fornita conta: con $D_0$ la
prima e $D_N$ l'ultima data, compreso un istante i cui flussi si compensano a zero, come conta un
periodo iniziale o finale a zero in `tvm.mirr`; $\tau$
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
$q^{1/T} - 1$ annuale, $m (q^{1/(m T)} - 1)$ con $m$ periodi l'anno, $\ln(q) / T$ continua. La
crescita $FV^{+} / -PV^{-}$ è il quoziente delle due somme prima del loro arrotondamento, mai
delle somme mostrate, come in `tvm.mirr` versione 4. Il tempo di un'entrata fino all'orizzonte è la frazione d'anno tra la sua data e $D_N$, mai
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
| `cash_flows` | Flussi datati `{date, amount}`, importi in unità di valuta, in qualsiasi ordine; dopo la compensazione di ogni istante, almeno un importo positivo e uno negativo | obbligatorio |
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
| `flows` | Una voce per istante, datata con la sua prima data: importo netto, `year_fraction` $\tau(D_0, D_j)$, `years_to_horizon` $\tau(D_j, D_N)$, il tasso applicato, `present_value_at_origin` (un importo netto negativo attualizzato a $D_0$) e `value_at_horizon` (un importo netto positivo capitalizzato a $D_N$); il campo che non si applica è `null` ed è elencato in `diagnostics.not_computed` come `not_applicable`, e un importo netto pari a zero ha 0 in entrambi |

Ogni frazione d'anno è il rapporto esatto della convenzione di calcolo dei giorni arrotondato una
sola volta a un decimale: al più 28 cifre decimali e una mantissa di 96 bit, quindi un tempo oltre
circa 7,92 anni ha meno cifre decimali. I valori mostrati sono arrotondati una sola volta
ciascuno, e `pv_negative_flows` e `fv_positive_flows` sono le somme esatte arrotondate una sola
volta: arrotondate correttamente quando ogni frazione d'anno è un numero intero di periodi di
capitalizzazione (la somma esatta decide dove il limite a 256 bit non decide), entro un'unità
dell'ultima cifra negli altri casi; `explain` scrive ogni somma con i suoi termini.

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Valore | Default |
| --- | --- | --- |
| Convenzione di calcolo dei giorni | come `tvm.xnpv` | `act_365_fixed` |
| Capitalizzazione | di entrambi i tassi e del risultato | `annual` |
| Flussi dello stesso istante | compensati prima di leggerne il segno, con la compensazione di [`tvm.xirr`](tvm-xirr.md): ogni netto è la somma esatta degli importi arrotondata una sola volta, quindi un netto diverso da zero conserva il suo segno; `explain` mostra ogni compensazione con le date dell'istante e i suoi termini | fissa |
| Crescita | $FV^{+} / -PV^{-}$ dalle somme prima del loro arrotondamento; il tasso arrotondato una sola volta. Il passaggio del tasso scrive le somme mostrate quando la radice del loro quoziente dà il tasso entro un'unità della sua ultima cifra; altrimenti scrive $FV^{+}$ e $-PV^{-}$ e la sua etichetta dice che usa le somme esatte, quindi ogni passaggio si ricalcola da ciò che scrive | fissa |
| Origine dei tempi e orizzonte | la prima e l'ultima data fornita, compreso un istante i cui flussi si compensano a zero; un flusso netto pari a zero in una delle due è segnalato (`FM-W019`) | fissa |
| Tempo di un'entrata fino all'orizzonte | $\tau(D_j, D_N)$ | fissa |

## Avvertenze

| Codice | Quando |
| --- | --- |
| `FM-W019` | I flussi del primo o dell'ultimo istante si compensano a zero: la data fissa comunque l'origine o l'orizzonte, e allunga il tempo su cui il tasso è misurato, spostando lo XMIRR verso il tasso di finanziamento (un'origine anticipata) o verso il tasso di reinvestimento (un orizzonte posticipato); l'avvertenza indica la data (pointer del suo primo flusso) e come misurare dal primo o fino all'ultimo flusso diverso da zero |

## Errori

Ogni errore dell'input è riportato in un'unica segnalazione: una serie vuota o di un solo segno,
date che non coprono alcun periodo ed entrambi i tassi fuori intervallo danno una voce ciascuno.

| Codice | Quando |
| --- | --- |
| `FM-E001` | Un campo mancante o sconosciuto; date che non coprono alcun periodo con la convenzione di calcolo dei giorni, perché ogni flusso cade in un solo istante (ogni flusso in una sola data, con qualsiasi convenzione, oppure 30 e 31 gennaio in 30/360): `reason` `range` su `/cash_flows`, con `/day_count` in `pointers` e una correzione che chiede date la cui frazione d'anno con la convenzione sia maggiore di zero o un'altra convenzione; riportato accanto a `FM-E006` |
| `FM-E002` | `cash_flows` è vuoto |
| `FM-E003` | `finance_rate` o `reinvest_rate` pari o inferiore a $-m$; sono controllati entrambi, con `/compounding` in `pointers` quando è dato |
| `FM-E006` | Nessun importo positivo o nessun importo negativo, dopo la compensazione dei flussi di uno stesso istante; il messaggio dice quando è stata la compensazione a eliminare il segno, e allora `pointers` indica le date dei flussi compensati insieme e `/day_count` quando fornito, e il `fix` nomina quelle date |
| `FM-E008` | Un valore attualizzato o capitalizzato oltre l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$, su `/cash_flows/k` del primo flusso del suo istante con il tasso applicato in `pointers`, il messaggio che nomina il valore e la correzione che nomina l'importo, il tasso e le due date; una somma, su `/cash_flows`; lo XMIRR, su `/cash_flows` con le date di $D_0$ e $D_N$ in `pointers` e una correzione che nomina le date e l'orizzonte. Un valore sotto la precisione dei decimali non è mai questo errore: è 0, segnalato in `explain` |
| `FM-E009` | Una data inesistente o fuori intervallo |

## Precisione

Ogni valore attualizzato e capitalizzato è il valore della funzione condivisa del valore
attuale alla frazione d'anno esatta della convenzione di calcolo dei giorni, arrotondato una
sola volta: arrotondato correttamente per un numero intero di periodi di capitalizzazione, entro
un'unità dell'ultima cifra negli altri casi. Il tasso è $\Phi$ del quoziente delle due somme
prima del loro arrotondamento (ogni valore tenuto a 256 bit con il suo limite d'errore, il
quoziente entro $2^{-196}$ di quello esatto) sull'orizzonte esatto, calcolato a 256 bit e
arrotondato una sola volta: entro un'unità dell'ultima cifra
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
I casi golden sono verificati a $10^{-19}$.

## Verificato con

- Gli esempi `MIRR` di ECMA-376 con date annuali (12,6094%, −4,8045%, 13,4759%), uguali a
  `tvm.mirr` cifra per cifra.
- Il riferimento a 50 cifre `scripts/reference_capital_budgeting.py` (Python `decimal`, scritto
  dalla SPEC-0016 e versionato con il motore) per date irregolari, il caso di fine mese in
  30/360, la capitalizzazione mensile e continua e una data compensata.
- Il riferimento indipendente dell'audit numerico del 2026-12-24, che conferma ogni caso golden
  del metodo.

## Fonti

Le formule della SPEC-0016, gli esempi `MIRR` di ECMA-376, il riferimento a 50 cifre della spec e il riferimento indipendente dell'audit numerico. L'elenco completo, con edizioni, sezioni e stato, è nella [SPEC-0016](https://github.com/salvo8519/fairmark/blob/main/specs/0016-capital-budgeting-indicators/spec.md#sources); la fonte di ogni caso golden è in [`tests/golden/tvm.xmirr/`](https://github.com/salvo8519/fairmark/tree/main/tests/golden/tvm.xmirr).

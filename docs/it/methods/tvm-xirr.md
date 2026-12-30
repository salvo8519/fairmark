---
source: methods/tvm-xirr.md
source_hash: 9cf8f21fd3b2
---
# Tasso interno di rendimento di flussi datati (`tvm.xirr`)

Trova il tasso annuo al quale il valore attuale netto di flussi di cassa datati è nullo. È la
controparte per flussi datati di [`tvm.irr`](tvm-irr.md): si usa per investimenti i cui flussi
non cadono su periodi regolari, come un commitment in un fondo con richiami e distribuzioni
irregolari. L'algoritmo è deterministico, rifiuta gli input per i quali più di un tasso
risolve l'equazione e dichiara se l'unicità del tasso restituito è dimostrata. Con i valori di
default il risultato coincide con quello della funzione `XIRR` dei fogli di calcolo.

Versione del metodo: 6. La versione 6 porta a zero il valore attuale netto di `tvm.xnpv`
versione 4, la somma esatta dei valori attuali arrotondata una sola volta (la regola dei totali),
quindi `xnpv_at_xirr` resta l'`xnpv` di `tvm.xnpv` al tasso restituito; `xnpv_at_xirr` e l'ultima
cifra di `xirr` possono spostarsi
([migrazione](../reference/migration.md#il-tir-della-regola-dei-totali)). La versione 5 riporta
`solver` come elenco chiuso di valori, `newton`,
`bisection` o `grid_exact_root`, i nomi di [`tvm.irr`](tvm-irr.md) e dei metodi DCF; la versione 4
scriveva il testo "grid (exact root)" per una radice esatta sulla griglia. Nessun numero cambia
([migrazione](../reference/migration.md#il-rapporto-fornito-e-un-solo-nome-per-algoritmo)). La versione 4 accetta ogni iterata all'interno del dominio del tasso
cercato, $r > -m$ con $m$ periodi di capitalizzazione all'anno e nessun limite con
capitalizzazione continua, mentre la versione 3 rifiutava qualsiasi iterata pari o inferiore a
−1: con $m > 1$ viene ora trovato un tasso tra $-m$ e −1 (per esempio −1,1158 con
capitalizzazione mensile per −100 seguito da +31 un anno dopo), e `solver`, `iterations` e alcuni
risultati cambiano. Il valore attuale netto è la funzione di [`tvm.xnpv`](tvm-xnpv.md) versione
3, quindi `xnpv_at_xirr` è esattamente l'`xnpv` di `tvm.xnpv` al tasso restituito. La versione 3
modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).
La versione 2 rifiuta un `guess` fuori dal dominio del tasso (guess
per periodo di capitalizzazione pari o inferiore a −100%) con `FM-E003` prima di ogni
iterazione; la versione 1 ignorava un guess di questo tipo. I risultati per ogni altro guess
non cambiano.

## Formula

Trova $r$ tale che

$$
\sum_{j} CF_j \cdot DF(r, t_j) = 0,
\qquad t_j = \text{year fraction}(D_1, D_j)
$$

dove $D_1$ è la data del primo flusso e $DF$ è il fattore di sconto di
[`tvm.xnpv`](tvm-xnpv.md): $(1 + r/m)^{-m t}$, oppure $e^{-r t}$ con capitalizzazione continua.
Con i valori di default (Actual/365 (Fixed), capitalizzazione annuale):

$$
\sum_{j} \frac{CF_j}{(1 + r)^{(D_j - D_1)/365}} = 0
$$

## Esempio

Un'uscita di 10000 il 1° gennaio 2008 e quattro entrate fino al 1° aprile 2009.

```python
from decimal import Decimal

import fairmark as fm

flows = [
    ("2008-01-01", -10000),
    ("2008-03-01", 2750),
    ("2008-10-30", 4250),
    ("2009-02-15", 3250),
    ("2009-04-01", 2750),
]
r = fm.tvm.xirr(flows)
assert abs(r.xirr - Decimal("0.37336253351883151031")) < Decimal("1e-15")
assert abs(r.xirr - Decimal("0.373362535")) < Decimal("0.00000001")  # valore pubblicato
assert r.uniqueness_verified                # un solo cambio di segno in ordine di data
print(r.solver, r.iterations, r.tolerance)  # newton 6 1E-18
print(r.xnpv_at_xirr)                       # circa zero: verifica del risultato
```

Il valore pubblicato è 0.373362535. Excel interrompe le iterazioni quando il tasso è preciso
allo 0.000001 per cento, quindi la nona cifra decimale non è significativa: il valore esatto è
0.37336253351883..., che arrotondato a nove decimali dà 0.373362534.

## Algoritmo

Lo stesso algoritmo deterministico di [`tvm.irr`](tvm-irr.md#algoritmo), con due differenze:

- **La griglia è definita su tassi annui effettivi** (−0.99, −0.95, da −0.90 a 1.00 passo
  0.05, da 1.25 a 10 passo 0.25) e convertita nella capitalizzazione scelta prima della
  scansione. L'intervallo di tassi economici esplorato, e quindi il giudizio sull'unicità, non
  dipende da come è espresso il tasso. Quando è trovata una sola radice, `explain` mostra dove:
  il punto della griglia, oppure i due tassi dell'intervallo della griglia con l'XNPV in
  ciascuno di essi.
- **I cambi di segno sono contati sui flussi in ordine di data**; i flussi di uno stesso istante
  secondo la convenzione di calcolo dei giorni sono prima compensati, ogni netto la somma esatta
  dei suoi importi arrotondata una sola volta (versione 6), quindi un netto diverso da zero
  conserva il segno del netto esatto.

Come in `tvm.irr`, il risultato del metodo di Newton è accettato solo all'interno
dell'intervallo chiuso [tasso inferiore, tasso superiore] della griglia, estremi inclusi;
altrimenti si applica la bisezione all'interno dell'intervallo. Un'iterata è accettata solo
all'interno del dominio del tasso, confrontata sul tasso stesso: superiore a $-m$ con $m$ periodi
di capitalizzazione all'anno (−1 annuale, −12 mensile), qualsiasi tasso con capitalizzazione
continua. Ogni valutazione è l'XNPV di `tvm.xnpv`, e il passo del metodo di Newton usa la
pendenza calcolata dagli stessi valori attuali.

La regola di unicità è quella di `tvm.irr`: più di una radice trovata, uno scarto dispari tra i
cambi di segno $s$ e le radici trovate, oppure nessuna radice trovata con $s > 1$ danno
`FM-E011`. Una radice trovata con uno scarto pari e positivo è restituita con
`uniqueness_verified = false`, perché non si possono escludere ulteriori tassi a coppie. Con
$s = 1$ l'unicità del tasso è dimostrata.

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `cash_flows` | Flussi datati `{date, amount}`, in qualsiasi ordine; almeno un importo positivo e uno negativo | obbligatorio |
| `day_count` | `act_365_fixed`, `act_360`, `act_act_isda`, `thirty_360` oppure `thirty_e_360` | `act_365_fixed` |
| `compounding` | Capitalizzazione del tasso restituito: `annual`, `semi_annual`, `four_monthly` (3 all'anno), `quarterly`, `bimonthly` (ogni due mesi, 6 all'anno), `monthly` oppure `continuous` | `annual` |
| `guess` | Punto di partenza del metodo di Newton, frazione decimale annua nella capitalizzazione del risultato, maggiore di $-m$, con $m$ il numero di periodi di capitalizzazione all'anno (−1 annuale, −2 semestrale, −3 quadrimestrale, −4 trimestrale, −6 ogni due mesi, −12 mensile; nessun limite con la capitalizzazione continua) | `0.10` |

Un valore predefinito applicato a un campo non fornito è elencato in `meta.defaults_applied` e
riportato per primo in `explain.conventions` (si veda
[tracciabilità del calcolo](../concepts/audit-trail.md)).

## Output

| Campo | Significato |
| --- | --- |
| `xirr` | Tasso annuo al quale l'XNPV è nullo, frazione decimale, con la capitalizzazione scelta |
| `uniqueness_verified` | `true` quando nessun altro tasso può risolvere l'equazione; `false` quando non si possono escludere ulteriori tassi a coppie |
| `xnpv_at_xirr` | XNPV al tasso restituito (circa zero) |
| `solver` | L'algoritmo che ha prodotto il tasso: `newton`, `bisection` oppure `grid_exact_root`, gli stessi valori di `tvm.irr`; un valore può essere aggiunto in seguito, mai rinominato |
| `iterations` | Iterazioni dell'algoritmo che ha prodotto il risultato |
| `tolerance` | Criterio di arresto sul passo del tasso, $10^{-18}$ |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Calcolo dei giorni | cinque convenzioni, vedi [`dates.year_fraction`](dates-year-fraction.md) | Actual/365 (Fixed), il default dei fogli di calcolo ECMA-376 |
| Capitalizzazione | annuale, semestrale, quadrimestrale, trimestrale, ogni due mesi, mensile, continua | annuale, il default dei fogli di calcolo ECMA-376 |
| Origine dei tempi | data del primo flusso | fissa |
| Griglia dell'algoritmo | tassi annui effettivi da −0.99 a 10, convertiti nella capitalizzazione | fissa |
| Criterio di arresto | passo sul tasso al massimo $10^{-18}$, al massimo 200 iterazioni | fisso |
| Punto di partenza del metodo di Newton | `guess` | `0.10` |

Ogni convenzione è riportata indicando se è stata fornita o se è il default, e il risultato
dichiara se l'unicità è dimostrata o non verificata, con il motivo.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Un campo è mancante o sconosciuto, oppure una convenzione non è tra le opzioni elencate |
| `FM-E002` | `cash_flows` è vuoto |
| `FM-E003` | `guess` è pari o inferiore a $-m$, con $m$ il numero di periodi di capitalizzazione all'anno (con capitalizzazione annua, `guess` ≤ −1): il metodo di Newton non può partire da lì; il messaggio indica `/guess` e suggerisce un guess vicino al tasso atteso oppure di omettere `guess` per usare il default 0.1. Verificato prima di ogni iterazione |
| `FM-E005` | Nessuna radice è stata isolata sulla griglia e il metodo di Newton a partire da `guess` non converge; il tasso può trovarsi fuori dall'intervallo dei decimali o lontano da `guess`: indica un `guess` vicino al tasso atteso. Quando non converge perché un flusso di un istante con più flussi ha un valore attuale fuori dall'intervallo dei decimali ai tassi di prova, il messaggio indica quel flusso (`pointer` `/cash_flows/k/amount`) e il `fix` chiede i flussi di quell'istante compensati in un solo importo: la funzione risolta è l'XNPV dei flussi così come sono forniti, come lo calcola `tvm.xnpv`, quindi compensarli nell'input è ciò che permette al solutore di valutarla lì |
| `FM-E006` | `cash_flows` non contiene alcun importo positivo o alcun importo negativo, così come è fornito oppure dopo la compensazione dei flussi di uno stesso istante secondo la convenzione di calcolo dei giorni (il messaggio indica quale dei due casi); dopo la compensazione, `pointers` indica le date dei flussi compensati insieme e `/day_count` quando fornito, e il `fix` nomina quelle date |
| `FM-E008` | Il netto dei flussi di uno stesso istante supera l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$: su `/cash_flows`, con `reason` `range` e `/day_count` in `pointers` quando fornito; oppure l'XNPV a un tasso della bisezione, o al tasso trovato quando viene verificato, supera l'intervallo dei decimali: `reason` `range` su `/cash_flows`, `expected` `flows whose net present value at the rates searched is at most about 7.9 × 10^28 in absolute value` e un `fix` che indica `/cash_flows` |
| `FM-E009` | Una data è malformata, non esiste o è fuori dall'intervallo 1900-01-01 - 2199-12-31 |
| `FM-E011` | Nessun tasso unico può essere isolato: più tassi annullano l'XNPV, è possibile una radice multipla, oppure è noto che esiste un altro tasso oltre a quello trovato; il messaggio elenca gli intervalli e suggerisce `tvm.npv` al costo del capitale o `tvm.mirr` con tassi espliciti |

La ricerca del tasso tratta un tasso di prova il cui XNPV supera l'intervallo dei decimali come
un tasso che non può valutare e ne prova altri. Due passaggi non possono saltare un tasso: la bisezione all'interno
dell'intervallo della griglia che contiene la radice e la verifica del XNPV al tasso trovato. Se
uno dei due incontrasse un valore oltre l'intervallo, l'errore sarebbe il `FM-E008` localizzato
della tabella, su `/cash_flows`: i flussi determinano sia il tasso sia la dimensione del valore,
e `guess` non modifica né l'uno né l'altra. Non è noto
alcun input che raggiunga uno dei due passaggi.

## Precisione

Ogni valutazione è quella di `tvm.xnpv`: ogni valore attuale è calcolato dalla frazione d'anno
esatta della convenzione di calcolo dei giorni e arrotondato una sola volta, il valore
correttamente arrotondato a un numero intero di periodi di capitalizzazione ed entro un'unità
della sua ultima cifra a una frazione di periodo o con capitalizzazione continua
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)).
`xnpv_at_xirr` coincide con l'`xnpv` di `tvm.xnpv` al tasso restituito, cifra per cifra. La
tolleranza di $10^{-18}$ è un criterio di arresto sul passo del
tasso, non un limite all'errore, e vicino a una radice doppia la precisione è minore. Il caso
di riferimento a piena precisione è verificato entro $10^{-19}$.

I valori attuali sotto la precisione dei decimali sono 0 (ogni valore attuale è arrotondato una
sola volta): a scale estreme, per esempio un flusso minimo lontano nel tempo a un tasso di prova
elevato, appiattiscono la funzione, quindi il tasso restituito è allora una radice dell'XNPV dei
valori attuali arrotondati, che l'XNPV esatto può mancare per l'entità dei termini arrotondati
a 0.

## Verificato con

- Esempio pubblicato: esempio della funzione `XIRR` di ECMA-376 / Excel, 0.373362535.
- Concorda con la funzione `XIRR` di Excel e LibreOffice e con `pyxirr.xirr`.
- Convenzioni di calcolo dei giorni: definizioni delle 2006 ISDA Definitions, sezione 4.16.

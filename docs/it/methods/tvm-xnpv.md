---
source: methods/tvm-xnpv.md
source_hash: f6ccb2ece7f0
---
# Valore attuale netto di flussi datati (`tvm.xnpv`)

Attualizza a una data di valutazione flussi di cassa che avvengono in date di calendario, come
un closing, una distribuzione o un earn-out. Il tempo di ciascun flusso è la sua frazione d'anno
dalla data di valutazione secondo la convenzione di calcolo dei giorni scelta, e il tasso è un
tasso annuo con capitalizzazione esplicita. Con i valori di default il risultato coincide con
quello della funzione `XNPV` dei fogli di calcolo.

Versione del metodo: 4. La versione 4 corregge la descrizione di `year_fraction` nello schema di
output: il rapporto esatto arrotondato una sola volta a un decimale, con al più 28 cifre decimali e
una mantissa di 96 bit, quindi meno cifre decimali oltre circa 7,92 anni; il suo passaggio di
explain "Net present value" scrive i valori attuali che somma, come `tvm.npv`, e il valore
attuale netto è la loro somma esatta arrotondata una sola volta (la regola dei totali): può
spostarsi nelle ultime cifre rispetto alla versione 3, che li sommava uno alla volta
in aritmetica decimale. Nessun campo di input o di output cambia.
La versione 3 divide ogni flusso per il suo fattore di capitalizzazione,
calcolato dalla frazione d'anno esatta della convenzione di calcolo dei giorni e arrotondato una
sola volta, invece di moltiplicarlo per un fattore di sconto arrotondato; i risultati possono
variare nelle ultime cifre, verso il valore esatto. Con capitalizzazione continua un flusso
lontano il cui valore attuale è sotto la precisione dei decimali vale 0 invece di generare un
errore. Un tasso appena superiore a $-m$ è accettato, un tasso la cui base $1 + r/m$ un decimale
non può contenere indica `/rate`, e un fattore di sconto oltre l'intervallo dei decimali è
`null`. La `year_fraction` riportata di un flusso con Actual/Actual (ISDA) a cavallo di più anni
è arrotondata una sola volta, come un unico razionale esatto, invece che come somma di due
frazioni arrotondate. La versione 2 modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

$$
XNPV = \sum_{j} CF_j \cdot DF(r, t_j),
\qquad t_j = \text{year fraction}(D_0, D_j)
$$

$$
DF(r, t) = \left(1 + \frac{r}{m}\right)^{-m t}
\qquad\text{or}\qquad
DF(r, t) = e^{-r t}\ \text{(continuous compounding)}
$$

dove $D_0$ è la data di valutazione, $D_j$ la data del flusso $j$, $m$ il numero di periodi di
capitalizzazione all'anno, e la frazione d'anno è calcolata come in
[`dates.year_fraction`](dates-year-fraction.md). Con i valori di default (Actual/365 (Fixed),
capitalizzazione annuale, valutazione alla data del primo flusso):

$$
XNPV = \sum_{j} \frac{CF_j}{(1 + r)^{(D_j - D_1)/365}}
$$

## Esempio

Tasso del 9%, cinque flussi dal 1° gennaio 2008 al 1° aprile 2009. Il valore pubblicato è
2086.65, arrotondato a due decimali.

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
r = fm.tvm.xnpv("0.09", flows)
assert round(r.xnpv, 2) == Decimal("2086.65")
assert abs(r.xnpv - Decimal("2086.64760203153662166361")) < Decimal("1e-15")
print(r.valuation_date)  # 2008-01-01, la data del primo flusso
print([d["pointer"] for d in r.defaults_applied])
# ['/valuation_date', '/day_count', '/compounding']

# Gli stessi flussi valutati sei mesi prima.
early = fm.tvm.xnpv("0.09", flows, valuation_date="2007-07-01")
assert abs(early.xnpv - Decimal("1997.93821626701985989269")) < Decimal("1e-15")
```

Le date sono stringhe ISO 8601 oppure oggetti `datetime.date`; i flussi possono essere in
qualsiasi ordine.

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `rate` | Tasso di attualizzazione annuo, frazione decimale (0.09 = 9%), espresso con la capitalizzazione `compounding` | obbligatorio |
| `cash_flows` | Flussi datati `{date, amount}`; gli importi negativi sono pagamenti, quelli positivi incassi | obbligatorio |
| `valuation_date` | Data alla quale è calcolato il valore; nessun flusso può precederla | data del primo flusso |
| `day_count` | `act_365_fixed`, `act_360`, `act_act_isda`, `thirty_360` oppure `thirty_e_360` | `act_365_fixed` |
| `compounding` | `annual`, `semi_annual`, `four_monthly` (3 all'anno), `quarterly`, `bimonthly` (ogni due mesi, 6 all'anno), `monthly` oppure `continuous` | `annual` |

Un valore predefinito applicato a un campo non fornito è elencato in `meta.defaults_applied` e
riportato per primo in `explain.conventions` (si veda
[tracciabilità del calcolo](../concepts/audit-trail.md)).

## Output

| Campo | Significato |
| --- | --- |
| `xnpv` | Valore attuale netto alla data di valutazione |
| `valuation_date` | La data di valutazione usata, fornita o di default |
| `flows` | Per ciascun flusso: `date`, `year_fraction` (anni dalla data di valutazione, il rapporto esatto arrotondato una sola volta a un decimale con al più 28 cifre decimali e una mantissa di 96 bit, quindi meno cifre decimali oltre circa 7,92 anni; il fattore di sconto e il valore attuale usano il rapporto esatto della convenzione di calcolo dei giorni, che `explain` riporta, per esempio `177 / 365`), `discount_factor`, `present_value` |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Calcolo dei giorni | cinque convenzioni, vedi [`dates.year_fraction`](dates-year-fraction.md) | Actual/365 (Fixed), il default dei fogli di calcolo ECMA-376 |
| Capitalizzazione | annuale, semestrale, quadrimestrale, trimestrale, ogni due mesi, mensile, continua | annuale, il default dei fogli di calcolo ECMA-376 |
| Data di valutazione | qualsiasi data non successiva al primo flusso | data del primo flusso |
| Valore attuale netto | la regola dei totali: la somma esatta dei valori attuali mostrati, arrotondata una sola volta, con le metà alla cifra pari; sommandoli in modo esatto e arrotondando una sola volta si ottengono le sue cifre | fissa (versione 4) |

Ogni convenzione è riportata indicando se è stata fornita o se è il default. ECMA-376 valuta
alla data del primo flusso elencato e rifiuta i flussi anteriori; il default alla data del
primo flusso dà lo stesso valore ogni volta che il foglio di calcolo accetta l'input.

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Un campo è mancante o sconosciuto, oppure una convenzione non è tra le opzioni elencate |
| `FM-E002` | `cash_flows` è vuoto |
| `FM-E003` | Il tasso per periodo di capitalizzazione, $r/m$, è pari o inferiore a −100%, cioè $r \le -m$, confrontato sul tasso così come fornito; il messaggio indica `/rate` e, con più di un periodo di capitalizzazione all'anno, il limite $-m$ |
| `FM-E008` | Su `/rate`, con `reason` `range` e `/compounding` in `pointers` quando fornito: il tasso è superiore a $-m$ ma la sua base $1 + r/m$ è sotto la precisione dei decimali (entro circa $m \times 10^{-28}$ da $-m$), oppure oltre l'intervallo dei decimali; `expected` indica il tasso accettato. Sul flusso, `/cash_flows/k/amount`, o su `/cash_flows` per la somma, con `/rate` in `pointers`: un valore attuale oltre l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$ |
| `FM-E009` | Una data è malformata, non esiste o è fuori dall'intervallo 1900-01-01 - 2199-12-31 |
| `FM-E010` | Un flusso ha una data anteriore alla data di valutazione |

## Valori non calcolati

Un fattore di sconto supera l'intervallo dei decimali quando la crescita per cui divide 1 è
inferiore a circa $1{,}26 \times 10^{-29}$ (un tasso vicino al suo limite su molti anni). Il
valore attuale del flusso è calcolato dal fattore esatto e restituito quando rientra
nell'intervallo. Il fattore è allora `null`, elencato in `diagnostics.not_computed` su
`/value/flows/k/discount_factor` con il codice di motivo `out_of_range` e
`inputs_to_change_pointers` `["/rate"]`, e una riga di `explain.conventions` conta i fattori
omessi.

## Explain

Ogni flusso ha tre passaggi: la sua frazione d'anno come rapporto esatto della convenzione di
calcolo dei giorni (`60 / 365`), il suo fattore di sconto e il suo valore attuale, per esempio
`2750 / (1 + 0.09)^(60 / 365)`, oppure `2750 / e^(0.09 × 60 / 365)` con capitalizzazione
continua. L'esponente è il rapporto esatto, non `year_fraction` arrotondato, quindi ricalcolare
un fattore dall'explain usa lo stesso input del motore. Un valore attuale sotto la precisione dei
decimali è 0, e il suo passaggio lo dichiara: con capitalizzazione continua a un tasso di 10, un
flusso dieci anni dopo la data di valutazione vale 0. Il passaggio "Net present value" scrive i
valori attuali che somma, nell'ordine dei flussi, un pagamento dopo il primo flusso come
sottrazione: al 10%, −1000 il 1° gennaio 2024, 300 il 1° gennaio 2025, −50 il 1° luglio 2025 e
800 il 1° gennaio 2026 danno
`-1000 + 272.65606644806214710081159459 − 43.344867420469736865782250032 +
660.98440351045368994136144144`.

## Precisione

Ogni valore attuale e ogni fattore di sconto è calcolato dalla frazione d'anno esatta e
arrotondato una sola volta ([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)):

- un flusso a un numero intero di periodi di capitalizzazione (una frazione d'anno per $m$ che è
  un numero intero) ottiene il valore correttamente arrotondato, al massimo mezza unità della sua
  ultima cifra dal valore esatto;
- un flusso a una frazione di periodo di capitalizzazione, o con capitalizzazione continua,
  ottiene un valore entro un'unità della sua ultima cifra (una potenza frazionaria o un
  esponenziale, calcolati a 256 bit con un numero fisso di termini).

Il totale è la somma esatta dei valori attuali mostrati, arrotondata una sola volta (la regola
dei totali): −1000, 1, 1, 1 al 1° gennaio dal 2025 al 2028 al 10% danno
−997.5131480090157776108189331, il valore di `tvm.npv`. Misure contro un riferimento
indipendente a 50
cifre su campioni con seme fisso: 300 valori attuali a tempi frazionari (da 1 a 12 periodi di
capitalizzazione all'anno, da 1 giorno a 40 anni, tassi da −0,5 a 1), 250 con capitalizzazione
continua e 400 fattori di sconto tra 0,1 e 10 sono tutti entro mezza unità della loro ultima
cifra.

## Verificato con

- Esempio pubblicato: esempio della funzione `XNPV` di ECMA-376 / Excel, 2086.65.
- Casi di riferimento in `tests/golden/tvm.xnpv/` da un calcolo indipendente a 50 cifre
  (`scripts/reference_time.py`), compresi gli stessi flussi attualizzati con capitalizzazione
  `four_monthly`.
- Concorda con la funzione `XNPV` di Excel e LibreOffice e con `pyxirr.xnpv`.
- Convenzioni di calcolo dei giorni: definizioni delle 2006 ISDA Definitions, sezione 4.16.

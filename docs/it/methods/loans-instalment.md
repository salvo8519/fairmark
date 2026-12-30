---
source: methods/loans-instalment.md
source_hash: 8eb80fa991b2
---
# Rata di un finanziamento (`loans.instalment`)

Restituisce la rata costante di un finanziamento a partire dal capitale, dal tasso, dal numero
delle rate e dal momento di pagamento, con un balloon facoltativo rimborsato insieme all'ultima
rata, in uno di due regimi indicati per nome: `contractual`, la rata arrotondata all'unità di
valuta che si indica, oppure `analytical`, la rata a un'unica scala comune derivata dal capitale.
Si usa per inserire un nuovo debito bancario in un business plan o per verificare la rata
indicata da un finanziatore.

Versione del metodo: 6. La versione 6 (SPEC-0009, emendamento B) richiede `regime`, senza valore
predefinito, e lo restituisce con `scale`, i decimali della rata (di ogni importo in regime
`analytical`); vedi
[Regimi](#regimi). Un input della versione 5 con `rounding` dà gli stessi valori in regime
`contractual`; uno senza `rounding` è `analytical`, con la rata arrotondata una sola volta alla
scala invece che a 28 cifre significative. Un tasso periodico negativo aggiunge l'avvertenza
`FM-W024`. Vedi la [guida alla
migrazione](../reference/migration.md#regimi-dei-finanziamenti-contrattuale-e-analitico). La
versione 5 calcola il totale pagato n × A + B, dalla rata restituita,
ciascuno in modo esatto e arrotondato una sola volta (issue #561; vedi la [guida alla
migrazione](../reference/migration.md#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)). La
versione 4 calcola la rata come un unico numero razionale esatto, $(P (1 + i)^n - B)\,i / ((1 + i)^n
- 1)$ (diviso per $1 + i$ con rate anticipate; $(P - B) / n$ con un tasso pari a zero), e la
arrotonda una sola volta: a un decimale e, quando `rounding` è fornito, ai decimali scelti. La
versione 3 divideva il capitale finanziato per il fattore di rendita arrotondato, e arrotondava di
nuovo quel quoziente a 28 cifre. La rata può quindi variare nella sua ultima cifra, e una rata
arrotondata di un'unità dell'ultima cifra scelta quando il suo valore esatto è vicino a una metà
(per esempio 1,0099999999999999999999999999 in 2 rate a tasso zero, arrotondata half up al
centesimo: 0,50, dove la versione 3 dava 0,51).

La versione 3 calcola il fattore di rendita, il valore attuale del balloon
e, nella forma (a), la conversione del tasso ciascuno in modo esatto e arrotondato una sola
volta: la rata può variare nelle ultime cifre, verso il valore esatto, in particolare con tassi
negativi. Un tasso periodico così vicino a −100% che il fattore di rendita o il valore attuale del
balloon non possono essere rappresentati è rifiutato con `FM-E008` sul campo del tasso (vedi
[Errori](#errori)); la versione 2 restituiva un `FM-E008` senza campo, oppure un errore interno.
La versione 2 modifica il contratto, non i numeri: `null` è letto come
non fornito, le stringhe decimali seguono la grammatica dei numeri pubblicata nello schema di
input e lo schema contrassegna i campi di importo con `x-fairmark-unit`. Vedi la [migrazione
dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

Con il tasso periodico $i$, il numero delle rate $n$, il capitale $P$ e il balloon $B$ (pagato
alla fine del periodo $n$), la rata $A$ rende il valore attuale delle rate e del balloon pari al
capitale:

$$
A_{\text{posticipata}} = \frac{\left(P - B\,(1 + i)^{-n}\right) i}{1 - (1 + i)^{-n}}
\qquad
A_{\text{anticipata}} = \frac{A_{\text{posticipata}}}{1 + i}
\qquad
A = \frac{P - B}{n} \text{ quando } i = 0
$$

Il motore calcola $A$ come un unico razionale esatto, $(P (1 + i)^n - B)\,i / ((1 + i)^n - 1)$,
diviso per $1 + i$ con rate anticipate (il balloon è pagato a $t = n$ per entrambi i momenti di
pagamento), e lo arrotonda una sola volta alla griglia del regime: i decimali di `rounding` in
regime `contractual`, la scala $s$ in regime `analytical`. L'explain mostra la rata arrotondata
una sola volta a un decimale, con i suoi numeri, e il valore attuale del balloon `B / (1 + i)^n`
e il fattore di rendita di [`tvm.annuity`](tvm-annuity.md), valori arrotondati che non entrano
nella rata.

## Regimi

I tre metodi dei finanziamenti offrono due regimi, indicati nell'input e nel risultato, perché
gli importi che un mutuatario paga non si confondano mai con gli importi di un modello:

- **`contractual`** (regime contrattuale): ogni importo è arrotondato all'unità di valuta
  indicata in `rounding`, con i suoi `decimal_places` $d$ (da 0 a 6) e la sua `mode` (`half_up`
  o `half_even`). La rata è la rata esatta arrotondata una sola volta a $d$ decimali. Nei testi
  letti per questo metodo (direttiva 2014/17/UE, direttiva 2008/48/CE allegato I, IFRS 9, OIC 15,
  OIC 19) nessuna regola prescrive come arrotondare gli importi di un piano; i decimali e la
  modalità sono un input, come suggerisce l'unità minore ISO 4217 di ogni valuta, e sono
  riportati. Allineato alle convenzioni sui finanziamenti del Working Group on Sterling
  Risk-Free Reference Rates (importi arrotondati a due decimali).
- **`analytical`** (regime analitico): nessuna unità di valuta. Ogni importo è arrotondato una
  sola volta, `half_even`, a un'unica scala $s$ derivata dal capitale, dal tasso e dal numero
  delle rate prima di calcolare qualsiasi importo, così che ogni identità di riga e la somma
  delle quote capitale di un piano valgano esattamente. Allineato al Financial Modelling Code
  dell'ICAEW (08/2024), che raccomanda di tenere i calcoli non arrotondati e di arrotondare solo
  i risultati finali; è il regime con cui confrontare un modello in un foglio di calcolo.

La scala del regime analitico (SPEC-0009 R40), con $w = i/(1 + i)$ il tasso di sconto di un
periodo:

$$
X = n \, P \, \max\big(1 + \max(i, 0),\ |w|\big), \qquad
q = \text{cifre della parte intera di } X \ (0 \text{ sotto } 1), \qquad
s_0 = \max(0,\ 28 - q), \qquad
s = \max\big(s_0,\ \text{decimali}(P),\ \text{decimali}(B)\big)
$$

$X$ limita ogni importo del risultato, così che ogni importo, totali compresi, sia tenuto in
modo esatto all'unica scala $s$. 1000 al 10% su 3 periodi dà $X = 3300$, $q = 4$, $s = 24$;
150.000 allo 0,5% su 360 periodi $X = 54{.}270{.}000$, $s = 20$; 1000 al −60% su 3 periodi, dove
$|w| = 1{,}5$, $X = 4500$, $s = 24$. Limiti: quando $X$ raggiunge $10^{27}$ la scala è 0, quindi
il regime analitico arrotonda ogni importo alle unità, in modo più grossolano di un'unità di
valuta in centesimi, e il suo nome descrive allora il metodo di calcolo, non la precisione;
quando il capitale o il balloon hanno più decimali di $s_0$ innalzano $s$, il limite non è
garantito, e un importo oltre l'intervallo dei decimali è `FM-E008`, il cui `fix` indica
quell'importo e i suoi decimali.

Il risultato riporta, in `explain.conventions`, il regime a parole, la scala e come è stata
derivata ($X$, $q$, $s_0$ e i decimali che l'hanno innalzata, anche come passaggio "Scale of the
analytical regime, s"), e l'ordine di calcolo di un piano: prima gli interessi di ogni periodo
sul debito residuo iniziale, arrotondati una sola volta; la quota capitale per differenza; il
debito residuo finale per differenza; l'ultima quota capitale rimborsa il debito residuo
iniziale (l'ordine che la Corte di Cassazione, Sezioni Unite, n. 15130 del 29.5.2024, paragrafo
9, descrive per il piano alla francese, come citata da Carlomagno in Giustizia Insieme). Nessun
testo del risultato afferma che un regime sia conforme a una legge, a un principio o alla
prassi di una banca.

Con un tasso periodico negativo il risultato è calcolato così come fornito, con l'avvertenza
`FM-W024`. La rata e i totali conservano le loro definizioni; il totale degli interessi è
inferiore a zero; un valore attuale a quel tasso pesa gli importi successivi più di quelli
precedenti.

Le garanzie, una per una, con un tasso negativo:

- la rata è il razionale esatto arrotondato una sola volta alla griglia del regime: vale;
- i totali sono somme esatte arrotondate una sola volta: vale;
- il totale degli interessi è pari a zero o superiore: non vale, è inferiore a zero;
- la rata fornita di nuovo a [`loans.number_of_instalments`](loans-number-of-instalments.md)
  nello stesso regime restituisce $n$, oppure $n + 1$ con `FM-W025`, oppure un numero con
  `FM-W022`: vale;
- il valore attuale dei pagamenti al tasso periodico è pari al capitale entro un limite piccolo:
  non vale oltre $(1 + i)^{-n} = 10^{10}$, perché i fattori di sconto maggiori di 1 amplificano
  l'arrotondamento della rata.

### Il tasso periodico

Il tasso si indica in una sola di due forme:

- **Forma (a)**: un tasso annuo nominale (TAN) `rate` con la sua capitalizzazione
  `compounding` e la periodicità della rata `payment_frequency` ($p$ rate all'anno). Il tasso
  periodico è il tasso per periodo di pagamento del tasso equivalente con capitalizzazione pari
  alla periodicità della rata (come lo calcola [`rates.convert`](rates-convert.md)),
  un'espressione esatta del tasso fornito arrotondata una sola volta. Quando la capitalizzazione
  coincide con la periodicità della rata è semplicemente `rate` / $p$: il 6% con
  capitalizzazione mensile e rate mensili dà lo 0,5% al mese. Quando la frequenza di
  capitalizzazione $m$ è un multiplo intero della periodicità della rata ($k = m / p$ periodi di
  capitalizzazione in un periodo di pagamento), il tasso periodico è $(1 + r/m)^{k} - 1$,
  calcolato in questa forma: il 5% con capitalizzazione trimestrale e rate semestrali dà
  $(1 + 0.05/4)^2 - 1 = 0.02515625$. Altrimenti è $(1 + r/m)^{m/p} - 1$, o $e^{r/p} - 1$ per la
  capitalizzazione continua, mai il tasso annuo equivalente diviso $p$ e mai un tasso ricavato
  dalla crescita su un anno così come arrotondata (issue #561): 1000 al −64,5 a
  capitalizzazione continua con rate mensili hanno il tasso periodico
  $e^{-64.5/12} - 1 = -0.9953690812664667539073125737$. Un tasso periodico sotto la precisione dei
  decimali, per un tasso entro circa $p \times 10^{-28} / 2$ da zero, vale 0, il suo limite, e il
  suo passaggio lo dichiara:
  `Periodic rate (below the decimal precision (10^-28), taken as 0, its limit)`. Il
  finanziamento si calcola allora con la forma limite del tasso zero.
- **Forma (b)**: un `periodic_rate`, il tasso per periodo di pagamento, come lo accetta
  [`tvm.annuity`](tvm-annuity.md).

Non esiste una capitalizzazione predefinita: un tasso annuo nominale senza capitalizzazione
non ha significato.

## Esempio

L'esempio svolto di ECMA-376 (10.000 all'8% annuo, capitalizzazione mensile e rate mensili,
10 rate) e un finanziamento decennale con un balloon di 50.000, con la rata arrotondata al
centesimo:

```python
from decimal import Decimal

import fairmark as fm

monthly = {"rate": "0.08", "compounding": "monthly", "payment_frequency": "monthly"}
arrears = fm.loans.instalment(10000, 10, timing="ordinary", regime="analytical", **monthly)
advance = fm.loans.instalment(10000, 10, timing="due", regime="analytical", **monthly)
assert arrears.value["scale"] == 22  # X = 10 x 10000 x (1 + 0.08 / 12), q = 6
assert arrears.instalment == Decimal("1037.0320893591521756520948")
assert round(advance.instalment, 2) == Decimal("1030.16")

balloon = fm.loans.instalment(
    250000, 120, rate="0.054", compounding="monthly", payment_frequency="monthly",
    timing="ordinary", balloon_amount=50000, regime="contractual",
    decimal_places=2, rounding_mode="half_up",
)
assert balloon.instalment == Decimal("2385.63")
assert balloon.total_paid == Decimal("336275.60")  # 120 x 2385.63 + 50000
assert any(c.startswith("contractual: the instalment rounded to 2") for c in balloon.conventions)

# Lo stesso finanziamento con il tasso periodico indicato direttamente (forma b).
same = fm.loans.instalment(20000, 36, periodic_rate="0.005", timing="ordinary", regime="analytical")
again = fm.loans.instalment(20000, 36, rate="0.06", compounding="monthly",
                            payment_frequency="monthly", timing="ordinary", regime="analytical")
assert same.instalment == again.instalment
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `principal` | Capitale finanziato, in unità di valuta, maggiore di 0 | obbligatorio |
| `rate` | Tasso annuo nominale, frazione decimale (forma a) | una forma di tasso obbligatoria |
| `compounding` | Capitalizzazione di `rate`: `annual`, `semi_annual`, `four_monthly`, `quarterly`, `bimonthly`, `monthly`, `continuous` (forma a) | obbligatorio con `rate` |
| `payment_frequency` | Rate all'anno: `annual` (1), `semi_annual` (2), `four_monthly` (3, ogni quattro mesi), `quarterly` (4), `bimonthly` (6, ogni due mesi, non due volte al mese), `monthly` (12) (forma a) | obbligatorio con `rate` |
| `periodic_rate` | Tasso per periodo di pagamento, frazione decimale, maggiore di −1 (forma b) | una forma di tasso obbligatoria |
| `number_of_instalments` | Da 1 a 10000 | obbligatorio |
| `timing` | `ordinary` (rata posticipata) o `due` (rata anticipata) | obbligatorio |
| `balloon_amount` | Rimborsato alla fine dell'ultimo periodo, $t = n$, oltre le rate, per entrambi i momenti di pagamento, $0 \le B < P$ | `0` |
| `regime` | `contractual` o `analytical` ([Regimi](#regimi)) | obbligatorio, senza default |
| `rounding` | `decimal_places` (da 0 a 6) e `mode` (`half_up` o `half_even`), entrambi obbligatori | obbligatorio in regime `contractual`, rifiutato in regime `analytical` |

## Output

| Campo | Significato |
| --- | --- |
| `instalment` | Rata costante, arrotondata una sola volta alla griglia del regime |
| `periodic_rate` | Tasso per periodo di pagamento utilizzato |
| `total_paid` | $n \times A + B$, con la rata restituita |
| `total_interest` | Totale pagato meno il capitale |
| `regime` | Il regime utilizzato |
| `scale` | In regime `contractual`, $d$, i decimali della rata (un balloon fornito con più decimali, e i totali che lo comprendono, conservano quei decimali); in regime `analytical`, $s$, i decimali di ogni importo |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Forma del tasso | (a) tasso annuo con capitalizzazione e periodicità della rata, oppure (b) tasso periodico | esattamente una, obbligatoria |
| Tasso periodico (forma a) | tasso per periodo di pagamento del tasso equivalente con capitalizzazione pari alla periodicità della rata, un'espressione esatta del tasso fornito arrotondata una sola volta: $(1 + r/m)^{k} - 1$, `rate` / $p$, $(1 + r/m)^{m/p} - 1$ o $e^{r/p} - 1$ | fissa |
| Momento di pagamento | `ordinary`: rata $k$ alla fine del periodo $k$; `due`: all'inizio | nessuno: va scelto |
| Balloon | pagato a $t = n$: con l'ultima rata posticipata, un periodo dopo l'ultima rata anticipata | 0, riportato come default |
| Regime | `contractual`: da 0 a 6 decimali con `half_up` (la metà si arrotonda per eccesso in valore assoluto) o `half_even` (la metà si arrotonda alla cifra pari); `analytical`: la scala $s$, `half_even`; applicato una sola volta alla rata esatta | obbligatorio |
| Scala | $X$, $q$, $s_0$ e i decimali che hanno innalzato $s$, anche come passaggio | derivata, riportata |
| Tasso zero | forma limite $(P - B) / n$, mostrata come passaggio separato | applicata quando $i = 0$ |
| Aritmetica | la rata è un unico razionale esatto arrotondato una sola volta; il fattore di rendita e il valore attuale del balloon mostrati (e nella forma (a) la conversione del tasso) sono ciascuno calcolati in modo esatto e arrotondati una sola volta a un decimale, con le metà alla cifra pari | fissa, riportata |
| Formule chiuse e totali | ciascuno calcolato in modo esatto dai valori che il suo passaggio scrive e arrotondato una sola volta, con le metà alla cifra pari (issue #561) | fissa |

Con l'arrotondamento, l'ultima rata di un piano effettivo differisce dalle altre per
l'arrotondamento accumulato: [`loans.amortisation_schedule`](loans-amortisation-schedule.md)
calcola questo conguaglio finale. Qui `total_paid` usa la rata arrotondata per ogni
periodo.

## Avvertenze

| Codice | Quando |
| --- | --- |
| `FM-W024` | Il tasso periodico è inferiore a zero: gli interessi sono negativi, quindi il totale degli interessi è inferiore a zero, e un valore attuale a quel tasso pesa gli importi successivi più di quelli precedenti; il risultato è calcolato così come fornito |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Capitale pari a 0 o negativo, `number_of_instalments` pari a 0 o superiore a 10000, entrambe le forme di tasso, nessuna, forma (a) incompleta, `regime` mancante o sconosciuto, `rounding` mancante in regime `contractual` o fornito in regime `analytical`, `decimal_places` superiore a 6, arrotondamento senza modalità, oppure un campo mancante o sconosciuto |
| `FM-E003` | `periodic_rate` è pari o inferiore a −100%, oppure `rate` è pari o inferiore a −100% per periodo di capitalizzazione ($r \le -m$, confrontato sul tasso così come fornito); il messaggio indica il campo, `/periodic_rate` o `/rate` |
| `FM-E020` | Il balloon è negativo o non inferiore al capitale |
| `FM-E008` | Con `reason` `range`, un campo da modificare e un `fix` che indica ogni campo, in quattro casi. (1) La rata costante non può essere rappresentata: il tasso periodico è così vicino a −100% che il fattore di rendita supera l'intervallo dei decimali, circa $7{,}9 \times 10^{28}$ (per esempio un tasso continuo di −65 nella forma (a), il cui tasso periodico è −0.9999999999999999999999999999). L'errore è sul campo del tasso fornito (`/rate` o `/periodic_rate`), con `/compounding` e `/payment_frequency` nella forma (a) e `/number_of_instalments` in `pointers`, ed `expected` "a periodic rate whose annuity factor is at most about 7.9 × 10^28". (2) Il valore attuale del balloon supera l'intervallo dei decimali: la stessa segnalazione con `/balloon_amount` per ultimo in `pointers`. (3) Nella forma (a), il tasso fornito non può essere convertito: la sua base $1 + r/m$ o la sua crescita su un anno è sotto la precisione dei decimali o oltre l'intervallo, come in [`rates.convert`](rates-convert.md#errori) (un tasso continuo di −66 o −100). (4) Una rata o un totale oltre l'intervallo, su `/principal`, con i campi del tasso, `/number_of_instalments` e `/balloon_amount` quando forniti. La rata non è mai restituita pari a 0 |

```python
import fairmark as fm

try:
    fm.loans.instalment(1000, 5, rate="-65", compounding="continuous",
                        payment_frequency="annual", timing="ordinary", regime="analytical")
except fm.FairmarkError as error:
    print(error.code, error.pointer)  # FM-E008 /rate
    print(error.pointers)  # ['/rate', '/compounding', '/payment_frequency', '/number_of_instalments']
```

Un agente legge `pointer` e `pointers` per sapere quale input modificare, e `fix` per spiegare la
modifica all'analista: aumentare il tasso periodico o ridurre il numero delle rate.

## Precisione

La rata è il valore correttamente arrotondato della sua espressione esatta, al massimo mezza unità
della sua ultima cifra dal valore esatto ([precisione dei valori
calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)); lo sono anche il fattore di
rendita e il valore attuale del balloon mostrati nell'explain, che non entrano nel calcolo della
rata. È calcolata a una larghezza fissa di 256 bit con un limite dimostrato del suo errore, e in
modo esatto solo quando quel limite non può decidere l'arrotondamento (ADR 0019): il risultato è in
ogni caso quello esatto. Misurato con una build di release su 150.000 a un tasso periodico di 28
decimali, una valutazione compreso l'avvio del processo: circa 4 ms a 360, 1.000 e 10.000 periodi
per `loans.instalment` (come prima della versione 4; circa 0,9 s a 10.000 periodi con il solo
calcolo esatto), e 8 ms, 11 ms e 71 ms per un piano alla francese nella versione 5 di
`loans.amortisation_schedule`, che tiene anche in modo esatto la somma delle quote capitale
(misurato il 2026-12-27; 7 ms, 10 ms e 80 ms nella sua versione 4 e 8 ms, 13 ms e 98 ms nella sua
versione 3, ciascuno sulla macchina della propria misura). Il costo vale per ogni valutazione,
quindi si moltiplica per le valutazioni di `analysis.goal_seek`, `analysis.sensitivity`,
`analysis.scenarios` e `analysis.tornado`.

Nella forma (a), quando la
frequenza di capitalizzazione è un multiplo intero della periodicità della rata, il tasso
periodico $(1 + r/m)^{k} - 1$ è calcolato in modo esatto dal tasso fornito e arrotondato una sola
volta: il valore correttamente arrotondato. Quando altrimenti la capitalizzazione è diversa
dalla periodicità della rata, il tasso periodico $(1 + r/m)^{m/p} - 1$ o $e^{r/p} - 1$ è una
potenza o un esponenziale della base esatta calcolati a 256 bit e arrotondati una sola volta,
entro un'unità della sua ultima cifra. I casi di riferimento sono
verificati a $10^{-20}$ rispetto a un riferimento indipendente a 50 cifre. Quando
$(1 + i)^{-n}$ nel fattore di rendita scende sotto la precisione dei decimali, il suo passaggio
mostra 0 e lo dichiara, e il fattore è calcolato dalla potenza esatta.

## Verificato con

- Casi di riferimento dell'emendamento B: la rata analitica di 1000 al 10% su 3 periodi per
  entrambi i momenti di pagamento e la rata contrattuale anticipata con un balloon a $t = n$,
  dal riferimento a razionali esatti di `scripts/reference_loans.py` e dalle derivazioni a mano
  della specifica.
- Casi di riferimento in `tests/golden/loans.instalment/`: l'esempio svolto di ECMA-376 della
  rata di un finanziamento (posticipata e anticipata) e un riferimento indipendente a 50 cifre
  (`scripts/reference_loans.py`), compresi pagamenti ogni due mesi nella forma (a), uguali al
  tasso periodale equivalente nella forma (b).
- La funzione della rata di un finanziamento di `numpy_financial` su finanziamenti casuali, per
  entrambi i momenti di pagamento, con il balloon come valore futuro.

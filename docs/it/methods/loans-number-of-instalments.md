---
source: methods/loans-number-of-instalments.md
source_hash: 6b73e2370c87
---
# Numero delle rate (`loans.number_of_instalments`)

Restituisce quante rate di un importo dato rimborsano un finanziamento: il numero esatto di
periodi, il numero intero delle rate e l'importo dell'ultima rata, che porta il debito
residuo esattamente a zero. Si usa quando il debitore può sostenere una certa rata e la
domanda è quanto dura il finanziamento.

Versione del metodo: 4. La versione 4 calcola il numero esatto di periodi dalla quota esatta
della rata che resta dopo gli interessi, senza arrotondare prima alcun quoziente, e tiene in modo
esatto ogni importo dovuto della ricorrenza del debito residuo, quindi la rata finale è
l'importo dovuto esatto arrotondato una sola volta. Con essa il numero delle rate può cambiare:
20.000 al 5% per periodo rimborsati con rate di 1000,0000235424873127452507414 richiedono 360
rate, l'ultima di 1000,0000235424873127106412629, dove la versione 3, che arrotondava ogni
importo dovuto, dava 361 rate con un'ultima rata di circa $10^{-15}$. `FM-E021` è deciso sulla
condizione esatta della ricorrenza del debito residuo (issue #561; vedi la [guida alla
migrazione](../reference/migration.md#ogni-valore-mostrato-esatto-e-arrotondato-una-sola-volta)).
Dalle decisioni del maintainer del 2026-12-28 il numero delle rate è deciso senza tolleranza, dal
primo importo dovuto esatto, e un residuo entro l'effetto degli arrotondamenti degli input è
aggiunto alla rata finale, il conguaglio finale della prassi; un finanziamento il cui numero di
rate dipende dall'ultima cifra della rata riporta l'avvertenza `FM-W022`. La
versione 3 calcola ogni rapporto $\ln(1 + x)/x$ con il logaritmo dell'unica implementazione del
motore, a 256 bit e arrotondato una sola volta, invece di una serie sui decimali, e con rata
anticipata divide il capitale per $1 + i$ in modo esatto, arrotondato una sola volta: il numero
esatto di periodi può variare nelle ultime cifre, verso il valore esatto. Un tasso della forma (a)
che non può essere convertito indica il tasso, e il capitale un periodo prima della prima rata oltre
l'intervallo dei decimali indica gli input da modificare. La versione 2 modifica il contratto, non i
numeri: `null` è letto come non fornito, le stringhe decimali seguono la grammatica dei numeri
pubblicata nello schema di input e lo schema contrassegna i campi di importo con `x-fairmark-unit`.
Vedi la [migrazione dalla 0.1.0-alpha.1](../reference/migration.md).

## Formula

Con il tasso periodico $i$, il capitale $P$ e la rata $A$:

$$
n^* = \frac{-\ln\left(1 - \dfrac{i\,P'}{A}\right)}{\ln(1 + i)}
\qquad
P' =
\begin{cases}
P & \text{rata posticipata} \\
P / (1 + i) & \text{rata anticipata}
\end{cases}
\qquad
n^* = \frac{P}{A} \text{ quando } i = 0
$$

Il numero delle rate viene dalla ricorrenza del debito residuo, l'importo dovuto alla data di
pagamento di ogni rata, tenuto in modo esatto:

$$
b_1 = P\,(1 + i) \text{ (posticipata) oppure } P \text{ (anticipata)}, \qquad
b_k = (b_{k-1} - A)(1 + i)
$$

La ricerca parte da $\lceil n^* \rceil$ e trova la prima rata $N + 1$ il cui importo dovuto non
supera $A$, senza tolleranza. Dopo $N$ rate piene resta il residuo $r = b_N - A$. È aggiunto
alla rata finale, che è allora la rata $N$, pari a $A + r = b_N$, quando non supera il massimo
effetto $B$ degli arrotondamenti fatti prima della ricorrenza (il conguaglio finale);
altrimenti le rate sono $N + 1$ e l'ultima è $b_{N+1} \le A$. Con $u = 1 + i$, $m = N$ con rata
posticipata e $N - 1$ con rata anticipata e $s_N(x) = (x^N - 1)/(x - 1)$:

$$
B = h_A\,s_N(u) + P\big((u + h)^m - u^m\big) + (A + h_A)\big(s_N(u + h) - s_N(u)\big)
$$

$h_A$ è metà di un'unità dell'ultima cifra decimale della rata come fornita. $h$ limita
l'arrotondamento del tasso periodico: 0 per un tasso fornito; per un tasso convertito metà di
un'unità della sua ultima cifra, più un'unità dell'ultima cifra di un tasso nominale ottenuto
da una potenza frazionaria divisa per il numero di rate all'anno. $B$ è un limite superiore, non
una stima: il residuo della rata che rimborsa esattamente il finanziamento è zero, e $x^m$ e
$s_N(x)$ sono crescenti e convesse per $x > 0$, quindi nessuna rata e nessun tasso entro quegli
arrotondamenti possono spostare il residuo di più (SPEC-0009 R36 punto 7). Quando $2(u + h)\,B$
non è inferiore ad $A - h_A$ il numero delle rate dipende dall'ultima cifra della rata: non si
aggiunge nulla, il risultato è $N + 1$ e $b_{N+1}$, e l'avvertenza `FM-W022` lo dichiara. Sotto
quella soglia una rata di [`loans.instalment`](loans-instalment.md), arrotondata a qualsiasi
numero di decimali, restituisce il suo numero di rate.

Il tasso periodico si ricava come in [`loans.instalment`](loans-instalment.md): un tasso annuo
nominale con capitalizzazione e periodicità della rata, oppure un tasso periodico.

## Esempio

Un finanziamento di 3.000 al 2% trimestrale rimborsato con rate trimestrali di 800 richiede
quattro rate, l'ultima inferiore alle altre:

```python
from decimal import Decimal

import fairmark as fm

term = fm.loans.number_of_instalments(3000, 800, periodic_rate="0.02", timing="ordinary")
assert term.number_of_instalments == 4
assert term.final_instalment == Decimal("750.01008")  # (((3000 x 1.02 - 800) x 1.02 - 800) x 1.02 - 800) x 1.02
assert abs(term.exact_number_of_periods - Decimal("3.936929191448856778307291")) < Decimal("1e-20")

# Rate mensili anticipate di 500, tasso annuo effettivo del 7%.
advance = fm.loans.number_of_instalments(
    15000, 500, rate="0.07", compounding="annual", payment_frequency="monthly", timing="due"
)
assert advance.number_of_instalments == 33
```

## Input

| Campo | Significato | Default |
| --- | --- | --- |
| `principal` | Capitale finanziato, in unità di valuta, maggiore di 0 | obbligatorio |
| `rate`, `compounding`, `payment_frequency` | Tasso annuo nominale con la sua capitalizzazione e il numero di rate all'anno (forma a); i valori sono quelli di [`loans.instalment`](loans-instalment.md), compresi `four_monthly` (3 all'anno) e `bimonthly` (6 all'anno) | una forma di tasso obbligatoria |
| `periodic_rate` | Tasso per periodo di pagamento, frazione decimale, maggiore di −1 (forma b) | una forma di tasso obbligatoria |
| `instalment` | Rata costante, in unità di valuta | obbligatorio |
| `timing` | `ordinary` (rata posticipata) o `due` (rata anticipata) | obbligatorio |

Questa versione del metodo non accetta un balloon.

## Output

| Campo | Significato |
| --- | --- |
| `periodic_rate` | Tasso per periodo di pagamento utilizzato |
| `exact_number_of_periods` | $n^*$ |
| `number_of_instalments` | $N$, da 1 a 10000: di solito $\lceil n^* \rceil$, deciso dalla ricorrenza |
| `final_instalment` | Importo dell'ultima rata, che porta il debito residuo a zero: l'importo dovuto alla sua data di pagamento, la rata più il residuo quando si applica il conguaglio finale |

## Convenzioni (esplicite, riportate in `explain.conventions`)

| Convenzione | Opzioni | Default |
| --- | --- | --- |
| Forma del tasso | (a) tasso annuo con capitalizzazione e periodicità della rata, oppure (b) tasso periodico | esattamente una, obbligatoria |
| Momento di pagamento | `ordinary`, `due` | nessuno: va scelto |
| Numero delle rate | la prima rata il cui importo dovuto, tenuto in modo esatto dal $b_1$ esatto, non supera $A$, senza tolleranza; la ricerca parte da $\lceil n^* \rceil$ | fissa |
| Conguaglio finale | un residuo dopo l'ultima rata piena che non supera il limite $B$ degli arrotondamenti prima della ricorrenza è aggiunto alla rata finale; il passaggio "Rounding bound after instalment N" riporta $B$ e il passaggio "Residual added to the final instalment" il residuo | fissa, riportata |
| Ultima rata | importo dovuto alla sua data di pagamento, debito residuo esattamente zero: la rata più il residuo quando si applica il conguaglio finale, altrimenti al massimo $A$ | fissa |
| Tasso zero | $n^* = P / A$, mostrato come passaggio separato | applicato quando $i = 0$ |
| Formule chiuse e totali | ciascuno calcolato in modo esatto dai valori che il suo passaggio scrive e arrotondato una sola volta, con le metà alla cifra pari (issue #561) | fissa |

Il conguaglio finale esiste perché una rata calcolata da [`loans.instalment`](loans-instalment.md)
e arrotondata a qualsiasi numero di decimali restituisca il proprio numero di rate, invece di una
rata in più pari a una frazione di centesimo: 10.000 all'8% con capitalizzazione mensile
rimborsati con la rata di ECMA-376 1037,032089359152175652094829 richiedono 10 rate, l'ultima di
1037,0320893591521756520948343. Non è una tolleranza: il residuo è confrontato con il massimo
effetto che gli arrotondamenti degli input possono avere.

## Avvertenze

| Codice | Quando |
| --- | --- |
| `FM-W022` | Il numero delle rate dipende dall'ultima cifra della rata: $2(u + h)\,B$ non è inferiore ad $A - h_A$ (una rata che supera appena gli interessi, oppure fornita con pochi decimali su un orizzonte lungo, per esempio 250.000,37 allo 0,4% su 5000 periodi con una rata di 8 decimali, oppure 1000 al −5% rimborsati con rate di $10^{-28}$). Non si aggiunge nulla alla rata finale; fornisci la rata con più cifre |

## Errori

| Codice | Quando |
| --- | --- |
| `FM-E001` | Capitale pari a 0 o negativo, più di 10000 rate necessarie, forma di tasso incompleta o doppia, un campo `balloon_amount`, oppure un campo mancante o sconosciuto |
| `FM-E003` | `periodic_rate` è pari o inferiore a −100%, oppure `rate` è pari o inferiore a −100% per periodo di capitalizzazione ($r \le -m$, confrontato sul tasso così come fornito); il messaggio indica il campo, `/periodic_rate` o `/rate` |
| `FM-E021` | La rata è pari a 0 o negativa, oppure non supera $i\,b_1/(1 + i)$, la quota interessi del primo periodo, dove $b_1$ è il primo importo dovuto ($P(1 + i)$ con rata posticipata, tenuto in modo esatto, quindi l'importo è $i\,P$; $P$ con rata anticipata), qualunque sia il segno del tasso: gli importi dovuti non scendono mai. Il confronto è esatto. Il messaggio e la correzione riportano quell'importo, calcolato in modo esatto e arrotondato verso zero, quindi un'unità in più della sua ultima cifra è accettata |
| `FM-E008` | Con `reason` `range`: un tasso della forma (a) che non può essere convertito, su `/rate`, come in [`rates.convert`](rates-convert.md#errori); il primo importo dovuto con rata posticipata, $P(1 + i)$, o l'importo che la rata deve superare, $i\,b_1/(1 + i)$, oltre l'intervallo dei decimali, su `/principal`, con i campi del tasso e `/timing` in `pointers`. Un numero esatto di periodi oltre l'intervallo corrisponde al rifiuto di più di 10000 rate, `FM-E001` |

## Precisione

$n^*$ si calcola dalla quota esatta della rata che resta dopo gli interessi su $b_1$,
$n^* = -\ln\big((A(1 + i) - i\,b_1)/(A(1 + i))\big) / \ln(1 + i)$, che è la formula sopra con
$P' = b_1/(1 + i)$. La quota è un numero razionale tenuto in modo esatto: nessun quoziente è
arrotondato prima dei logaritmi. I due logaritmi e il loro quoziente sono calcolati a 256 bit
con un numero fisso di termini e arrotondati una sola volta, quindi $n^*$ è entro un'unità
della sua ultima cifra, per tassi piccoli, positivi o negativi, e a ogni distanza dalla rata
che non rimborsa mai il finanziamento
([precisione dei valori calcolati](../concepts/determinism.md#precisione-dei-valori-calcolati)). Il
suo passaggio scrive esattamente ciò che è calcolato. $b_1$ è tenuto in modo esatto: $P$ con
rata anticipata, $P(1 + i)$ con rata posticipata, che il suo passaggio mostra arrotondato una
sola volta (decisione del 2026-12-28; prima era arrotondato una volta prima della ricorrenza, il
che pesava in proporzione a $A/(A - i P)$ vicino al limite). Misure contro la formula chiusa a 80
cifre su 440 finanziamenti con seme fisso (seme 20261217: orizzonti fino a 9.000 periodi con $(1 +
i)^{n^*}$ da 1/100 a 100, tassi periodici da −2,99% a 2,99%, zero, e $\pm 10^{-9}$ e $\pm 10^{-11}$,
rata posticipata e anticipata): $n^*$ differisce al massimo di $5 \times 10^{-25}$, al massimo $6
\times 10^{-29}$ del suo valore. Per 829.357,22 allo 0,69% con rata anticipata di 5.683,35, dove $(1
+ i)^{n^*}$ è circa $1{,}9 \times 10^{7}$, è entro $10^{-25}$; per 150 al 2,563% con rata anticipata
di 3,748427795598802687128886636, che supera gli interessi di $4{,}7 \times 10^{-28}$, è
2538,7777103070489265102833354 e $N = 2539$ (la versione 3 e la prima forma della versione 4,
che arrotondavano prima il quoziente $P'/A$, differivano di $3{,}3 \times 10^{-19}$ nel primo
caso e mostravano 2547,6 nel secondo). `python/tests/test_reference_loans.py` e
`crates/fairmark-core/tests/mutants_loans.rs` verificano questi valori. La ricerca parte da
$\lceil n^* \rceil$ e la ricorrenza del debito residuo, che decide, può spostarla (l'ultima
cifra di $n^*$ accanto a un numero intero): il passaggio "Number of instalments" allora lo
dichiara, e dichiara quando si applica il conguaglio finale. Il numero delle rate e l'ultima
rata non dipendono da questa precisione: $N$ è confermato dalla ricorrenza del debito residuo, e
ogni importo dovuto della ricorrenza è il suo valore esatto a partire dal $b_1$ esatto, in forma
chiusa, quindi l'ultima rata è l'importo dovuto esatto arrotondato una sola volta (SPEC-0009 R34).
Su 400 finanziamenti con seme fisso (seme 20261218: fino a 10.000 rate con $(1 + i)^N$ al massimo
100, tassi periodali da −2,99% a 2,99%, zero, e $\pm 10^{-9}$ e $\pm 10^{-11}$, entrambe le
scadenze) è entro mezza unità della sua ultima cifra dalla ricorrenza a 50 cifre; per 100.000 a
$-10^{-11}$ per periodo con rate anticipate su 10.000 rate è `9.999999500050008328333749611`, dove
la versione 3, che arrotondava ogni importo dovuto, dava `9.999999500050008328335237976`. Lo stesso
file di test verifica questi valori. I casi di riferimento sono verificati a $10^{-20}$.

## Verificato con

- Casi di riferimento in `tests/golden/loans.number_of_instalments/`, da un riferimento
  indipendente a 50 cifre (`scripts/reference_loans.py`), compresa la rata dell'esempio svolto
  di ECMA-376, che restituisce esattamente 10 rate, e tassi negativi piccoli su 1200 e 10000
  periodi.
- La funzione del numero di periodi di `numpy_financial` su finanziamenti casuali, per entrambi
  i momenti di pagamento.
